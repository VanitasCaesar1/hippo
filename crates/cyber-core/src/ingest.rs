use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use time::OffsetDateTime;
use walkdir::WalkDir;

use crate::adapters::{self, Adapter, Parsed};
use crate::config::{Config, Workspace};
use crate::error::{Error, Result};
use crate::index::{FileStat, Index, SessionSource, Turn};
use crate::records::IngestState;
use crate::redact::redact;
use crate::sessions;
use crate::util::{hex, sha256};

const LOCK_FILE: &str = "ingest.lock";
const STATE_FILE: &str = "ingest-state.json";
const RECENT_NS: i64 = 2_000_000_000;

const STAT_SCHEMA: &str = "stat-1";

static PARSER: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| format!("{STAT_SCHEMA}/{}", adapters::PARSER_REVISIONS));

const MODEL_RUNS_DIR: &str = "model-runs";
pub const ROLLUP_EVERY: u64 = 250;

#[cfg(test)]
thread_local! {
    static REFRESHES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
pub(crate) const ROLLUP_PENDING: &str = "rollup.pending";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Progress {
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub indexed: u64,
    pub skipped: u64,
    pub path: PathBuf,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub modified: Option<OffsetDateTime>,
    pub rollup: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestSummary {
    AlreadyRunning,
    Done {
        indexed: u64,
        skipped: u64,
        derived: u64,
        removed: u64,
    },
}

impl fmt::Display for IngestSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IngestSummary::AlreadyRunning => f.write_str("ingest already running"),
            IngestSummary::Done {
                indexed,
                skipped,
                derived,
                removed,
            } => {
                write!(
                    f,
                    "indexed {indexed} files, skipped {skipped}, derived {derived} sessions"
                )?;
                if *removed > 0 {
                    write!(
                        f,
                        "\nremoved {removed} session {} of other projects from .cyber/sessions/ (they did not run in this workspace or touch its notes)",
                        if *removed == 1 { "record" } else { "records" }
                    )?;
                }
                Ok(())
            }
        }
    }
}

pub fn ingest(cfg: &Config, ws: Option<&Workspace>, full: bool) -> Result<IngestSummary> {
    ingest_with(cfg, ws, full, &adapters::all())
}

pub fn ingest_full_dropping_missing(
    cfg: &Config,
    ws: Option<&Workspace>,
    on: Option<&mut dyn FnMut(&Progress)>,
) -> Result<IngestSummary> {
    run_with(cfg, ws, true, true, &adapters::all(), on)
}

pub fn ingest_with_progress(
    cfg: &Config,
    ws: Option<&Workspace>,
    full: bool,
    on: &mut dyn FnMut(&Progress),
) -> Result<IngestSummary> {
    run(cfg, ws, full, &adapters::all(), Some(on))
}

pub fn ingest_with(
    cfg: &Config,
    ws: Option<&Workspace>,
    full: bool,
    adapters: &[Box<dyn Adapter>],
) -> Result<IngestSummary> {
    run(cfg, ws, full, adapters, None)
}

fn run(
    cfg: &Config,
    ws: Option<&Workspace>,
    full: bool,
    adapters: &[Box<dyn Adapter>],
    on: Option<&mut dyn FnMut(&Progress)>,
) -> Result<IngestSummary> {
    run_with(cfg, ws, full, false, adapters, on)
}

pub(crate) fn lock(home: &Path) -> Result<Option<fs::File>> {
    fs::create_dir_all(home).map_err(|e| Error::io_at(home, e))?;
    let lock_path = home.join(LOCK_FILE);
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| Error::io_at(&lock_path, e))?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(err)) => Err(Error::io_at(&lock_path, err)),
    }
}

fn run_with(
    cfg: &Config,
    ws: Option<&Workspace>,
    full: bool,
    drop_missing: bool,
    adapters: &[Box<dyn Adapter>],
    mut on: Option<&mut dyn FnMut(&Progress)>,
) -> Result<IngestSummary> {
    let Some(lock) = lock(&cfg.home)? else {
        return Ok(IngestSummary::AlreadyRunning);
    };

    let counts = if full {
        crate::full_guard::check(&cfg.home, drop_missing)?;
        Index::rebuild(&cfg.home, |index| {
            let counts = walk(cfg, ws, adapters, full, index, &HashMap::new(), on.take())?;
            index.keep_scopes_from(&cfg.home.join(crate::index::FILE_NAME))?;
            if !drop_missing {
                let lost = index.sessions_lost_from(&cfg.home.join(crate::index::FILE_NAME))?;
                if lost > 0 {
                    return Err(crate::full_guard::refusal_for_lost(lost));
                }
            }
            Ok(counts)
        })?
    } else {
        let mut index = Index::open(&cfg.home, true)?;
        let known = index.file_hashes()?;
        let counts = walk(cfg, ws, adapters, full, &mut index, &known, on.take())?;
        for failed in index.failed_files()? {
            let path = Path::new(&failed.transcript_path);
            if !adapters.iter().any(|a| a.file_matches(path)) {
                index.forget_failure(&failed.transcript_path)?;
            }
        }
        counts
    };

    let state_path = cfg.home.join(STATE_FILE);
    let previous = IngestState::load(&state_path).ok();
    let mut counts = counts;
    let mut scoped = previous.as_ref().and_then(|s| s.scoped_workspace.clone());
    if let Some(ws) = ws {
        let root = ws.root.canonicalize().unwrap_or_else(|_| ws.root.clone());
        let root = root.to_string_lossy().into_owned();
        if full || scoped.as_deref() != Some(root.as_str()) {
            let index = Index::open(&cfg.home, false)?;
            counts.removed += sweep(ws, &index, adapters)?;
            scoped = Some(root);
        }
    }

    let pending = cfg.home.join(ROLLUP_PENDING);
    let covered = !full
        && counts.refreshed_at == Some((counts.indexed, counts.failed))
        && counts.removed == 0
        && rollup_usable(&cfg.home);
    if covered {
        clear_rollup_pending(&pending);
    } else if full
        || counts.indexed > 0
        || counts.removed > 0
        || counts.failed > 0
        || pending.exists()
        || !rollup_usable(&cfg.home)
    {
        mark_rollup_pending(&pending);
        #[cfg(test)]
        REFRESHES.with(|n| n.set(n.get() + 1));
        match Index::open(&cfg.home, false)
            .and_then(|index| crate::rollup::refresh(&cfg.home, ws, &index))
        {
            Ok(done) => {
                tracing::debug!(
                    updated = done.updated,
                    removed = done.removed,
                    "rollup refreshed"
                );
                clear_rollup_pending(&pending);
            }
            Err(err) => tracing::warn!("cannot refresh the rollup: {err}"),
        }
    }
    let now = OffsetDateTime::now_utc();
    let offset = crate::usage::local_offset_at(now);
    match crate::usage::refresh(cfg, now, offset) {
        Ok(done) => tracing::debug!(
            read = done.read,
            messages = done.messages,
            "usage refreshed"
        ),
        Err(err) => tracing::warn!("cannot refresh the usage cache: {err}"),
    }

    if full || counts.indexed > 0 || counts.removed > 0 {
        match crate::guard::measure_pending(cfg, ws) {
            Ok(done) => tracing::debug!(measured = done, "guard rules measured"),
            Err(err) => tracing::warn!("cannot measure the guard rules: {err}"),
        }
    }

    let state = IngestState {
        last_ingest: OffsetDateTime::now_utc(),
        files_seen: counts.indexed + counts.skipped,
        files_indexed: counts.indexed,
        scoped_workspace: scoped,
    };
    state.save(&state_path)?;
    drop(lock);
    Ok(IngestSummary::Done {
        indexed: counts.indexed,
        skipped: counts.skipped,
        derived: counts.derived,
        removed: counts.removed,
    })
}

pub(crate) fn clear_rollup_pending(path: &Path) {
    if let Err(err) = fs::remove_file(path) {
        if err.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!("cannot clear {}: {err}", path.display());
        }
    }
}

pub(crate) fn mark_rollup_pending(path: &Path) {
    if path.exists() {
        return;
    }
    if let Err(err) = fs::write(path, b"") {
        tracing::warn!("cannot write {}: {err}", path.display());
    }
}

fn rollup_usable(home: &Path) -> bool {
    matches!(crate::rollup::Rollup::open(home), Ok(Some(_)))
}

#[derive(Debug, Default)]
struct Counts {
    indexed: u64,
    skipped: u64,
    derived: u64,
    removed: u64,
    failed: u64,
    refreshed_at: Option<(u64, u64)>,
}

fn sweep(ws: &Workspace, index: &Index, adapters: &[Box<dyn Adapter>]) -> Result<u64> {
    let scope = sessions::Scope::new(ws)?;
    let mut removed = 0;
    for listed in crate::records::list_sessions(ws)? {
        let Ok(record) = listed.record else {
            continue;
        };
        if !record.derived {
            continue;
        }
        let Some((tool, transcript)) = index.source(&record.id)? else {
            continue;
        };
        let cwd = match adapters.iter().find(|a| a.file_matches(&transcript)) {
            Some(adapter) => adapter.cwd(&record.id, &transcript),
            None => crate::session_meta::origin(&record.id, &tool, &transcript).cwd,
        };
        if !scope.belongs(index, &record.id, cwd.as_deref())?
            && sessions::remove_derived(ws, &record.id)?
        {
            removed += 1;
        }
    }
    Ok(removed)
}

pub(crate) fn discover(
    cfg: &Config,
    adapters: &[Box<dyn Adapter>],
    index: &mut Index,
) -> Result<(Vec<Found>, u64)> {
    let model_runs = cfg.home.join(MODEL_RUNS_DIR);
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut files: Vec<Found> = Vec::new();
    let mut unreadable = 0;
    for (which, adapter) in adapters.iter().enumerate() {
        for root in adapter.roots(cfg) {
            let entries = WalkDir::new(&root)
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|entry| {
                    !entry.path().starts_with(&model_runs) && adapters::descend(entry)
                });
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(err) => {
                        tracing::warn!(root = %root.display(), "cannot walk part of the transcript root: {err}");
                        continue;
                    }
                };
                let path = entry.path();
                if !(entry.file_type().is_file()
                    && adapter.file_matches(path)
                    && seen.insert(path.to_path_buf()))
                {
                    continue;
                }
                match adapter.sessions_in(path) {
                    Some(Ok(listed)) => {
                        index.forget_failure(&path.to_string_lossy())?;
                        files.extend(listed.into_iter().map(|l| Found {
                            adapter: which,
                            root: root.clone(),
                            path: l.path,
                            bytes: 0,
                            modified: l.modified,
                            stamp: Some(l.stamp),
                            stat: None,
                        }));
                        continue;
                    }
                    Some(Err(err)) => {
                        let message = redact(&err.to_string());
                        tracing::warn!(
                            path = %path.display(),
                            "skipping a database cyber cannot read: {}",
                            message.as_str()
                        );
                        let hash = hex(&sha256(message.as_str().as_bytes()));
                        index.record_failure(adapter.tool(), path, &hash, &message)?;
                        unreadable += 1;
                        continue;
                    }
                    None => {}
                }
                let meta = entry.metadata().ok();
                let stat = meta.as_ref().and_then(trusted_stat);
                files.push(Found {
                    adapter: which,
                    root: root.clone(),
                    path: path.to_path_buf(),
                    bytes: meta.as_ref().map_or(0, |m| m.len()),
                    modified: meta
                        .and_then(|m| m.modified().ok())
                        .map(OffsetDateTime::from),
                    stamp: None,
                    stat,
                });
            }
        }
    }
    files.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok((files, unreadable))
}

fn walk(
    cfg: &Config,
    ws: Option<&Workspace>,
    adapters: &[Box<dyn Adapter>],
    full: bool,
    index: &mut Index,
    known: &HashMap<String, String>,
    mut on: Option<&mut dyn FnMut(&Progress)>,
) -> Result<Counts> {
    let (files, unreadable) = discover(cfg, adapters, index)?;
    let mut progress = Progress {
        files_done: 0,
        files_total: files.len() as u64,
        bytes_done: 0,
        bytes_total: files.iter().map(|f| f.bytes).sum(),
        indexed: 0,
        skipped: 0,
        path: PathBuf::new(),
        modified: None,
        rollup: false,
    };
    let scope = ws.map(sessions::Scope::new).transpose()?;
    let stats = index.file_stats()?;
    let present: HashSet<String> = files
        .iter()
        .filter(|f| f.stamp.is_none())
        .map(|f| f.path.to_string_lossy().into_owned())
        .collect();
    let gone: Vec<String> = stats
        .keys()
        .filter(|k| !present.contains(*k))
        .filter(|k| {
            fs::symlink_metadata(k).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        })
        .cloned()
        .collect();
    let user_home = crate::config::user_home();
    let mut run = Run {
        ws,
        own_runs: [cfg.home.join(MODEL_RUNS_DIR), cfg.home.join("review-runs")],
        scope: scope.as_ref(),
        user_home: user_home.as_deref(),
        full,
        known,
        stats: &stats,
        pending: Vec::new(),
        index,
        counts: Counts {
            skipped: unreadable,
            ..Counts::default()
        },
    };
    let mut refreshed_at = 0;
    let pending = cfg.home.join(ROLLUP_PENDING);
    let mut marked = false;
    for found in files {
        run.file(
            adapters[found.adapter].as_ref(),
            &found.root,
            &found.path,
            found.stamp.as_deref(),
            found.stat,
        )?;
        if run.pending.len() >= STATS_BATCH {
            run.flush_stats(&[]);
        }
        progress.files_done += 1;
        progress.bytes_done += found.bytes;
        progress.indexed = run.counts.indexed;
        progress.skipped = run.counts.skipped;
        progress.path = found.path;
        progress.modified = found.modified;
        progress.rollup = false;
        if !marked && (run.counts.indexed > 0 || run.counts.failed > 0) {
            mark_rollup_pending(&pending);
            marked = true;
        }
        let last = progress.files_done == progress.files_total;
        if !full
            && !last
            && progress.files_done.is_multiple_of(ROLLUP_EVERY)
            && run.counts.indexed > refreshed_at
        {
            #[cfg(test)]
            REFRESHES.with(|n| n.set(n.get() + 1));
            match crate::rollup::refresh(&cfg.home, ws, run.index) {
                Ok(_) => {
                    progress.rollup = true;
                    refreshed_at = run.counts.indexed;
                    run.counts.refreshed_at = Some((run.counts.indexed, run.counts.failed));
                }
                Err(err) => tracing::warn!("cannot refresh the rollup: {err}"),
            }
        }
        if let Some(on) = on.as_mut() {
            on(&progress);
        }
    }
    run.flush_stats(&gone);
    Ok(run.counts)
}

const STATS_BATCH: usize = 200;

pub(crate) struct Found {
    pub(crate) adapter: usize,
    pub(crate) root: PathBuf,
    pub(crate) path: PathBuf,
    pub(crate) bytes: u64,
    pub(crate) modified: Option<OffsetDateTime>,
    stamp: Option<String>,
    stat: Option<(u64, i64, u64)>,
}

fn trusted_stat(meta: &fs::Metadata) -> Option<(u64, i64, u64)> {
    let mtime = meta.modified().ok()?;
    let ns = match mtime.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).ok()?,
        Err(_) => return None,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_nanos()).ok())?;
    if now.saturating_sub(ns) < RECENT_NS {
        return None;
    }
    #[cfg(unix)]
    let inode = std::os::unix::fs::MetadataExt::ino(meta);
    #[cfg(not(unix))]
    let inode = 0;
    Some((meta.len(), ns, inode))
}

pub(crate) struct Sink {
    own_runs: [PathBuf; 2],
    user_home: Option<PathBuf>,
    known: HashMap<String, String>,
    stats: HashMap<String, FileStat>,
    pending: Vec<(String, FileStat)>,
    index: Index,
}

impl Sink {
    pub(crate) fn new(home: &Path, index: Index) -> Result<Sink> {
        Ok(Sink {
            own_runs: [home.join(MODEL_RUNS_DIR), home.join("review-runs")],
            user_home: crate::config::user_home(),
            known: index.file_hashes()?,
            stats: index.file_stats()?,
            pending: Vec::new(),
            index,
        })
    }

    pub(crate) fn index(&self) -> &Index {
        &self.index
    }

    pub(crate) fn file(&mut self, adapter: &dyn Adapter, found: &Found) -> Result<Option<String>> {
        let mut run = Run {
            ws: None,
            own_runs: self.own_runs.clone(),
            scope: None,
            user_home: self.user_home.as_deref(),
            full: false,
            known: &self.known,
            stats: &self.stats,
            pending: std::mem::take(&mut self.pending),
            index: &mut self.index,
            counts: Counts::default(),
        };
        let read = run.file(
            adapter,
            &found.root,
            &found.path,
            found.stamp.as_deref(),
            found.stat,
        );
        self.pending = run.pending;
        if self.pending.len() >= STATS_BATCH {
            self.flush();
        }
        read
    }

    fn flush(&mut self) {
        let pending = std::mem::take(&mut self.pending);
        if let Err(err) = self.index.save_file_stats(&pending, &[]) {
            tracing::warn!("cannot save the file stats: {err}");
        }
    }

    pub(crate) fn into_index(mut self) -> Index {
        self.flush();
        self.index
    }
}

struct Run<'a> {
    ws: Option<&'a Workspace>,
    own_runs: [PathBuf; 2],
    scope: Option<&'a sessions::Scope>,
    user_home: Option<&'a Path>,
    full: bool,
    known: &'a HashMap<String, String>,
    stats: &'a HashMap<String, FileStat>,
    pending: Vec<(String, FileStat)>,
    index: &'a mut Index,
    counts: Counts,
}

impl Run<'_> {
    fn flush_stats(&mut self, gone: &[String]) {
        let pending = std::mem::take(&mut self.pending);
        if let Err(err) = self.index.save_file_stats(&pending, gone) {
            tracing::warn!("cannot save the file stats: {err}");
        }
    }

    fn remember(&mut self, path: &Path, stat: Option<(u64, i64, u64)>, hash: &str, ignored: bool) {
        let Some((size, mtime_ns, inode)) = stat else {
            return;
        };
        let key = path.to_string_lossy().into_owned();
        let row = FileStat {
            size,
            mtime_ns,
            inode,
            hash: hash.to_owned(),
            parser: PARSER.clone(),
            ignored,
        };
        if self.stats.get(&key) != Some(&row) {
            self.pending.push((key, row));
        }
    }

    fn unchanged(&self, path: &Path, stat: Option<(u64, i64, u64)>) -> bool {
        let Some((size, mtime_ns, inode)) = stat else {
            return false;
        };
        let key = path.to_string_lossy();
        let Some(row) = self.stats.get(key.as_ref()) else {
            return false;
        };
        row.size == size
            && row.mtime_ns == mtime_ns
            && row.inode == inode
            && row.parser == *PARSER
            && (row.ignored || self.known.get(key.as_ref()) == Some(&row.hash))
    }

    fn file(
        &mut self,
        adapter: &dyn Adapter,
        root: &Path,
        path: &Path,
        stamp: Option<&str>,
        stat: Option<(u64, i64, u64)>,
    ) -> Result<Option<String>> {
        if !self.full && stamp.is_none() && self.unchanged(path, stat) {
            self.counts.skipped += 1;
            return Ok(None);
        }
        let stat = if stamp.is_none() { stat } else { None };
        let read = match stamp {
            Some(stamp) => Ok(stamp.to_owned()),
            None => fs::read(path).map(|bytes| match adapter.revision(&bytes) {
                Some(rev) => format!("{}+{rev}", hex(&sha256(&bytes))),
                None => hex(&sha256(&bytes)),
            }),
        };
        let hash = match read {
            Ok(hash) => hash,
            Err(err) => {
                tracing::warn!(path = %path.display(), "skipping unreadable transcript: {err}");
                self.counts.skipped += 1;
                return Ok(None);
            }
        };
        let stored = path.to_string_lossy();
        if !self.full && self.known.get(stored.as_ref()) == Some(&hash) {
            self.remember(path, stat, &hash, false);
            self.counts.skipped += 1;
            return Ok(None);
        }
        let Parsed {
            id,
            tool,
            started,
            turns,
        } = match adapter.parse(root, path) {
            Ok(parsed) => parsed,
            Err(err) => {
                let message = redact(&err.to_string());
                tracing::warn!(
                    path = %path.display(),
                    "skipping unparseable transcript: {}",
                    message.as_str()
                );
                self.index
                    .record_failure(adapter.tool(), path, &hash, &message)?;
                self.remember(path, stat, &hash, false);
                if self.known.contains_key(stored.as_ref()) {
                    self.counts.failed += 1;
                }
                self.counts.skipped += 1;
                return Ok(None);
            }
        };
        let cwd = adapter.cwd(&id, path);
        if let Some(cwd) = &cwd {
            if self.own_runs.iter().any(|dir| cwd.starts_with(dir)) {
                self.remember(path, stat, &hash, true);
                self.counts.skipped += 1;
                return Ok(None);
            }
        }
        let (turns, hits): (Vec<Turn>, Vec<Vec<crate::redact::Hit>>) =
            turns.into_iter().map(Turn::from_raw_counted).unzip();
        let redactions = redaction_rows(&turns, &hits);
        let source = SessionSource {
            id: &id,
            tool,
            transcript_path: path,
            file_hash: &hash,
        };
        self.index
            .replace_session_with(&source, &turns, &redactions)?;
        let stored = match &cwd {
            Some(cwd) => crate::scope::stored(cwd, self.user_home),
            None => crate::scope::StoredScope {
                kind: "unknown".to_owned(),
                key: None,
                folder: None,
                root: None,
                resolved_at: OffsetDateTime::now_utc(),
            },
        };
        self.index.put_scope(&id, &stored)?;
        self.counts.indexed += 1;
        self.remember(path, stat, &hash, false);
        let (Some(ws), Some(scope)) = (self.ws, self.scope) else {
            return Ok(Some(id));
        };
        if !scope.belongs(self.index, &id, cwd.as_deref())? {
            if sessions::is_valid_id(&id) && sessions::remove_derived(ws, &id)? {
                self.counts.removed += 1;
            }
            return Ok(Some(id));
        }
        match sessions::derive(ws, &id, tool, started, &turns) {
            Ok(true) => self.counts.derived += 1,
            Ok(false) => {}
            Err(err) => {
                tracing::warn!(session = %id, path = %path.display(), "no record derived: {err}");
            }
        }
        Ok(Some(id))
    }
}

fn redaction_rows(
    turns: &[Turn],
    hits: &[Vec<crate::redact::Hit>],
) -> Vec<crate::index::Redaction> {
    use crate::adapters::Role;
    let mut out = Vec::new();
    let mut waiting: Vec<(u32, Option<String>)> = Vec::new();
    for (turn, hits) in turns.iter().zip(hits) {
        let is_call = turn.role == Role::Tool
            && turn.tool_name.as_deref().is_some_and(|name| {
                let text = turn.text.as_str();
                text.len() > name.len()
                    && text.starts_with(name)
                    && text.as_bytes()[name.len()] == b' '
            });
        let (role, call) = match turn.role {
            Role::Tool if is_call => {
                waiting.push((turn.ordinal, turn.tool_name.clone()));
                ("tool call", None)
            }
            Role::Tool => {
                let at = waiting.iter().rposition(|(_, n)| *n == turn.tool_name);
                ("tool result", at.map(|i| waiting.remove(i).0))
            }
            Role::User => {
                waiting.clear();
                ("person", None)
            }
            _ => {
                waiting.clear();
                ("assistant", None)
            }
        };
        for hit in hits {
            out.push(crate::index::Redaction {
                ordinal: turn.ordinal,
                role: role.to_owned(),
                kind: hit.kind.to_owned(),
                example: hit.example,
                call,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{RawTurn, Role};
    use crate::records::{Session, Tool};
    use std::cell::Cell;
    use std::fs::File;
    use std::io;
    use std::rc::Rc;
    use time::format_description::well_known::Rfc3339;

    struct Fake {
        roots: Vec<PathBuf>,
        parses: Rc<Cell<usize>>,
        broken: Rc<Cell<bool>>,
        ignored: Rc<Cell<bool>>,
        ws: Option<PathBuf>,
    }

    impl Fake {
        fn new(roots: Vec<PathBuf>) -> Fake {
            Fake {
                roots,
                parses: Rc::default(),
                broken: Rc::default(),
                ignored: Rc::default(),
                ws: None,
            }
        }
    }

    impl Adapter for Fake {
        fn cwd(&self, _id: &str, path: &Path) -> Option<PathBuf> {
            let text = fs::read_to_string(path).ok()?;
            let header = text.lines().next()?;
            match header.split('\t').nth(3) {
                Some(dir) => Some(PathBuf::from(dir)),
                None => self.ws.clone(),
            }
        }

        fn tool(&self) -> Tool {
            Tool::ClaudeCode
        }

        fn roots(&self, _cfg: &Config) -> Vec<PathBuf> {
            self.roots.clone()
        }

        fn file_matches(&self, path: &Path) -> bool {
            path.extension().is_some_and(|ext| ext == "fake")
                && !(self.ignored.get() && path.file_name().is_some_and(|n| n == "flaky.fake"))
        }

        fn parse(&self, _root: &Path, path: &Path) -> Result<Parsed> {
            let bad = |what: &str| {
                Error::io_at(
                    path,
                    io::Error::new(io::ErrorKind::InvalidData, what.to_owned()),
                )
            };
            self.parses.set(self.parses.get() + 1);
            if self.broken.get() && path.file_name().is_some_and(|name| name == "flaky.fake") {
                return Err(bad("the adapter is broken"));
            }
            let text = fs::read_to_string(path).map_err(|e| Error::io_at(path, e))?;
            let mut lines = text.lines();
            let header = lines.next().ok_or_else(|| bad("empty"))?;
            let mut head = header.split('\t');
            let id = head
                .next()
                .filter(|id| !id.is_empty())
                .ok_or_else(|| bad("no id"))?;
            let tool = match head.next() {
                Some("claude-code") => Tool::ClaudeCode,
                Some("codex") => Tool::Codex,
                Some("dsh") => Tool::Dsh,
                Some("opencode") => Tool::OpenCode,
                Some("muse") => Tool::Muse,
                Some("command-code") => Tool::CommandCode,
                Some("cursor") => Tool::Cursor,
                Some("gemini") => Tool::Gemini,
                _ => return Err(bad(&format!("no tool in the header {header:?}"))),
            };
            let started = head.next().ok_or_else(|| bad("no start"))?;
            let started =
                OffsetDateTime::parse(started, &Rfc3339).map_err(|e| bad(&e.to_string()))?;
            let mut turns = Vec::new();
            for (ordinal, line) in lines.enumerate() {
                let mut parts = line.splitn(4, '\t');
                let (Some(role), Some(ts), Some(tool_name), Some(text)) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                else {
                    return Err(bad(&format!("not a turn: {line:?}")));
                };
                turns.push(RawTurn {
                    ordinal: u32::try_from(ordinal).unwrap(),
                    role: match role {
                        "user" => Role::User,
                        "assistant" => Role::Assistant,
                        "tool" => Role::Tool,
                        _ => return Err(bad("no role")),
                    },
                    ts: OffsetDateTime::parse(ts, &Rfc3339).map_err(|e| bad(&e.to_string()))?,
                    tool_name: (!tool_name.is_empty()).then(|| tool_name.to_owned()),
                    text: text.to_owned(),
                });
            }
            Ok(Parsed {
                id: id.to_owned(),
                tool,
                started,
                turns,
            })
        }
    }

    struct Env {
        _serial: std::sync::MutexGuard<'static, ()>,
        dir: tempfile::TempDir,
        root: PathBuf,
        cfg: Config,
        ws: Workspace,
        adapters: Vec<Box<dyn Adapter>>,
        parses: Rc<Cell<usize>>,
        broken: Rc<Cell<bool>>,
        ignored: Rc<Cell<bool>>,
    }

    impl Env {
        fn new() -> Env {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("transcripts");
            let ws_root = dir.path().join("workspace");
            fs::create_dir_all(&root).unwrap();
            fs::create_dir_all(&ws_root).unwrap();
            let cfg = Config {
                home: dir.path().join("home"),
                workspace: Some(ws_root.clone()),
                transcript_roots: Vec::new(),
                exclude_roots: Vec::new(),
                model_command: Vec::new(),
                ingest_interval_minutes: 10,
                dream_at: "03:30".into(),
                reviewer_command_override: None,
                member: None,
                share_lessons: None,
                remember: Default::default(),
                fallback: Default::default(),
                roles: Default::default(),
                runners: Default::default(),
            };
            let ws = Workspace {
                root: ws_root,
                notes_dir: "notes".into(),
                entry_note: "notes/START HERE.md".into(),
                required_notes: Vec::new(),
                budget_bytes: crate::DEFAULT_CONTEXT_BUDGET,
                log_path: "notes/Session log.md".into(),
                sample_tasks: Vec::new(),
                passes_off: Vec::new(),
                lessons: true,
                snapshot_keep_days: None,
                log_notes: None,
                min_cyber_version: None,
                unknown_keys: Vec::new(),
                ..Default::default()
            };
            let fake = Fake {
                ws: Some(ws.root.clone()),
                ..Fake::new(vec![root.clone()])
            };
            let (parses, broken, ignored) = (
                fake.parses.clone(),
                fake.broken.clone(),
                fake.ignored.clone(),
            );
            let adapters: Vec<Box<dyn Adapter>> = vec![Box::new(fake)];
            Env {
                _serial: crate::util::serial(),
                dir,
                root,
                cfg,
                ws,
                adapters,
                parses,
                broken,
                ignored,
            }
        }

        fn ingest(&self, full: bool) -> IngestSummary {
            ingest_with(&self.cfg, Some(&self.ws), full, &self.adapters).unwrap()
        }

        fn index(&self) -> Index {
            Index::open(&self.cfg.home, false).unwrap()
        }

        fn record_path(&self, id: &str) -> PathBuf {
            self.ws
                .root
                .join(".cyber/sessions")
                .join(format!("{id}.json"))
        }

        fn three_files(&self) {
            write(
                &self.root.join("a.fake"),
                "sess-a",
                "claude-code",
                &[
                    ("user", "2026-11-08T03:00:00Z", "", "alpha migration plan"),
                    (
                        "assistant",
                        "2026-11-08T03:00:05Z",
                        "",
                        "ok alpha migration",
                    ),
                ],
            );
            write(
                &self.root.join("nested/dir/b.fake"),
                "sess-b",
                "claude-code",
                &[
                    ("user", "2026-11-08T04:00:00Z", "", "beta webhook retry"),
                    (
                        "tool",
                        "2026-11-08T04:00:02Z",
                        "Bash",
                        "curl the beta webhook",
                    ),
                ],
            );
            write(
                &self.root.join("c.fake"),
                "codex-c",
                "codex",
                &[
                    ("user", "2026-11-08T05:00:00Z", "", "gamma question"),
                    (
                        "assistant",
                        "2026-11-08T05:00:09Z",
                        "",
                        "gamma answer, all done",
                    ),
                ],
            );
            fs::write(self.root.join("notes.txt"), "not a transcript").unwrap();
        }

        fn home_files(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.cfg.home)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    fn write(path: &Path, id: &str, tool: &str, turns: &[(&str, &str, &str, &str)]) {
        let mut text = format!("{id}\t{tool}\t2026-11-08T02:59:00Z\n");
        for (role, ts, tool_name, body) in turns {
            text.push_str(&format!("{role}\t{ts}\t{tool_name}\t{body}\n"));
        }
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn done(indexed: u64, skipped: u64, derived: u64) -> IngestSummary {
        IngestSummary::Done {
            indexed,
            skipped,
            derived,
            removed: 0,
        }
    }

    fn sessions_of(hits: &[crate::index::Hit]) -> Vec<(&str, u32)> {
        hits.iter()
            .map(|h| (h.session.as_str(), h.ordinal))
            .collect()
    }

    #[test]
    fn the_summary_prints_as_the_cli_does() {
        assert_eq!(
            IngestSummary::AlreadyRunning.to_string(),
            "ingest already running"
        );
        assert_eq!(
            done(3, 12, 2).to_string(),
            "indexed 3 files, skipped 12, derived 2 sessions"
        );
    }

    #[test]
    fn the_first_ingest_indexes_every_matching_file_and_derives_sessions() {
        let env = Env::new();
        env.three_files();
        assert_eq!(env.ingest(false), done(3, 0, 3));
        assert_eq!(
            env.home_files(),
            [
                "index.sqlite",
                "ingest-state.json",
                "ingest.lock",
                "rollup.sqlite",
                "usage.sqlite"
            ]
        );
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        let days = rollup.days(time::UtcOffset::UTC).unwrap();
        assert_eq!(days.len(), 1);
        assert_eq!(days[0].sessions, 3);
        assert_eq!(days[0].turns, 6);

        let index = env.index();
        let hits = index.recall("alpha migration", 20, false).unwrap();
        assert_eq!(sessions_of(&hits), [("sess-a", 1), ("sess-a", 0)]);
        assert_eq!(hits[0].tool, "claude-code");
        let hits = index.recall("beta webhook", 20, false).unwrap();
        assert_eq!(sessions_of(&hits), [("sess-b", 0), ("sess-b", 1)]);
        assert_eq!(hits[1].tool_name.as_deref(), Some("Bash"));
        assert_eq!(index.recall("gamma", 20, false).unwrap()[0].tool, "codex");
        assert_eq!(index.file_hashes().unwrap().len(), 3);

        let a = Session::load(&env.record_path("sess-a")).unwrap();
        assert!(a.derived && a.handoff.is_none());
        assert_eq!(
            a.started,
            OffsetDateTime::parse("2026-11-08T02:59:00Z", &Rfc3339).unwrap()
        );
        assert_eq!(
            a.ended,
            Some(OffsetDateTime::parse("2026-11-08T03:00:05Z", &Rfc3339).unwrap())
        );
        let c = Session::load(&env.record_path("codex-c")).unwrap();
        assert_eq!(c.tool, Tool::Codex);
        assert_eq!(c.handoff.as_deref(), Some("gamma answer, all done"));
        assert!(c.handoff_derived);
        assert!(env.record_path("sess-b").is_file());
    }

    #[test]
    fn a_second_ingest_skips_every_file() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        assert_eq!(env.ingest(false), done(0, 3, 0));
        assert_eq!(env.index().recall("alpha", 20, false).unwrap().len(), 2);
    }

    fn age(env: &Env) {
        let when = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        for name in ["a.fake", "nested/dir/b.fake", "c.fake"] {
            let file = fs::OpenOptions::new()
                .write(true)
                .open(env.root.join(name))
                .unwrap();
            file.set_modified(when).unwrap();
        }
    }

    fn stat_rows(env: &Env) -> usize {
        env.index().file_stats().unwrap().len()
    }

    #[test]
    fn a_file_the_last_tick_saw_is_not_read_again() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        assert_eq!(stat_rows(&env), 3);
        assert_eq!(env.ingest(false), done(0, 3, 0));

        let path = env.root.join("c.fake");
        let before = fs::metadata(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap().replace("gamma", "omega");
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        use std::io::Write;
        (&file).write_all(text.as_bytes()).unwrap();
        file.set_modified(before.modified().unwrap()).unwrap();
        drop(file);
        assert_eq!(fs::metadata(&path).unwrap().len(), before.len());
        assert_eq!(env.ingest(false), done(0, 3, 0));
        assert!(env.index().recall("omega", 20, false).unwrap().is_empty());
        assert_eq!(env.ingest(true), done(3, 0, 1));
        assert_eq!(env.index().recall("omega", 20, false).unwrap().len(), 2);
        assert_eq!(stat_rows(&env), 3);
        assert_eq!(env.ingest(false), done(0, 3, 0));
    }

    #[test]
    fn a_touched_file_is_skipped_by_its_hash_and_remembered() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let parses = env.parses.get();
        let path = env.root.join("a.fake");
        let old = env.index().file_stats().unwrap();
        let key = path.to_string_lossy().into_owned();

        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))
            .unwrap();
        drop(file);
        assert_eq!(env.ingest(false), done(0, 3, 0));
        assert_eq!(env.parses.get(), parses);
        let new = env.index().file_stats().unwrap();
        assert_ne!(new[&key].mtime_ns, old[&key].mtime_ns);
        assert_eq!(new[&key].hash, old[&key].hash);
    }

    #[test]
    fn a_changed_file_with_the_same_size_is_indexed_when_its_time_moved() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let path = env.root.join("c.fake");
        let text = fs::read_to_string(&path).unwrap().replace("gamma", "omega");
        fs::write(&path, text).unwrap();
        set_mtime(&path, 1800);
        assert_eq!(env.ingest(false), done(1, 2, 1));
        assert_eq!(env.index().recall("omega", 20, false).unwrap().len(), 2);
    }

    fn set_mtime(path: &Path, secs_back: u64) {
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(secs_back))
            .unwrap();
    }

    #[test]
    fn a_file_renamed_over_the_old_one_is_read_though_size_and_time_match() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let path = env.root.join("c.fake");
        let before = fs::metadata(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap().replace("gamma", "omega");
        let other = env.root.join("c.tmp");
        fs::write(&other, text).unwrap();
        let file = fs::OpenOptions::new().write(true).open(&other).unwrap();
        file.set_modified(before.modified().unwrap()).unwrap();
        drop(file);
        fs::rename(&other, &path).unwrap();
        let after = fs::metadata(&path).unwrap();
        assert_eq!(after.len(), before.len());
        assert_eq!(after.modified().unwrap(), before.modified().unwrap());
        assert_eq!(env.ingest(false), done(1, 2, 1));
        assert_eq!(env.index().recall("omega", 20, false).unwrap().len(), 2);
    }

    #[test]
    fn a_file_that_grew_is_read_though_its_time_was_restored() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let path = env.root.join("c.fake");
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("user\t2026-11-08T06:00:00Z\t\tomega words\n");
        fs::write(&path, text).unwrap();
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(before).unwrap();
        drop(file);
        assert_eq!(env.ingest(false), done(1, 2, 1));
        assert_eq!(env.index().recall("omega", 20, false).unwrap().len(), 1);
    }

    #[test]
    fn a_failed_file_is_not_read_again_until_it_changes() {
        let env = Env::new();
        env.three_files();
        let flaky = env.root.join("flaky.fake");
        write(
            &flaky,
            "sess-flaky",
            "claude-code",
            &[("user", "2026-11-08T06:00:00Z", "", "flaky words")],
        );
        age(&env);
        set_mtime(&flaky, 3600);
        env.broken.set(true);
        env.ingest(false);
        assert_eq!(env.index().failed_files().unwrap().len(), 1);
        assert_eq!(stat_rows(&env), 4);
        let parses = env.parses.get();
        assert_eq!(env.ingest(false), done(0, 4, 0));
        assert_eq!(env.parses.get(), parses);
        write(
            &flaky,
            "sess-flaky",
            "claude-code",
            &[("user", "2026-11-08T06:00:00Z", "", "flaky words, fixed")],
        );
        set_mtime(&flaky, 1800);
        env.broken.set(false);
        env.ingest(false);
        assert_eq!(env.parses.get(), parses + 1);
        assert_eq!(env.index().recall("fixed", 20, false).unwrap().len(), 1);
    }

    #[test]
    fn a_file_of_a_model_run_is_remembered_and_not_parsed_again() {
        let env = Env::new();
        env.three_files();
        let run = env.root.join("run.fake");
        let cwd = env.cfg.home.join("review-runs/x");
        fs::write(
            &run,
            format!(
                "own-run\tclaude-code\t2026-11-08T02:59:00Z\t{}\nuser\t2026-11-08T07:00:00Z\t\tfrom a review run\n",
                cwd.display()
            ),
        )
        .unwrap();
        age(&env);
        set_mtime(&run, 3600);
        env.ingest(false);
        assert!(!env.index().exists("own-run", 0).unwrap());
        assert_eq!(stat_rows(&env), 4);
        let parses = env.parses.get();
        assert_eq!(env.ingest(false), done(0, 4, 0));
        assert_eq!(env.parses.get(), parses);
    }

    #[test]
    fn a_new_parser_reads_every_file_once() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let conn = rusqlite::Connection::open(env.cfg.home.join("index.sqlite")).unwrap();
        conn.execute("UPDATE file_stats SET parser = 'older'", [])
            .unwrap();
        drop(conn);
        let parses = env.parses.get();
        assert_eq!(env.ingest(false), done(0, 3, 0));
        let rows = env.index().file_stats().unwrap();
        assert!(rows.values().all(|r| r.parser == *PARSER));
        assert_eq!(env.parses.get(), parses);
        assert_eq!(env.ingest(false), done(0, 3, 0));
    }

    #[test]
    fn the_stat_stamp_leaves_out_the_cyber_version() {
        assert!(!PARSER.contains(env!("CARGO_PKG_VERSION")), "{}", *PARSER);
        assert!(PARSER.starts_with(STAT_SCHEMA));
        assert!(PARSER.ends_with(adapters::PARSER_REVISIONS));
    }

    #[test]
    fn an_index_without_the_stats_table_gets_one() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let conn = rusqlite::Connection::open(env.cfg.home.join("index.sqlite")).unwrap();
        conn.execute("DROP TABLE file_stats", []).unwrap();
        drop(conn);
        assert_eq!(stat_rows(&env), 0);
        assert_eq!(env.ingest(false), done(0, 3, 0));
        assert_eq!(stat_rows(&env), 3);
    }

    #[test]
    fn a_file_just_written_is_not_trusted_and_a_gone_file_is_forgotten() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        assert_eq!(stat_rows(&env), 0);
        assert_eq!(env.ingest(false), done(0, 3, 0));
        age(&env);
        env.ingest(false);
        assert_eq!(stat_rows(&env), 3);
        fs::remove_file(env.root.join("c.fake")).unwrap();
        env.ingest(false);
        assert_eq!(stat_rows(&env), 2);
    }

    #[test]
    fn a_stat_row_is_not_trusted_when_the_index_holds_another_hash() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let conn = rusqlite::Connection::open(env.cfg.home.join("index.sqlite")).unwrap();
        conn.execute(
            "UPDATE sessions SET file_hash = 'stale' WHERE id = 'sess-a'",
            [],
        )
        .unwrap();
        drop(conn);
        assert_eq!(env.ingest(false), done(1, 2, 0));
    }

    #[test]
    fn the_stats_table_leaves_the_index_format_at_2() {
        let env = Env::new();
        env.three_files();
        age(&env);
        env.ingest(false);
        let conn = rusqlite::Connection::open(env.cfg.home.join("index.sqlite")).unwrap();
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 2);
        drop(conn);
        assert_eq!(env.index().recall("alpha", 20, false).unwrap().len(), 2);
    }

    #[test]
    fn a_changed_file_is_indexed_again() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);

        write(
            &env.root.join("a.fake"),
            "sess-a",
            "claude-code",
            &[
                ("user", "2026-11-08T03:00:00Z", "", "alpha migration plan"),
                (
                    "assistant",
                    "2026-11-08T03:00:05Z",
                    "",
                    "ok alpha migration",
                ),
                ("user", "2026-11-08T06:00:00Z", "", "and now delta"),
            ],
        );
        assert_eq!(env.ingest(false), done(1, 2, 1));
        let index = env.index();
        assert_eq!(index.recall("delta", 20, false).unwrap().len(), 1);
        assert_eq!(index.recall("alpha", 20, false).unwrap().len(), 2);
        assert_eq!(index.turns_for_session("sess-a").unwrap().len(), 3);
        assert_eq!(
            Session::load(&env.record_path("sess-a")).unwrap().ended,
            Some(OffsetDateTime::parse("2026-11-08T06:00:00Z", &Rfc3339).unwrap())
        );
        drop(index);

        write(
            &env.root.join("a.fake"),
            "sess-a",
            "claude-code",
            &[
                ("user", "2026-11-08T03:00:00Z", "", "epsilon migration plan"),
                (
                    "assistant",
                    "2026-11-08T03:00:05Z",
                    "",
                    "ok epsilon migration",
                ),
                ("user", "2026-11-08T06:00:00Z", "", "and now zeta"),
            ],
        );
        assert_eq!(env.ingest(false), done(1, 2, 0));
        let index = env.index();
        assert!(index.recall("alpha", 20, false).unwrap().is_empty());
        assert_eq!(index.recall("epsilon", 20, false).unwrap().len(), 2);
        assert_eq!(index.turns_for_session("sess-a").unwrap().len(), 3);
        assert_eq!(env.ingest(false), done(0, 3, 0));
    }

    #[test]
    fn a_full_ingest_rebuilds_the_index_and_leaves_no_sidecars() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        fs::remove_file(env.root.join("c.fake")).unwrap();

        let summary = run_with(&env.cfg, Some(&env.ws), true, true, &env.adapters, None).unwrap();
        assert_eq!(summary, done(2, 0, 0));
        assert_eq!(
            env.home_files(),
            [
                "index.sqlite",
                "ingest-state.json",
                "ingest.lock",
                "rollup.sqlite",
                "usage.sqlite"
            ]
        );
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("codex-c").unwrap().is_none());
        assert!(rollup.session("sess-a").unwrap().is_some());
        let index = env.index();
        assert_eq!(index.recall("alpha", 20, false).unwrap().len(), 2);
        assert_eq!(index.recall("beta", 20, false).unwrap().len(), 2);
        assert!(index.recall("gamma", 20, false).unwrap().is_empty());
        assert!(!index.exists("codex-c", 0).unwrap());
        assert_eq!(index.file_hashes().unwrap().len(), 2);
        assert!(env.record_path("codex-c").is_file());
        drop(index);
        drop(rollup);

        assert_eq!(env.ingest(false), done(0, 2, 0));
        assert_eq!(
            env.home_files(),
            [
                "index.sqlite",
                "ingest-state.json",
                "ingest.lock",
                "rollup.sqlite",
                "usage.sqlite"
            ]
        );
    }

    #[test]
    fn a_full_ingest_builds_an_index_where_there_is_none() {
        let env = Env::new();
        env.three_files();
        assert_eq!(env.ingest(true), done(3, 0, 3));
        assert_eq!(env.index().recall("gamma", 20, false).unwrap().len(), 2);
    }

    #[test]
    fn a_full_ingest_repairs_an_index_of_another_format() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        let conn = rusqlite::Connection::open(env.cfg.home.join("index.sqlite")).unwrap();
        conn.pragma_update(None, "user_version", 3).unwrap();
        drop(conn);

        let err = ingest_with(&env.cfg, Some(&env.ws), false, &env.adapters).unwrap_err();
        assert!(
            err.to_string().contains("rebuild with cyber ingest --full"),
            "{err}"
        );
        assert_eq!(env.ingest(true), done(3, 0, 0));
        assert_eq!(env.ingest(false), done(0, 3, 0));
    }

    #[test]
    fn a_full_ingest_refuses_to_drop_sessions_whose_transcript_is_gone() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        fs::remove_file(env.root.join("a.fake")).unwrap();
        let before = fs::read(env.cfg.home.join("index.sqlite")).unwrap();

        let err = ingest_with(&env.cfg, Some(&env.ws), true, &env.adapters).unwrap_err();
        assert!(matches!(err, Error::FullIngestRefused(_)), "{err}");
        let message = err.to_string();
        assert!(
            message.contains("would drop 1 indexed session "),
            "{message}"
        );
        assert!(message.contains("--drop-missing"), "{message}");
        assert_eq!(fs::read(env.cfg.home.join("index.sqlite")).unwrap(), before);
        assert_eq!(env.index().recall("alpha", 20, false).unwrap().len(), 2);
        assert!(!env.cfg.home.join("index.sqlite.tmp").exists());

        env.ingest(false);
        assert_eq!(env.index().recall("alpha", 20, false).unwrap().len(), 2);
    }

    #[test]
    fn a_full_ingest_refuses_when_a_root_was_removed_from_the_config() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        let before = fs::read(env.cfg.home.join("index.sqlite")).unwrap();
        let elsewhere = env.dir.path().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        let adapters: Vec<Box<dyn Adapter>> = vec![Box::new(Fake::new(vec![elsewhere]))];
        let err = ingest_with(&env.cfg, Some(&env.ws), true, &adapters).unwrap_err();
        assert!(matches!(err, Error::FullIngestRefused(_)), "{err}");
        assert!(
            err.to_string().contains("would drop 3 indexed sessions"),
            "{err}"
        );
        assert_eq!(fs::read(env.cfg.home.join("index.sqlite")).unwrap(), before);
        assert!(!env.cfg.home.join("index.sqlite.tmp").exists());
    }

    #[test]
    fn a_full_ingest_refuses_when_a_file_no_longer_parses() {
        let env = Env::new();
        env.three_files();
        write(
            &env.root.join("flaky.fake"),
            "sess-flaky",
            "claude-code",
            &[("user", "2026-11-08T06:00:00Z", "", "flaky words")],
        );
        env.ingest(false);
        let before = fs::read(env.cfg.home.join("index.sqlite")).unwrap();
        env.broken.set(true);
        let err = ingest_with(&env.cfg, Some(&env.ws), true, &env.adapters).unwrap_err();
        assert!(matches!(err, Error::FullIngestRefused(_)), "{err}");
        assert_eq!(fs::read(env.cfg.home.join("index.sqlite")).unwrap(), before);
        assert!(!env.cfg.home.join("index.sqlite.tmp").exists());
    }

    #[test]
    fn a_full_ingest_with_drop_missing_drops_them() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        fs::remove_file(env.root.join("a.fake")).unwrap();
        let summary = run_with(&env.cfg, Some(&env.ws), true, true, &env.adapters, None).unwrap();
        assert_eq!(summary, done(2, 0, 0));
        assert_eq!(env.index().recall("alpha", 20, false).unwrap().len(), 0);
    }

    fn write_in(path: &Path, id: &str, cwd: &Path) {
        let text = format!(
            "{id}\tclaude-code\t2026-11-08T02:59:00Z\t{}\nuser\t2026-11-08T03:00:00Z\t\tworktree words\n",
            cwd.display()
        );
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_full_ingest_keeps_the_scope_of_a_deleted_worktree() {
        let env = Env::new();
        let base = fs::canonicalize(env.dir.path()).unwrap();
        let main = base.join("repos/app");
        fs::create_dir_all(main.join(".git")).unwrap();
        fs::write(
            main.join(".git/config"),
            "[remote \"origin\"]\n\turl = https://example.org/acme/app.git\n",
        )
        .unwrap();
        let wt = base.join("worktrees/feature");
        let admin = main.join(".git/worktrees/feature");
        fs::create_dir_all(&admin).unwrap();
        fs::create_dir_all(&wt).unwrap();
        fs::write(wt.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        fs::write(
            admin.join("gitdir"),
            format!("{}\n", wt.join(".git").display()),
        )
        .unwrap();
        fs::write(admin.join("commondir"), "../..\n").unwrap();
        write_in(&env.root.join("w.fake"), "sess-w", &wt);
        env.three_files();
        env.ingest(false);

        let first = env.index().scopes().unwrap();
        let row = first["sess-w"].clone();
        assert_eq!(row.kind, "repository-remote");
        assert_eq!(row.folder.as_deref(), Some(wt.as_path()));
        assert_eq!(row.root.as_deref(), Some(main.as_path()));
        let key = row.key.clone().unwrap();
        assert!(key.contains("acme/app"), "{key}");
        assert_eq!(first["sess-a"].kind, "folder");
        assert_eq!(first.len(), 4);

        fs::remove_dir_all(&wt).unwrap();
        fs::remove_dir_all(&admin).unwrap();
        assert_eq!(crate::scope::stored(&wt, None).kind, "folder");
        assert_eq!(env.ingest(true), done(4, 0, 0));
        let rebuilt = env.index().scopes().unwrap();
        assert_eq!(rebuilt, first);
    }

    #[test]
    fn a_session_a_full_ingest_drops_leaves_no_scope_row() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        assert!(env.index().scopes().unwrap().contains_key("sess-a"));
        fs::remove_file(env.root.join("a.fake")).unwrap();
        let summary = run_with(&env.cfg, Some(&env.ws), true, true, &env.adapters, None).unwrap();
        assert_eq!(summary, done(2, 0, 0));
        let scopes = env.index().scopes().unwrap();
        let mut ids: Vec<&str> = scopes.keys().map(String::as_str).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["codex-c", "sess-b"]);
    }

    #[test]
    fn a_full_ingest_is_not_refused_when_every_transcript_exists() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);
        assert_eq!(env.ingest(true), done(3, 0, 0));
    }

    #[test]
    fn a_held_lock_means_already_running() {
        let env = Env::new();
        env.three_files();
        fs::create_dir_all(&env.cfg.home).unwrap();
        let held = File::create(env.cfg.home.join("ingest.lock")).unwrap();
        held.try_lock().unwrap();

        for full in [false, true] {
            assert_eq!(env.ingest(full), IngestSummary::AlreadyRunning);
        }
        assert_eq!(env.home_files(), ["ingest.lock"]);
        assert!(!env.ws.root.join(".cyber").exists());

        held.unlock().unwrap();
        drop(held);
        assert_eq!(env.ingest(false), done(3, 0, 3));
    }

    #[test]
    fn files_under_model_runs_are_skipped() {
        let env = Env::new();
        env.three_files();
        write(
            &env.cfg.home.join("model-runs/nested/run.fake"),
            "model-run",
            "claude-code",
            &[("user", "2026-11-08T07:00:00Z", "", "from a model run")],
        );
        let adapters: Vec<Box<dyn Adapter>> = vec![Box::new(Fake {
            ws: Some(env.ws.root.clone()),
            ..Fake::new(vec![env.dir.path().to_path_buf()])
        })];
        for full in [false, true] {
            let summary = ingest_with(&env.cfg, Some(&env.ws), full, &adapters).unwrap();
            assert_eq!(summary, if full { done(3, 0, 0) } else { done(3, 0, 3) });
            let index = env.index();
            assert!(!index.exists("model-run", 0).unwrap());
            assert!(index.recall("model run", 20, false).unwrap().is_empty());
            assert!(!env.record_path("model-run").exists());
        }
        fs::rename(
            env.cfg.home.join("model-runs/nested/run.fake"),
            env.root.join("run.fake"),
        )
        .unwrap();
        assert_eq!(env.ingest(false), done(1, 3, 1));
        assert!(env.index().exists("model-run", 0).unwrap());
    }

    #[test]
    fn a_secret_reaches_the_index_only_as_a_redaction() {
        let env = Env::new();
        write(
            &env.root.join("leak.fake"),
            "leaky",
            "codex",
            &[
                (
                    "user",
                    "2026-11-08T03:00:00Z",
                    "",
                    "use aws AKIAFAKEFAKEFAKE0000 please",
                ),
                (
                    "tool",
                    "2026-11-08T03:00:01Z",
                    "Bash",
                    "export AWS=AKIAFAKEFAKEFAKE0000",
                ),
                (
                    "assistant",
                    "2026-11-08T03:00:02Z",
                    "",
                    "done with AKIAFAKEFAKEFAKE0000",
                ),
            ],
        );
        for full in [false, true] {
            env.ingest(full);
            let index = env.index();
            assert!(index
                .recall("AKIAFAKEFAKEFAKE0000", 20, false)
                .unwrap()
                .is_empty());
            assert_eq!(index.recall("redacted aws", 20, false).unwrap().len(), 3);
            let texts: Vec<String> = index
                .turns_for_session("leaky")
                .unwrap()
                .into_iter()
                .map(|t| t.text)
                .collect();
            assert_eq!(
                texts,
                [
                    "use aws [redacted:aws] please",
                    "export AWS=[redacted:aws]",
                    "done with [redacted:aws]"
                ]
            );
            let file = fs::read(env.cfg.home.join("index.sqlite")).unwrap();
            assert!(!file.windows(8).any(|w| w == b"AKIAFAKE"));
            let record = fs::read_to_string(env.record_path("leaky")).unwrap();
            assert!(record.contains("done with [redacted:aws]"), "{record}");
            assert!(!record.contains("AKIAFAKE"), "{record}");
        }
    }

    #[test]
    fn ingest_never_overwrites_a_declared_record() {
        let env = Env::new();
        env.three_files();
        let declared = Session {
            id: "sess-a".into(),
            tool: Tool::ClaudeCode,
            task: "fix the webhook retry".into(),
            task_seen: true,
            context_bytes_at_start: 4120,
            started: OffsetDateTime::parse("2026-11-08T02:00:00Z", &Rfc3339).unwrap(),
            ended: None,
            notes_touched: vec!["brain/Engineering/Webhooks.md".into()],
            handoff: None,
            handoff_derived: false,
            no_change_reason: None,
            context_start: None,
            context_prompt: None,
            derived: false,
        };
        declared.save(&env.record_path("sess-a")).unwrap();
        let before = fs::read(env.record_path("sess-a")).unwrap();

        assert_eq!(env.ingest(false), done(3, 0, 2));
        assert_eq!(fs::read(env.record_path("sess-a")).unwrap(), before);
        assert_eq!(env.index().recall("alpha", 20, false).unwrap().len(), 2);

        write(
            &env.root.join("a.fake"),
            "sess-a",
            "claude-code",
            &[("user", "2026-11-08T09:00:00Z", "", "alpha again")],
        );
        assert_eq!(env.ingest(false), done(1, 2, 0));
        assert_eq!(env.ingest(true), done(3, 0, 0));
        assert_eq!(fs::read(env.record_path("sess-a")).unwrap(), before);
        assert_eq!(Session::load(&env.record_path("sess-a")).unwrap(), declared);
    }

    fn write_elsewhere(path: &Path, id: &str, text: &str) {
        let body = format!(
            "{id}\tclaude-code\t2026-11-08T02:59:00Z\t/elsewhere\nuser\t2026-11-08T03:00:00Z\t\t{text}\n"
        );
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    #[test]
    fn only_sessions_that_belong_get_a_record() {
        let env = Env::new();
        let note = env.ws.root.join("notes/Alpha.md");
        fs::create_dir_all(note.parent().unwrap()).unwrap();
        fs::write(&note, "# Alpha\n").unwrap();
        write(
            &env.root.join("here.fake"),
            "here",
            "claude-code",
            &[("user", "2026-11-08T03:00:00Z", "", "fix the gamma parser")],
        );
        write_elsewhere(&env.root.join("cites.fake"), "cites", "see [[Alpha]] first");
        write_elsewhere(&env.root.join("other.fake"), "other", "zeta deploy script");
        assert_eq!(env.ingest(false), done(3, 0, 2));
        assert!(env.record_path("here").is_file());
        assert!(env.record_path("cites").is_file());
        assert!(!env.record_path("other").exists());
        let counts = env.index().turn_counts().unwrap();
        assert!(counts.contains_key("other"), "{counts:?}");
        let hits = env.index().recall("zeta", 20, false).unwrap();
        assert_eq!(sessions_of(&hits), vec![("other", 0)]);
    }

    #[test]
    fn a_workspace_made_before_is_swept_once_and_declared_records_stay() {
        let env = Env::new();
        write_elsewhere(&env.root.join("old.fake"), "old", "zeta deploy script");
        write_elsewhere(&env.root.join("kept.fake"), "kept", "eta build");
        write(
            &env.root.join("here.fake"),
            "here",
            "claude-code",
            &[("user", "2026-11-08T03:00:00Z", "", "fix the gamma parser")],
        );
        assert_eq!(env.ingest(false), done(3, 0, 1));
        let old = Session {
            id: "old".into(),
            tool: Tool::ClaudeCode,
            task: String::new(),
            task_seen: false,
            context_bytes_at_start: 0,
            started: OffsetDateTime::parse("2026-11-08T02:59:00Z", &Rfc3339).unwrap(),
            ended: None,
            notes_touched: Vec::new(),
            handoff: None,
            handoff_derived: false,
            no_change_reason: None,
            context_start: None,
            context_prompt: None,
            derived: true,
        };
        old.save(&env.record_path("old")).unwrap();
        crate::sessions::start(&env.ws, Tool::ClaudeCode, "kept", None).unwrap();
        let state = env.cfg.home.join(STATE_FILE);
        let mut before = IngestState::load(&state).unwrap();
        assert!(before.scoped_workspace.is_some());
        before.scoped_workspace = None;
        before.save(&state).unwrap();

        let summary = env.ingest(false);
        assert_eq!(
            summary,
            IngestSummary::Done {
                indexed: 0,
                skipped: 3,
                derived: 0,
                removed: 1
            }
        );
        assert_eq!(
            summary.to_string(),
            "indexed 0 files, skipped 3, derived 0 sessions\nremoved 1 session record of other projects from .cyber/sessions/ (they did not run in this workspace or touch its notes)"
        );
        assert!(!env.record_path("old").exists());
        assert!(env.record_path("kept").is_file(), "a declared record stays");
        assert!(env.record_path("here").is_file());

        old.save(&env.record_path("old")).unwrap();
        assert_eq!(env.ingest(false), done(0, 3, 0));
        assert!(env.record_path("old").is_file());
        assert_eq!(
            env.ingest(true),
            IngestSummary::Done {
                indexed: 3,
                skipped: 0,
                derived: 0,
                removed: 1
            }
        );
        assert!(!env.record_path("old").exists());
    }

    #[test]
    fn the_state_file_holds_the_counts_of_the_last_ingest() {
        let env = Env::new();
        env.three_files();
        let state_path = env.cfg.home.join("ingest-state.json");
        let before = OffsetDateTime::now_utc();
        env.ingest(false);
        let state = IngestState::load(&state_path).unwrap();
        assert_eq!((state.files_seen, state.files_indexed), (3, 3));
        assert!(state.last_ingest >= before - time::Duration::seconds(1));
        assert!(state.last_ingest <= OffsetDateTime::now_utc());

        env.ingest(false);
        let state = IngestState::load(&state_path).unwrap();
        assert_eq!((state.files_seen, state.files_indexed), (3, 0));

        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(&state_path).unwrap()).unwrap();
        assert_eq!(json["protocol"], "CYBER_V1");
        assert_eq!(json["files_seen"], 3);
        assert_eq!(json["files_indexed"], 0);
        assert!(json["last_ingest"].as_str().unwrap().ends_with('Z'));

        let bytes = fs::read(&state_path).unwrap();
        let held = File::open(env.cfg.home.join("ingest.lock")).unwrap();
        held.try_lock().unwrap();
        assert_eq!(env.ingest(false), IngestSummary::AlreadyRunning);
        assert_eq!(fs::read(&state_path).unwrap(), bytes);
    }

    fn hash_of(bytes: &[u8]) -> String {
        hex(&sha256(bytes))
    }

    #[test]
    fn a_failing_file_is_recorded_with_its_error_and_skipped_on_the_next_ingest() {
        let env = Env::new();
        env.three_files();
        let bad = env.root.join("a.fake");
        fs::write(&bad, "not a transcript at all").unwrap();

        assert_eq!(env.ingest(false), done(2, 1, 2));
        assert_eq!(env.parses.get(), 3);
        let index = env.index();
        assert!(!index.exists("sess-a", 0).unwrap());
        let failed = index.failed_files().unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].transcript_path, bad.to_string_lossy());
        assert_eq!(failed[0].file_hash, hash_of(b"not a transcript at all"));
        assert!(
            failed[0].error.contains("no tool in the header"),
            "{failed:?}"
        );
        let hashes = index.file_hashes().unwrap();
        assert_eq!(hashes.len(), 3);
        assert_eq!(hashes[bad.to_str().unwrap()], failed[0].file_hash);
        drop(index);

        assert_eq!(env.ingest(false), done(0, 3, 0));
        assert_eq!(env.parses.get(), 3);
        let state = IngestState::load(&env.cfg.home.join("ingest-state.json")).unwrap();
        assert_eq!((state.files_seen, state.files_indexed), (3, 0));
        assert_eq!(env.index().failed_files().unwrap().len(), 1);
        assert!(!env.record_path("sess-a").exists());
    }

    #[test]
    fn a_fixed_file_is_indexed_and_its_error_row_is_gone() {
        let env = Env::new();
        env.three_files();
        fs::write(env.root.join("a.fake"), "not a transcript at all").unwrap();
        assert_eq!(env.ingest(false), done(2, 1, 2));

        write(
            &env.root.join("a.fake"),
            "sess-a",
            "claude-code",
            &[("user", "2026-11-08T03:00:00Z", "", "alpha migration plan")],
        );
        assert_eq!(env.ingest(false), done(1, 2, 1));
        assert_eq!(env.parses.get(), 4);
        let index = env.index();
        assert!(index.failed_files().unwrap().is_empty());
        assert_eq!(index.recall("alpha migration", 20, false).unwrap().len(), 1);
        let hashes = index.file_hashes().unwrap();
        assert_eq!(hashes.len(), 3);
        let error_rows: i64 = rusqlite::Connection::open(env.cfg.home.join("index.sqlite"))
            .unwrap()
            .query_row(
                "SELECT count(*) FROM sessions WHERE id LIKE 'error:%' OR error IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(error_rows, 0);
        assert!(env.record_path("sess-a").is_file());
        drop(index);
        assert_eq!(env.ingest(false), done(0, 3, 0));
    }

    #[test]
    fn a_file_that_stops_parsing_keeps_its_old_rows() {
        let env = Env::new();
        env.three_files();
        env.ingest(false);

        fs::write(env.root.join("a.fake"), "not a transcript at all").unwrap();
        write(
            &env.root.join("c.fake"),
            "codex-c",
            "codex",
            &[("user", "2026-11-08T05:00:00Z", "", "gamma changed")],
        );
        assert_eq!(env.ingest(false), done(1, 2, 1));
        let index = env.index();
        assert_eq!(index.recall("alpha migration", 20, false).unwrap().len(), 2);
        assert_eq!(index.recall("gamma changed", 20, false).unwrap().len(), 1);
        assert_eq!(index.turns_for_session("sess-a").unwrap().len(), 2);
        let failed = index.failed_files().unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].file_hash, hash_of(b"not a transcript at all"));
        assert_eq!(index.file_hashes().unwrap().len(), 3);
        drop(index);

        let parsed = env.parses.get();
        assert_eq!(env.ingest(false), done(0, 3, 0));
        assert_eq!(env.parses.get(), parsed);
    }

    #[test]
    fn a_failure_is_forgotten_once_no_adapter_claims_the_file() {
        let env = Env::new();
        env.three_files();
        write(
            &env.root.join("flaky.fake"),
            "sess-flaky",
            "claude-code",
            &[("user", "2026-11-08T06:00:00Z", "", "flaky words")],
        );
        env.broken.set(true);
        env.ingest(false);
        assert_eq!(env.index().failed_files().unwrap().len(), 1);
        env.ignored.set(true);
        env.ingest(false);
        let index = env.index();
        assert!(index.failed_files().unwrap().is_empty());
        assert_eq!(index.file_hashes().unwrap().len(), 3);
    }

    #[test]
    fn a_full_ingest_parses_a_failed_file_again() {
        let env = Env::new();
        env.three_files();
        write(
            &env.root.join("flaky.fake"),
            "sess-flaky",
            "claude-code",
            &[("user", "2026-11-08T06:00:00Z", "", "flaky words")],
        );
        env.broken.set(true);
        assert_eq!(env.ingest(false), done(3, 1, 3));
        assert_eq!(env.index().failed_files().unwrap().len(), 1);

        env.broken.set(false);
        assert_eq!(env.ingest(false), done(0, 4, 0));
        assert!(!env.index().exists("sess-flaky", 0).unwrap());

        assert_eq!(env.ingest(true), done(4, 0, 1));
        let index = env.index();
        assert!(index.failed_files().unwrap().is_empty());
        assert_eq!(index.recall("flaky words", 20, false).unwrap().len(), 1);

        drop(index);
        env.broken.set(true);
        let err = ingest_with(&env.cfg, Some(&env.ws), true, &env.adapters).unwrap_err();
        assert!(matches!(err, Error::FullIngestRefused(_)), "{err}");
        let summary = run_with(&env.cfg, Some(&env.ws), true, true, &env.adapters, None).unwrap();
        assert_eq!(summary, done(3, 1, 0));
        let index = env.index();
        assert_eq!(index.failed_files().unwrap().len(), 1);
        assert!(!index.exists("sess-flaky", 0).unwrap());
    }

    #[test]
    fn a_failure_is_recorded_redacted() {
        let env = Env::new();
        fs::write(env.root.join("leaky.fake"), "aws AKIAFAKEFAKEFAKE0000\n").unwrap();
        assert_eq!(env.ingest(false), done(0, 1, 0));
        let failed = env.index().failed_files().unwrap();
        assert_eq!(failed.len(), 1);
        assert!(failed[0].error.contains("[redacted:aws]"), "{failed:?}");
        assert!(!failed[0].error.contains("AKIAFAKE"), "{failed:?}");
        let file = fs::read(env.cfg.home.join("index.sqlite")).unwrap();
        assert!(!file.windows(8).any(|w| w == b"AKIAFAKE"));
    }

    #[test]
    fn a_bad_file_does_not_stop_the_rest_of_a_first_ingest() {
        let env = Env::new();
        env.three_files();
        fs::write(env.root.join("a.fake"), "\tx").unwrap();
        assert_eq!(env.ingest(false), done(2, 1, 2));
        assert!(!env.index().exists("sess-a", 0).unwrap());
        assert!(env.index().exists("sess-b", 0).unwrap());
        assert!(env.index().exists("codex-c", 0).unwrap());
    }

    #[test]
    fn a_file_reached_through_two_roots_is_ingested_once() {
        let env = Env::new();
        env.three_files();
        let adapters: Vec<Box<dyn Adapter>> = vec![
            Box::new(Fake {
                ws: Some(env.ws.root.clone()),
                ..Fake::new(vec![env.root.clone(), env.root.join("nested")])
            }),
            Box::new(Fake {
                ws: Some(env.ws.root.clone()),
                ..Fake::new(vec![env.root.clone()])
            }),
        ];
        for full in [false, true] {
            let summary = ingest_with(&env.cfg, Some(&env.ws), full, &adapters).unwrap();
            assert_eq!(summary, if full { done(3, 0, 0) } else { done(3, 0, 3) });
            assert_eq!(env.index().turns_for_session("sess-b").unwrap().len(), 2);
        }
    }

    #[test]
    fn ingest_without_any_transcripts_still_writes_an_index_and_state() {
        let env = Env::new();
        assert_eq!(env.ingest(false), done(0, 0, 0));
        assert_eq!(env.ingest(true), done(0, 0, 0));
        let state = IngestState::load(&env.cfg.home.join("ingest-state.json")).unwrap();
        assert_eq!((state.files_seen, state.files_indexed), (0, 0));
        assert!(env
            .index()
            .recall("anything", 20, false)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_tick_that_indexed_nothing_leaves_the_rollup_alone() {
        let env = Env::new();
        env.three_files();
        assert_eq!(env.ingest(false), done(3, 0, 3));
        let path = env.cfg.home.join("rollup.sqlite");
        let drop_a = || {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute("DELETE FROM sessions WHERE id = 'sess-a'", [])
                .unwrap();
        };
        drop_a();
        assert_eq!(env.ingest(false), done(0, 3, 0));
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-a").unwrap().is_none());
        drop(rollup);
        env.ingest(true);
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-a").unwrap().is_some());
        drop(rollup);
        crate::rollup::remove(&env.cfg.home).unwrap();
        assert_eq!(env.ingest(false), done(0, 3, 0));
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-a").unwrap().is_some());
    }

    #[test]
    fn a_refresh_that_did_not_finish_is_finished_by_a_tick_that_changed_nothing() {
        let env = Env::new();
        env.three_files();
        assert_eq!(env.ingest(false), done(3, 0, 3));
        assert!(!env.cfg.home.join(ROLLUP_PENDING).exists());
        let path = env.cfg.home.join("rollup.sqlite");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute("DELETE FROM sessions WHERE id = 'sess-a'", [])
            .unwrap();
        drop(conn);
        fs::write(env.cfg.home.join(ROLLUP_PENDING), b"").unwrap();
        assert_eq!(env.ingest(false), done(0, 3, 0));
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-a").unwrap().is_some());
        drop(rollup);
        assert!(!env.cfg.home.join(ROLLUP_PENDING).exists());
    }

    #[test]
    fn a_rollup_in_another_format_is_rebuilt_by_a_tick_that_changed_nothing() {
        let env = Env::new();
        env.three_files();
        assert_eq!(env.ingest(false), done(3, 0, 3));
        let path = env.cfg.home.join("rollup.sqlite");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("PRAGMA user_version = 14").unwrap();
        drop(conn);
        assert!(crate::rollup::Rollup::open(&env.cfg.home)
            .unwrap()
            .is_none());
        assert_eq!(env.ingest(false), done(0, 3, 0));
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-a").unwrap().is_some());
    }

    #[test]
    fn the_rollup_is_refreshed_every_so_many_files_only_when_something_was_indexed() {
        let env = Env::new();
        for n in 0..=ROLLUP_EVERY {
            write(
                &env.root.join(format!("s{n}.fake")),
                &format!("sess-{n}"),
                "claude-code",
                &[("user", "2026-11-08T03:00:00Z", "", "a question")],
            );
        }
        let rollups = |env: &Env| {
            let mut at = Vec::new();
            let mut on = |p: &Progress| {
                if p.rollup {
                    at.push(p.files_done);
                }
            };
            run(&env.cfg, Some(&env.ws), false, &env.adapters, Some(&mut on)).unwrap();
            at
        };
        assert_eq!(rollups(&env), vec![ROLLUP_EVERY]);
        assert!(rollups(&env).is_empty());
    }

    fn refreshes_in_a_tick(env: &Env) -> u32 {
        REFRESHES.with(|n| n.set(0));
        run(&env.cfg, Some(&env.ws), false, &env.adapters, None).unwrap();
        REFRESHES.with(|n| n.get())
    }

    fn many_files(env: &Env) {
        for n in 0..=ROLLUP_EVERY + 1 {
            write(
                &env.root.join(format!("s{n}.fake")),
                &format!("sess-{n}"),
                "claude-code",
                &[("user", "2026-11-08T03:00:00Z", "", "a question")],
            );
        }
        env.ingest(false);
    }

    #[test]
    fn an_incremental_tick_indexing_one_file_among_many_refreshes_once() {
        let env = Env::new();
        many_files(&env);
        write(
            &env.root.join("new.fake"),
            "sess-new",
            "claude-code",
            &[("user", "2026-11-08T03:00:00Z", "", "a question")],
        );
        assert_eq!(refreshes_in_a_tick(&env), 1);
        assert!(!env.cfg.home.join(ROLLUP_PENDING).exists());
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-new").unwrap().is_some());
    }

    #[test]
    fn a_file_indexed_after_the_walk_refresh_is_refreshed_at_the_end() {
        let env = Env::new();
        many_files(&env);
        write(
            &env.root.join("new.fake"),
            "sess-new",
            "claude-code",
            &[("user", "2026-11-08T03:00:00Z", "", "a question")],
        );
        let old = env.root.join("old.fake");
        write(
            &old,
            "sess-old",
            "claude-code",
            &[("user", "2026-11-08T03:00:00Z", "", "a question")],
        );
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH)
            .unwrap();
        assert_eq!(refreshes_in_a_tick(&env), 2);
        assert!(!env.cfg.home.join(ROLLUP_PENDING).exists());
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-old").unwrap().is_some());
    }

    #[test]
    fn a_file_that_now_fails_to_parse_leaves_the_rollup_by_a_tick_that_indexed_nothing() {
        let env = Env::new();
        env.three_files();
        assert_eq!(env.ingest(false), done(3, 0, 3));
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-a").unwrap().is_some());
        drop(rollup);
        fs::write(env.root.join("a.fake"), "not a transcript at all").unwrap();
        assert_eq!(env.ingest(false), done(0, 3, 0));
        let rollup = crate::rollup::Rollup::open(&env.cfg.home).unwrap().unwrap();
        assert!(rollup.session("sess-a").unwrap().is_none());
        assert!(rollup.session("sess-b").unwrap().is_some());
        drop(rollup);
        assert!(!env.cfg.home.join(ROLLUP_PENDING).exists());
    }

    #[test]
    fn the_real_adapters_are_the_default() {
        let env = Env::new();
        let summary = ingest(&env.cfg, Some(&env.ws), false).unwrap();
        assert_eq!(summary, done(0, 0, 0));
    }

    #[test]
    fn progress_reports_each_file_newest_first_and_history_needs_no_workspace() {
        let env = Env::new();
        env.three_files();
        let now = std::time::SystemTime::now();
        for (name, age) in [("a.fake", 0), ("nested/dir/b.fake", 60), ("c.fake", 120)] {
            let path = env.root.join(name);
            if !path.exists() {
                continue;
            }
            let file = File::options().write(true).open(&path).unwrap();
            file.set_modified(now - std::time::Duration::from_secs(age))
                .unwrap();
        }
        let mut seen: Vec<Progress> = Vec::new();
        let summary = run(
            &env.cfg,
            None,
            false,
            &env.adapters,
            Some(&mut |p: &Progress| seen.push(p.clone())),
        )
        .unwrap();
        let IngestSummary::Done {
            indexed, derived, ..
        } = summary
        else {
            panic!("{summary:?}");
        };
        assert_eq!(derived, 0, "no workspace, no records");
        assert_eq!(seen.len() as u64, indexed);
        let last = seen.last().unwrap();
        assert_eq!(last.files_done, last.files_total);
        assert_eq!(last.bytes_done, last.bytes_total);
        assert!(seen[0].path.ends_with("a.fake"), "{:?}", seen[0].path);
        assert!(seen.windows(2).all(|w| w[0].modified >= w[1].modified));
        assert!(!env.ws.root.join(".cyber").exists());
        assert!(env.cfg.home.join("rollup.sqlite").exists());
    }
}
