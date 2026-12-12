use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use time::{OffsetDateTime, UtcOffset};

use crate::adapters::{RawTurn, Role};
use crate::error::{Error, Result};
use crate::records::Tool;
use crate::redact::{redact, Redacted};
use crate::scope::StoredScope;
use crate::util::FIXED_TS;

pub const FILE_NAME: &str = "index.sqlite";

pub const MAX_LIMIT: usize = 200;

const FORMAT_VERSION: i64 = 2;

const FORMAT_1: i64 = 1;

const ERROR_ID_PREFIX: &str = "error:";

const DDL: &str = "\
CREATE TABLE sessions(id TEXT PRIMARY KEY, tool TEXT NOT NULL, transcript_path TEXT NOT NULL, first_turn TEXT, last_turn TEXT, file_hash TEXT NOT NULL, error TEXT);
CREATE INDEX sessions_path ON sessions(transcript_path);
CREATE VIRTUAL TABLE turns USING fts5(session_id UNINDEXED, ordinal UNINDEXED, role UNINDEXED, ts UNINDEXED, tool_name UNINDEXED, text, tokenize='unicode61 remove_diacritics 2');
CREATE TABLE turn_keys(session_id TEXT NOT NULL, ordinal INTEGER NOT NULL, turn INTEGER NOT NULL, PRIMARY KEY(session_id, ordinal)) WITHOUT ROWID;
PRAGMA user_version=2;";

const UPGRADE_1_TO_2: &str = "\
CREATE TABLE turn_keys(session_id TEXT NOT NULL, ordinal INTEGER NOT NULL, turn INTEGER NOT NULL, PRIMARY KEY(session_id, ordinal)) WITHOUT ROWID;
INSERT INTO turn_keys SELECT session_id, ordinal, rowid FROM turns;
PRAGMA user_version=2;";

pub const OPENING_WINDOW: i64 = 12;

const SCAN_CHUNK: usize = 500;

#[cfg(test)]
thread_local! {
    pub(crate) static USER_TURN_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

const RANK_SQL: &str =
    "SELECT rowid, bm25(turns) FROM turns WHERE turns MATCH ?1 ORDER BY bm25(turns)";

const RECALL_ROW_SQL: &str = "SELECT session_id, ordinal, role, ts, tool_name, snippet(turns, 5, '', '', '…', 24) FROM turns WHERE turns MATCH ?1 AND rowid = ?2";

const TURNS_TOKENIZER: &str = "tokenize='unicode61 remove_diacritics 2'";

const FAILED_RESULTS_SCAN_SQL: &str = "SELECT session_id, CAST(ordinal AS INTEGER), role, ts, tool_name, substr(text, 1, ?2) FROM turns WHERE role = 'tool' AND ts >= ?1 AND (substr(text, 1, 10) = 'Exit code ' OR substr(text, 1, 11) = 'Exit code: ' OR substr(text, 1, 16) = '<tool_use_error>') ORDER BY session_id, CAST(ordinal AS INTEGER)";

const FAILED_RESULTS_PREFILTERED_SQL: &str = "SELECT session_id, CAST(ordinal AS INTEGER), role, ts, tool_name, substr(text, 1, ?2) FROM turns WHERE turns MATCH 'text: ^\"exit code\" OR text: ^\"tool use error\"' AND role = 'tool' AND ts >= ?1 AND (substr(text, 1, 10) = 'Exit code ' OR substr(text, 1, 11) = 'Exit code: ' OR substr(text, 1, 16) = '<tool_use_error>') ORDER BY session_id, CAST(ordinal AS INTEGER)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub ordinal: u32,
    pub role: Role,
    pub ts: OffsetDateTime,
    pub tool_name: Option<String>,
    pub text: Redacted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redaction {
    pub ordinal: u32,
    pub role: String,
    pub kind: String,
    pub example: bool,
    pub call: Option<u32>,
}

const REDACTIONS_DDL: &str = "\
CREATE TABLE IF NOT EXISTS redactions(session_id TEXT NOT NULL, ordinal INTEGER NOT NULL, n INTEGER NOT NULL, role TEXT NOT NULL, kind TEXT NOT NULL, example INTEGER NOT NULL, call INTEGER, PRIMARY KEY(session_id, ordinal, n)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS index_meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;";

const FILE_STATS_DDL: &str = "\
CREATE TABLE IF NOT EXISTS file_stats(path TEXT PRIMARY KEY, size INTEGER NOT NULL, mtime_ns INTEGER NOT NULL, inode INTEGER NOT NULL, hash TEXT NOT NULL, parser TEXT NOT NULL, ignored INTEGER NOT NULL) WITHOUT ROWID;";

const SESSION_SCOPES_DDL: &str = "\
CREATE TABLE IF NOT EXISTS session_scopes(session_id TEXT PRIMARY KEY, kind TEXT NOT NULL, key TEXT, folder TEXT, root TEXT, resolved_at TEXT NOT NULL) WITHOUT ROWID;";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStat {
    pub size: u64,
    pub mtime_ns: i64,
    pub inode: u64,
    pub hash: String,
    pub parser: String,
    pub ignored: bool,
}

impl Turn {
    pub fn from_raw(raw: RawTurn) -> Turn {
        Turn::from_raw_counted(raw).0
    }

    pub fn from_raw_counted(raw: RawTurn) -> (Turn, Vec<crate::redact::Hit>) {
        let (text, hits) = crate::redact::redact_counted(&raw.text);
        let turn = Turn {
            ordinal: raw.ordinal,
            role: raw.role,
            ts: raw.ts,
            tool_name: raw.tool_name.map(|name| redact(&name).as_str().to_owned()),
            text,
        };
        (turn, hits)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SessionSource<'a> {
    pub id: &'a str,
    pub tool: Tool,
    pub transcript_path: &'a Path,
    pub file_hash: &'a str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub session: String,
    pub tool: String,
    pub ordinal: u32,
    pub role: String,
    pub ts: String,
    pub tool_name: Option<String>,
    pub snippet: String,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTurn {
    pub ordinal: u32,
    pub role: String,
    pub ts: String,
    pub tool_name: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTurn {
    pub session: String,
    pub ordinal: u32,
    pub role: String,
    pub ts: String,
    pub tool_name: Option<String>,
    pub text: String,
}

pub const MARK_HEAD: usize = 2_000;
pub const MARK_TAIL: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnMark {
    pub ordinal: u32,
    pub role: String,
    pub ts: String,
    pub tool_name: Option<String>,
    pub head: String,
    pub tail: Option<String>,
    pub file: Option<String>,
    pub about: Option<String>,
    pub command: Option<String>,
    pub call: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChipAsk {
    pub session: String,
    pub at: OffsetDateTime,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedFile {
    pub transcript_path: String,
    pub file_hash: String,
    pub error: String,
}

#[derive(Debug)]
pub struct Index {
    conn: Connection,
    path: PathBuf,
    format: i64,
}

impl Index {
    pub fn open(home: &Path, create: bool) -> Result<Index> {
        Index::open_in(home, create, false)
    }

    pub fn open_read_only(home: &Path) -> Result<Index> {
        Index::open_in(home, false, true)
    }

    fn open_in(home: &Path, create: bool, read_only: bool) -> Result<Index> {
        let path = home.join(FILE_NAME);
        let present = match fs::metadata(&path) {
            Ok(_) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(Error::io_at(&path, e)),
        };
        if !present && !create {
            return Err(Error::MissingIndex);
        }
        if !present {
            fs::create_dir_all(home).map_err(|e| Error::io_at(home, e))?;
        }
        Index::open_at(path, create, read_only)
    }

    fn open_at(path: PathBuf, create: bool, read_only: bool) -> Result<Index> {
        let mut flags = if read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX
        };
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let mut conn = Connection::open_with_flags(&path, flags)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let empty: bool = conn.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM sqlite_master)",
            [],
            |row| row.get(0),
        )?;
        let mut format = version;
        if version == FORMAT_VERSION {
            if create {
                tune_for_writing(&conn)?;
                ensure_redactions(&conn, false)?;
                conn.execute_batch(FILE_STATS_DDL)?;
                conn.execute_batch(SESSION_SCOPES_DDL)?;
            }
        } else if version == FORMAT_1 {
            if create {
                tune_for_writing(&conn)?;
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                tx.execute_batch(UPGRADE_1_TO_2)?;
                tx.commit()?;
                ensure_redactions(&conn, false)?;
                conn.execute_batch(FILE_STATS_DDL)?;
                conn.execute_batch(SESSION_SCOPES_DDL)?;
                format = FORMAT_VERSION;
            }
        } else if version == 0 && empty {
            if !create {
                return Err(Error::MissingIndex);
            }
            tune_for_writing(&conn)?;
            let tx = conn.transaction()?;
            tx.execute_batch(DDL)?;
            tx.commit()?;
            ensure_redactions(&conn, true)?;
            conn.execute_batch(FILE_STATS_DDL)?;
            conn.execute_batch(SESSION_SCOPES_DDL)?;
            format = FORMAT_VERSION;
        } else {
            let message = format!(
                "{}: index format {version}, expected 1 or 2; it was written by another version of cyber. Use that version, or rebuild with cyber ingest --full (it refuses when that would drop sessions whose transcripts are gone)",
                path.display()
            );
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                message,
            )));
        }
        Ok(Index { conn, path, format })
    }

    pub fn format(&self) -> i64 {
        self.format
    }

    pub fn rebuild<T>(home: &Path, fill: impl FnOnce(&mut Index) -> Result<T>) -> Result<T> {
        fs::create_dir_all(home).map_err(|e| Error::io_at(home, e))?;
        let target = home.join(FILE_NAME);
        let temp = home.join(format!("{FILE_NAME}.tmp"));
        remove_with_sidecars(&temp)?;
        let built = Index::open_at(temp.clone(), true, false).and_then(|mut index| {
            let value = fill(&mut index)?;
            index.finish()?;
            Ok(value)
        });
        let value = match built {
            Ok(value) => value,
            Err(err) => {
                let _ = remove_with_sidecars(&temp);
                return Err(err);
            }
        };
        remove_if_exists(&with_suffix(&target, "-wal"))?;
        remove_if_exists(&with_suffix(&target, "-shm"))?;
        remove_if_exists(&with_suffix(&temp, "-wal"))?;
        remove_if_exists(&with_suffix(&temp, "-shm"))?;
        fs::rename(&temp, &target).map_err(|e| Error::io_at(&target, e))?;
        Ok(value)
    }

    pub fn put_scope(&mut self, id: &str, scope: &StoredScope) -> Result<()> {
        if self.format != FORMAT_VERSION {
            return Ok(());
        }
        let resolved_at = scope
            .resolved_at
            .to_offset(UtcOffset::UTC)
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|e| {
                Error::Io(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("scope time cannot be indexed: {e}"),
                ))
            })?;
        self.conn
            .prepare_cached(
                "INSERT OR IGNORE INTO session_scopes(session_id, kind, key, folder, root, resolved_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?
            .execute(params![
                id,
                scope.kind,
                scope.key,
                scope.folder.as_deref().map(|p| p.to_string_lossy()),
                scope.root.as_deref().map(|p| p.to_string_lossy()),
                resolved_at,
            ])?;
        Ok(())
    }

    pub fn scopes(&self) -> Result<HashMap<String, StoredScope>> {
        if !has_session_scopes(&self.conn)? {
            return Ok(HashMap::new());
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT session_id, kind, key, folder, root, resolved_at FROM session_scopes",
        )?;
        let rows = stmt.query_map([], |row| {
            let at: String = row.get(5)?;
            let resolved_at =
                OffsetDateTime::parse(&at, &time::format_description::well_known::Rfc3339)
                    .map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            5,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?;
            Ok((
                row.get::<_, String>(0)?,
                StoredScope {
                    kind: row.get(1)?,
                    key: row.get(2)?,
                    folder: row.get::<_, Option<String>>(3)?.map(PathBuf::from),
                    root: row.get::<_, Option<String>>(4)?.map(PathBuf::from),
                    resolved_at,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn scope_folders(&self) -> Result<Vec<PathBuf>> {
        if !has_session_scopes(&self.conn)? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT folder FROM session_scopes WHERE folder IS NOT NULL ORDER BY folder",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows
            .map(|r| r.map(PathBuf::from))
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn keep_scopes_from(&mut self, old: &Path) -> Result<()> {
        crate::full_guard::keep_scopes(&self.conn, old)
    }

    pub(crate) fn sessions_lost_from(&self, old: &Path) -> Result<u64> {
        crate::full_guard::lost_in_rebuild(&self.conn, old)
    }

    pub(crate) fn finish(self) -> Result<()> {
        let Index { conn, path, .. } = self;
        conn.flush_prepared_statement_cache();
        let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
        if busy != 0 {
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!(
                    "{}: the write-ahead log could not be checkpointed",
                    path.display()
                ),
            )));
        }
        let mode: String =
            conn.pragma_update_and_check(None, "journal_mode", "DELETE", |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("delete") {
            return Err(Error::Io(io::Error::other(format!(
                "{}: journal mode is {mode}, not delete",
                path.display()
            ))));
        }
        conn.close().map_err(|(_, err)| Error::Sqlite(err))
    }

    pub(crate) fn absorb(&mut self, part: &Path) -> Result<u64> {
        if self.format != FORMAT_VERSION {
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: index format {}, expected {FORMAT_VERSION}; run cyber ingest first",
                    self.path.display(),
                    self.format
                ),
            )));
        }
        self.conn
            .execute("ATTACH DATABASE ?1 AS part", [part.to_string_lossy()])?;
        let copied = self.absorb_attached();
        let detached = self.conn.execute_batch("DETACH DATABASE part");
        let copied = copied?;
        detached?;
        Ok(copied)
    }

    fn absorb_attached(&mut self) -> Result<u64> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let ids: Vec<String> = {
            let mut stmt =
                tx.prepare("SELECT id FROM part.sessions WHERE error IS NULL ORDER BY id")?;
            let rows = stmt.query_map([], |row| row.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let clashing: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT DISTINCT m.id FROM main.sessions m JOIN part.sessions p \
                 ON (m.id = p.id OR m.transcript_path = p.transcript_path) WHERE p.error IS NULL",
            )?;
            let rows = stmt.query_map([], |row| row.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for id in &clashing {
            delete_turns(&tx, id)?;
            tx.execute("DELETE FROM main.sessions WHERE id = ?1", [id])?;
            delete_scope(&tx, id)?;
        }
        let redactions = has_redactions(&tx)?
            && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM part.sqlite_master WHERE name = 'redactions')",
                [],
                |row| row.get::<_, bool>(0),
            )?;
        {
            let mut read = tx.prepare(
                "SELECT t.ordinal, t.role, t.ts, t.tool_name, t.text FROM part.turn_keys k \
                 JOIN part.turns t ON t.rowid = k.turn WHERE k.session_id = ?1 ORDER BY k.ordinal",
            )?;
            let mut insert = tx.prepare(
                "INSERT INTO main.turns(session_id, ordinal, role, ts, tool_name, text) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            let mut key = tx.prepare(
                "INSERT INTO main.turn_keys(session_id, ordinal, turn) VALUES (?1, ?2, ?3)",
            )?;
            let mut session = tx.prepare(
                "INSERT OR REPLACE INTO main.sessions(id, tool, transcript_path, first_turn, last_turn, file_hash, error) \
                 SELECT id, tool, transcript_path, first_turn, last_turn, file_hash, NULL FROM part.sessions WHERE id = ?1",
            )?;
            let mut scope = tx.prepare(
                "INSERT OR IGNORE INTO main.session_scopes(session_id, kind, key, folder, root, resolved_at) \
                 SELECT session_id, kind, key, folder, root, resolved_at FROM part.session_scopes WHERE session_id = ?1",
            )?;
            let mut redacted = tx.prepare(
                "INSERT OR REPLACE INTO main.redactions(session_id, ordinal, n, role, kind, example, call) \
                 SELECT session_id, ordinal, n, role, kind, example, call FROM part.redactions WHERE session_id = ?1",
            )?;
            for id in &ids {
                let mut rows = read.query([id])?;
                while let Some(row) = rows.next()? {
                    let ordinal: i64 = row.get(0)?;
                    insert.execute(params![
                        id,
                        ordinal,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, String>(4)?,
                    ])?;
                    key.execute(params![id, ordinal, tx.last_insert_rowid()])?;
                }
                session.execute([id])?;
                scope.execute([id])?;
                if redactions {
                    redacted.execute([id])?;
                }
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO main.file_stats(path, size, mtime_ns, inode, hash, parser, ignored) \
             SELECT path, size, mtime_ns, inode, hash, parser, ignored FROM part.file_stats",
            [],
        )?;
        tx.commit()?;
        Ok(ids.len() as u64)
    }

    pub fn replace_session(&mut self, session: &SessionSource<'_>, turns: &[Turn]) -> Result<()> {
        self.replace_session_with(session, turns, &[])
    }

    pub fn replace_session_with(
        &mut self,
        session: &SessionSource<'_>,
        turns: &[Turn],
        redactions: &[Redaction],
    ) -> Result<()> {
        let first_turn = turns.first().map(|turn| format_ts(turn.ts)).transpose()?;
        let last_turn = turns.last().map(|turn| format_ts(turn.ts)).transpose()?;
        let path = session.transcript_path.to_string_lossy();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let others: Vec<(String, bool)> = {
            let mut stmt = tx.prepare_cached(
                "SELECT id, first_turn IS NOT NULL FROM sessions \
                 WHERE transcript_path = ?1 AND id != ?2",
            )?;
            let rows = stmt.query_map(params![path, session.id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for (id, has_turns) in &others {
            if *has_turns {
                delete_turns(&tx, id)?;
            }
            tx.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
            delete_scope(&tx, id)?;
        }
        if session_row_exists(&tx, session.id)? {
            delete_turns(&tx, session.id)?;
        }
        {
            let mut insert = tx.prepare_cached(
                "INSERT INTO turns(session_id, ordinal, role, ts, tool_name, text) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            let mut key = tx.prepare_cached(
                "INSERT INTO turn_keys(session_id, ordinal, turn) VALUES (?1, ?2, ?3)",
            )?;
            for turn in turns {
                insert.execute(params![
                    session.id,
                    turn.ordinal,
                    turn.role.as_str(),
                    format_ts(turn.ts)?,
                    turn.tool_name,
                    turn.text.as_str(),
                ])?;
                key.execute(params![session.id, turn.ordinal, tx.last_insert_rowid()])?;
            }
        }
        if !redactions.is_empty() && has_redactions(&tx)? {
            let mut insert = tx.prepare_cached(
                "INSERT OR REPLACE INTO redactions(session_id, ordinal, n, role, kind, example, call) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (n, r) in redactions.iter().enumerate() {
                insert.execute(params![
                    session.id, r.ordinal, n as i64, r.role, r.kind, r.example, r.call,
                ])?;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO sessions(id, tool, transcript_path, first_turn, last_turn, file_hash, error) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)",
            params![
                session.id,
                session.tool.as_str(),
                path,
                first_turn,
                last_turn,
                session.file_hash,
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn record_failure(
        &mut self,
        tool: Tool,
        transcript_path: &Path,
        file_hash: &str,
        error: &Redacted,
    ) -> Result<()> {
        let path = transcript_path.to_string_lossy();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let marked = tx.execute(
            "UPDATE sessions SET file_hash = ?2, error = ?3 WHERE transcript_path = ?1",
            params![path, file_hash, error.as_str()],
        )?;
        if marked == 0 {
            tx.execute(
                "INSERT OR REPLACE INTO sessions(id, tool, transcript_path, first_turn, last_turn, file_hash, error) \
                 VALUES (?1, ?2, ?3, NULL, NULL, ?4, ?5)",
                params![
                    format!("{ERROR_ID_PREFIX}{path}"),
                    tool.as_str(),
                    path,
                    file_hash,
                    error.as_str(),
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn forget_failure(&mut self, transcript_path: &str) -> Result<bool> {
        let id = format!("{ERROR_ID_PREFIX}{transcript_path}");
        let removed = self.conn.execute(
            "DELETE FROM sessions WHERE transcript_path = ?1 AND error IS NOT NULL AND id = ?2",
            params![transcript_path, id],
        )?;
        if removed > 0 {
            delete_scope(&self.conn, &id)?;
        }
        Ok(removed > 0)
    }

    pub fn failed_files(&self) -> Result<Vec<FailedFile>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT transcript_path, file_hash, error FROM sessions \
             WHERE error IS NOT NULL ORDER BY transcript_path",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(FailedFile {
                transcript_path: row.get(0)?,
                file_hash: row.get(1)?,
                error: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn file_hashes(&self) -> Result<HashMap<String, String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT transcript_path, file_hash FROM sessions")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn file_stats(&self) -> Result<HashMap<String, FileStat>> {
        let has: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'file_stats')",
            [],
            |row| row.get(0),
        )?;
        if !has {
            return Ok(HashMap::new());
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT path, size, mtime_ns, inode, hash, parser, ignored FROM file_stats",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                FileStat {
                    size: row.get::<_, i64>(1)? as u64,
                    mtime_ns: row.get(2)?,
                    inode: row.get::<_, i64>(3)? as u64,
                    hash: row.get(4)?,
                    parser: row.get(5)?,
                    ignored: row.get(6)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_file_stats(&mut self, stats: &[(String, FileStat)], gone: &[String]) -> Result<()> {
        if self.format != FORMAT_VERSION || (stats.is_empty() && gone.is_empty()) {
            return Ok(());
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        {
            let mut put = tx.prepare_cached(
                "INSERT OR REPLACE INTO file_stats(path, size, mtime_ns, inode, hash, parser, ignored) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (path, s) in stats {
                put.execute(params![
                    path,
                    s.size as i64,
                    s.mtime_ns,
                    s.inode as i64,
                    s.hash,
                    s.parser,
                    s.ignored
                ])?;
            }
            let mut del = tx.prepare_cached("DELETE FROM file_stats WHERE path = ?1")?;
            for path in gone {
                del.execute([path])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn session_hashes(&self) -> Result<HashMap<String, (String, String, PathBuf)>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, file_hash, tool, transcript_path FROM sessions WHERE error IS NULL",
        )?;
        let rows = stmt.query_map([], |row| {
            let path: String = row.get(3)?;
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?, PathBuf::from(path))))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn recall(&self, query: &str, limit: usize, raw: bool) -> Result<Vec<Hit>> {
        let limit = limit.min(MAX_LIMIT) as i64;
        let phrase;
        let query = if raw {
            query
        } else {
            phrase = quote_phrase(query);
            &phrase
        };
        let snapshot = self.conn.unchecked_transaction()?;
        let ranked = ranked_top(&snapshot, query, limit as usize)?;
        let mut hits = Vec::with_capacity(ranked.len());
        {
            let mut stmt = snapshot.prepare_cached(RECALL_ROW_SQL)?;
            for (rowid, score) in ranked {
                hits.push(stmt.query_row(params![query, rowid], |row| {
                    Ok(Hit {
                        session: row.get(0)?,
                        tool: String::new(),
                        ordinal: row.get(1)?,
                        role: row.get(2)?,
                        ts: row.get(3)?,
                        tool_name: row.get(4)?,
                        snippet: row.get(5)?,
                        score,
                    })
                })?);
            }
        }
        let mut tool_of = snapshot.prepare_cached("SELECT tool FROM sessions WHERE id = ?1")?;
        for hit in &mut hits {
            hit.tool = tool_of.query_row([&hit.session], |row| row.get(0))?;
        }
        Ok(hits)
    }

    pub fn exists(&self, session: &str, ordinal: u32) -> Result<bool> {
        if !session_row_exists(&self.conn, session)? {
            return Ok(false);
        }
        let sql = if self.format >= 2 {
            "SELECT EXISTS(SELECT 1 FROM turn_keys WHERE session_id = ?1 AND ordinal = ?2)"
        } else {
            "SELECT EXISTS(SELECT 1 FROM turns WHERE session_id = ?1 AND ordinal = ?2)"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        Ok(stmt.query_row(params![session, ordinal], |row| row.get(0))?)
    }

    pub fn redactions(&self, id: &str) -> Result<Vec<Redaction>> {
        if !has_redactions(&self.conn)? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT ordinal, role, kind, example, call FROM redactions WHERE session_id = ?1 ORDER BY ordinal, n",
        )?;
        let rows = stmt.query_map([id], |row| {
            Ok(Redaction {
                ordinal: row.get(0)?,
                role: row.get(1)?,
                kind: row.get(2)?,
                example: row.get(3)?,
                call: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn redactions_since(&self) -> Result<Option<String>> {
        if !has_redactions(&self.conn)? {
            return Ok(Some(String::new()));
        }
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM index_meta WHERE key = 'redactions_since'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(match value.as_deref() {
            Some("full") => None,
            Some(v) => Some(v.to_owned()),
            None => Some(String::new()),
        })
    }

    pub fn turns_for_session(&self, id: &str) -> Result<Vec<StoredTurn>> {
        if !session_row_exists(&self.conn, id)? {
            return Ok(Vec::new());
        }
        let sql = if self.format >= 2 {
            "SELECT k.ordinal, t.role, t.ts, t.tool_name, t.text FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 ORDER BY k.ordinal"
        } else {
            "SELECT ordinal, role, ts, tool_name, text FROM turns WHERE session_id = ?1 ORDER BY ordinal"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let rows = stmt.query_map([id], |row| {
            Ok(StoredTurn {
                ordinal: row.get(0)?,
                role: row.get(1)?,
                ts: row.get(2)?,
                tool_name: row.get(3)?,
                text: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn sub_agents(&self, parent: &str) -> Result<Vec<String>> {
        let prefix = format!("{parent}-agent-");
        let mut stmt = self
            .conn
            .prepare_cached("SELECT id FROM sessions WHERE substr(id, 1, ?2) = ?1 ORDER BY id")?;
        let rows = stmt.query_map(params![prefix, prefix.len() as i64], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn note_mentions(&self, id: &str) -> Result<Vec<StoredTurn>> {
        if !session_row_exists(&self.conn, id)? {
            return Ok(Vec::new());
        }
        let filter = "(instr(t.text, '.md') > 0 OR instr(t.text, '[[') > 0) \
             AND (t.role <> 'tool' OR (t.tool_name IS NOT NULL \
             AND substr(t.text, 1, length(t.tool_name) + 1) = t.tool_name || ' '))";
        let sql = if self.format >= 2 {
            format!("SELECT k.ordinal, t.role, t.ts, t.tool_name, t.text FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 AND {filter} ORDER BY k.ordinal")
        } else {
            format!("SELECT t.ordinal, t.role, t.ts, t.tool_name, t.text FROM turns t WHERE t.session_id = ?1 AND {filter} ORDER BY CAST(t.ordinal AS INTEGER)")
        };
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let rows = stmt.query_map([id], |row| {
            Ok(StoredTurn {
                ordinal: row.get(0)?,
                role: row.get(1)?,
                ts: row.get(2)?,
                tool_name: row.get(3)?,
                text: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn calls_holding(&self, id: &str, needle: &str) -> Result<Vec<StoredTurn>> {
        self.call_rows(id, Some(needle))
    }

    pub fn calls(&self, id: &str) -> Result<Vec<StoredTurn>> {
        self.call_rows(id, None)
    }

    fn call_rows(&self, id: &str, needle: Option<&str>) -> Result<Vec<StoredTurn>> {
        if !session_row_exists(&self.conn, id)? {
            return Ok(Vec::new());
        }
        let filter = "(?2 IS NULL OR instr(t.text, ?2) > 0) AND t.role = 'tool' AND t.tool_name IS NOT NULL \
             AND substr(t.text, 1, length(t.tool_name) + 1) = t.tool_name || ' '";
        let sql = if self.format >= 2 {
            format!("SELECT k.ordinal, t.role, t.ts, t.tool_name, t.text FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 AND {filter} ORDER BY k.ordinal")
        } else {
            format!("SELECT t.ordinal, t.role, t.ts, t.tool_name, t.text FROM turns t WHERE t.session_id = ?1 AND {filter} ORDER BY CAST(t.ordinal AS INTEGER)")
        };
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(rusqlite::params![id, needle], |row| {
            Ok(StoredTurn {
                ordinal: row.get(0)?,
                role: row.get(1)?,
                ts: row.get(2)?,
                tool_name: row.get(3)?,
                text: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn turn_counts(&self) -> Result<HashMap<String, u64>> {
        let sql = if self.format >= 2 {
            "SELECT session_id, COUNT(*) FROM turn_keys GROUP BY session_id"
        } else {
            "SELECT session_id, COUNT(*) FROM turns GROUP BY session_id"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let rows = stmt.query_map([], |row| {
            let count: i64 = row.get(1)?;
            Ok((row.get(0)?, u64::try_from(count).unwrap_or(0)))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn session_count(&self) -> Result<u64> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    pub fn sessions_with_turns(&self) -> Result<HashSet<String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT id FROM sessions WHERE first_turn IS NOT NULL")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn sessions_with_turns_count(&self) -> Result<u64> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sessions WHERE first_turn IS NOT NULL",
            [],
            |r| r.get(0),
        )?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    pub fn sources(&self) -> Result<HashMap<String, (String, PathBuf)>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT id, tool, transcript_path FROM sessions")?;
        let rows = stmt.query_map([], |row| {
            let path: String = row.get(2)?;
            Ok((row.get(0)?, (row.get(1)?, PathBuf::from(path))))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn source(&self, id: &str) -> Result<Option<(String, PathBuf)>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT tool, transcript_path FROM sessions WHERE id = ?1")?;
        let mut rows = stmt.query_map([id], |row| {
            let path: String = row.get(1)?;
            Ok((row.get(0)?, PathBuf::from(path)))
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn openings(&self, n: usize, max_chars: usize) -> Result<HashMap<String, Vec<String>>> {
        let sql = if self.format >= 2 {
            "SELECT k.session_id, substr(t.text, 1, ?2) FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.ordinal < ?1 AND t.role = 'user' ORDER BY k.session_id, k.ordinal"
        } else {
            "SELECT session_id, substr(text, 1, ?2) FROM turns WHERE CAST(ordinal AS INTEGER) < ?1 AND role = 'user' ORDER BY session_id, CAST(ordinal AS INTEGER)"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let max = i64::try_from(max_chars).unwrap_or(i64::MAX);
        let rows = stmt.query_map(params![OPENING_WINDOW, max], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        for row in rows {
            let (id, text) = row?;
            let turns = out.entry(id).or_default();
            if turns.len() < n {
                turns.push(text);
            }
        }
        Ok(out)
    }

    pub fn sessions_between(
        &self,
        start: OffsetDateTime,
        end: OffsetDateTime,
    ) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT session_id FROM turns WHERE ts >= ?1 AND ts < ?2 ORDER BY session_id",
        )?;
        let rows = stmt.query_map(params![format_ts(start)?, format_ts(end)?], |row| {
            row.get(0)
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn sessions_active_since(&self, since: OffsetDateTime) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id FROM sessions WHERE error IS NULL AND last_turn >= ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([format_ts(since)?], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn user_turns_since(
        &self,
        since: OffsetDateTime,
        max_chars: usize,
    ) -> Result<Vec<SessionTurn>> {
        #[cfg(test)]
        USER_TURN_SCANS.with(|n| n.set(n.get() + 1));
        let mut stmt = self.conn.prepare_cached(
            "SELECT session_id, CAST(ordinal AS INTEGER), role, ts, tool_name, text FROM turns WHERE role = 'user' AND ts >= ?1 AND length(text) <= ?2 ORDER BY session_id, CAST(ordinal AS INTEGER)",
        )?;
        let max = i64::try_from(max_chars).unwrap_or(i64::MAX);
        let rows = stmt.query_map(params![format_ts(since)?, max], session_turn_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn failed_results_since(
        &self,
        since: OffsetDateTime,
        max_chars: usize,
    ) -> Result<Vec<SessionTurn>> {
        let sql = if self.turns_tokenizer_is_ours()? {
            FAILED_RESULTS_PREFILTERED_SQL
        } else {
            FAILED_RESULTS_SCAN_SQL
        };
        self.failed_results_with(sql, since, max_chars)
    }

    fn failed_results_with(
        &self,
        sql: &str,
        since: OffsetDateTime,
        max_chars: usize,
    ) -> Result<Vec<SessionTurn>> {
        let mut stmt = self.conn.prepare_cached(sql)?;
        let max = i64::try_from(max_chars).unwrap_or(i64::MAX);
        let rows = stmt.query_map(params![format_ts(since)?, max], session_turn_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn chip_asks(&self, since: OffsetDateTime, until: OffsetDateTime) -> Result<Vec<ChipAsk>> {
        use time::format_description::well_known::Rfc3339;
        let sql = if self.turns_tokenizer_is_ours()? {
            "SELECT DISTINCT session_id FROM turns WHERE turns MATCH 'text: chip' AND role = 'tool' AND ts >= ?1 AND ts <= ?2 ORDER BY session_id"
        } else {
            "SELECT DISTINCT session_id FROM turns WHERE role = 'tool' AND ts >= ?1 AND ts <= ?2 AND text LIKE '%chip%' ORDER BY session_id"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let sessions: Vec<String> = stmt
            .query_map(params![format_ts(since)?, format_ts(until)?], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for session in sessions {
            let turns = self.turns_for_session(&session)?;
            for (i, name) in crate::xray::shell::chip_asks(&turns) {
                let Ok(at) = OffsetDateTime::parse(&turns[i].ts, &Rfc3339) else {
                    continue;
                };
                if at >= since && at <= until {
                    out.push(ChipAsk {
                        session: session.clone(),
                        at,
                        name,
                    });
                }
            }
        }
        out.sort_by(|a, b| (&a.session, a.at).cmp(&(&b.session, b.at)));
        Ok(out)
    }

    fn turns_tokenizer_is_ours(&self) -> Result<bool> {
        let sql: Option<String> = self
            .conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'turns'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(sql.is_some_and(|sql| sql.contains(TURNS_TOKENIZER)))
    }

    pub fn turns_before(
        &self,
        session: &str,
        ordinal: u32,
        n: u32,
        max_chars: usize,
    ) -> Result<Vec<SessionTurn>> {
        let sql = if self.format >= 2 {
            "SELECT k.session_id, k.ordinal, t.role, t.ts, t.tool_name, substr(t.text, 1, ?4) FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 AND k.ordinal < ?2 AND k.ordinal >= ?3 ORDER BY k.ordinal DESC"
        } else {
            "SELECT session_id, CAST(ordinal AS INTEGER), role, ts, tool_name, substr(text, 1, ?4) FROM turns WHERE session_id = ?1 AND CAST(ordinal AS INTEGER) < ?2 AND CAST(ordinal AS INTEGER) >= ?3 ORDER BY CAST(ordinal AS INTEGER) DESC"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let max = i64::try_from(max_chars).unwrap_or(i64::MAX);
        let rows = stmt.query_map(
            params![session, ordinal, ordinal.saturating_sub(n), max],
            session_turn_row,
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn newest_turn_before(
        &self,
        session: &str,
        ordinal: u32,
        lo: u32,
        max_chars: usize,
        mut pick: impl FnMut(&SessionTurn) -> bool,
    ) -> Result<Option<SessionTurn>> {
        let sql = if self.format >= 2 {
            "SELECT k.session_id, k.ordinal, t.role, t.ts, t.tool_name, substr(t.text, 1, ?4) FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 AND k.ordinal < ?2 AND k.ordinal >= ?3 ORDER BY k.ordinal DESC"
        } else {
            "SELECT session_id, CAST(ordinal AS INTEGER), role, ts, tool_name, substr(text, 1, ?4) FROM turns WHERE session_id = ?1 AND CAST(ordinal AS INTEGER) < ?2 AND CAST(ordinal AS INTEGER) >= ?3 ORDER BY CAST(ordinal AS INTEGER) DESC"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let max = i64::try_from(max_chars).unwrap_or(i64::MAX);
        let mut rows = stmt.query(params![session, ordinal, lo, max])?;
        while let Some(row) = rows.next()? {
            let turn = session_turn_row(row)?;
            if pick(&turn) {
                return Ok(Some(turn));
            }
        }
        Ok(None)
    }

    pub fn turn_marks(
        &self,
        session: &str,
        start: OffsetDateTime,
        end: OffsetDateTime,
    ) -> Result<Vec<TurnMark>> {
        self.turn_marks_between(session, 0, u32::MAX, start, end)
    }

    pub fn turn_marks_between(
        &self,
        session: &str,
        lo: u32,
        hi: u32,
        start: OffsetDateTime,
        end: OffsetDateTime,
    ) -> Result<Vec<TurnMark>> {
        let source = if self.format >= 2 {
            "SELECT k.ordinal AS ordinal, t.role AS role, t.ts AS ts, t.tool_name AS tool_name, t.text AS text FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 AND k.ordinal >= ?6 AND k.ordinal < ?7"
        } else {
            "SELECT CAST(ordinal AS INTEGER) AS ordinal, role, ts, tool_name, text FROM turns WHERE session_id = ?1 AND CAST(ordinal AS INTEGER) >= ?6 AND CAST(ordinal AS INTEGER) < ?7"
        };
        let sql = format!(
            "SELECT ordinal, role, ts, tool_name, head, tail, \
               coalesce(json_extract(input, '$.file_path'), json_extract(input, '$.notebook_path'), json_extract(input, '$.path')), \
               coalesce(json_extract(input, '$.description'), json_extract(input, '$.title')), \
               substr(json_extract(input, '$.command'), 1, ?4), \
               input IS NOT NULL \
             FROM (SELECT ordinal, role, ts, tool_name, \
                     substr(text, 1, ?4) AS head, \
                     CASE WHEN length(text) > ?4 THEN substr(text, -?5) END AS tail, \
                     CASE WHEN role = 'tool' AND tool_name IS NOT NULL \
                       AND substr(text, 1, length(tool_name) + 2) = tool_name || ' {{' \
                       AND json_valid(substr(text, length(tool_name) + 2)) \
                     THEN substr(text, length(tool_name) + 2) END AS input \
                   FROM ({source}) WHERE ts >= ?2 AND ts < ?3) ORDER BY ordinal"
        );
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(
            params![
                session,
                format_ts(start)?,
                format_ts(end)?,
                MARK_HEAD as i64,
                MARK_TAIL as i64,
                lo,
                hi
            ],
            |row| {
                let text_field = |i: usize| -> rusqlite::Result<Option<String>> {
                    match row.get_ref(i)? {
                        rusqlite::types::ValueRef::Text(t) => {
                            Ok(Some(String::from_utf8_lossy(t).into_owned()))
                        }
                        _ => Ok(None),
                    }
                };
                Ok(TurnMark {
                    ordinal: row.get(0)?,
                    role: row.get(1)?,
                    ts: row.get(2)?,
                    tool_name: row.get(3)?,
                    head: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    tail: row.get(5)?,
                    file: text_field(6)?,
                    about: text_field(7)?,
                    command: text_field(8)?,
                    call: row.get::<_, Option<bool>>(9)?.unwrap_or(false),
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn turns_holding(&self, prefix: &str, cap: usize) -> Result<usize> {
        if prefix.is_empty() || !prefix.chars().all(char::is_alphanumeric) {
            return Ok(0);
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT count(*) FROM (SELECT 1 FROM turns WHERE turns MATCH ?1 LIMIT ?2)",
        )?;
        let n: i64 = stmt.query_row(
            params![
                format!("\"{prefix}\"*"),
                i64::try_from(cap).unwrap_or(i64::MAX)
            ],
            |r| r.get(0),
        )?;
        Ok(usize::try_from(n).unwrap_or(0))
    }

    pub fn turn_total(&self) -> Result<u64> {
        let sql = if self.format >= 2 {
            "SELECT count(*) FROM turns_docsize"
        } else {
            "SELECT count(*) FROM turns"
        };
        let n: i64 = self.conn.query_row(sql, [], |r| r.get(0))?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    pub fn last_ordinals(&self) -> Result<HashMap<String, u32>> {
        let sql = if self.format >= 2 {
            "SELECT session_id, MAX(ordinal) FROM turn_keys GROUP BY session_id"
        } else {
            "SELECT session_id, MAX(ordinal) FROM turns GROUP BY session_id"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn last_ordinal(&self, session: &str) -> Result<Option<u32>> {
        let sql = if self.format >= 2 {
            "SELECT MAX(ordinal) FROM turn_keys WHERE session_id = ?1"
        } else {
            "SELECT MAX(CAST(ordinal AS INTEGER)) FROM turns WHERE session_id = ?1"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        Ok(stmt.query_row([session], |row| row.get(0))?)
    }

    pub fn turn(&self, session: &str, ordinal: u32) -> Result<Option<SessionTurn>> {
        if !session_row_exists(&self.conn, session)? {
            return Ok(None);
        }
        let sql = if self.format >= 2 {
            "SELECT t.role, t.ts, t.tool_name, t.text FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 AND k.ordinal = ?2"
        } else {
            "SELECT role, ts, tool_name, text FROM turns WHERE session_id = ?1 AND ordinal = ?2"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let mut rows = stmt.query(params![session, ordinal])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some(SessionTurn {
            session: session.to_owned(),
            ordinal,
            role: row.get(0)?,
            ts: row.get(1)?,
            tool_name: row.get(2)?,
            text: row.get(3)?,
        }))
    }

    pub fn turns(&self, pairs: &[(String, u32)]) -> Result<Vec<SessionTurn>> {
        if self.format >= 2 {
            let mut found = Vec::new();
            for (session, ordinal) in pairs {
                found.extend(self.turn(session, *ordinal)?);
            }
            return Ok(found);
        }
        let mut sessions: Vec<&str> = Vec::new();
        for (session, _) in pairs {
            if !sessions.contains(&session.as_str()) {
                sessions.push(session);
            }
        }
        let wanted: std::collections::HashSet<(&str, u32)> =
            pairs.iter().map(|(s, o)| (s.as_str(), *o)).collect();
        let mut held: HashMap<(String, u32), SessionTurn> = HashMap::new();
        for chunk in sessions.chunks(SCAN_CHUNK) {
            let marks = vec!["?"; chunk.len()].join(", ");
            let mut stmt = self.conn.prepare(&format!(
                "SELECT session_id, ordinal, role, ts, tool_name, text FROM turns WHERE session_id IN ({marks})"
            ))?;
            let mut rows = stmt.query(rusqlite::params_from_iter(chunk.iter()))?;
            while let Some(row) = rows.next()? {
                let turn = SessionTurn {
                    session: row.get(0)?,
                    ordinal: row.get(1)?,
                    role: row.get(2)?,
                    ts: row.get(3)?,
                    tool_name: row.get(4)?,
                    text: row.get(5)?,
                };
                if wanted.contains(&(turn.session.as_str(), turn.ordinal)) {
                    held.insert((turn.session.clone(), turn.ordinal), turn);
                }
            }
        }
        Ok(pairs
            .iter()
            .filter_map(|(session, ordinal)| held.get(&(session.clone(), *ordinal)).cloned())
            .collect())
    }

    pub fn search_top(&self, query: &str, limit: usize) -> Result<Vec<SessionTurn>> {
        let ids: Vec<i64> = {
            let mut stmt = self.conn.prepare_cached(
                "SELECT rowid FROM turns WHERE turns MATCH ?1 ORDER BY bm25(turns) LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![query, limit as i64], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut stmt = self.conn.prepare_cached(
            "SELECT session_id, ordinal, role, ts, tool_name, text FROM turns WHERE rowid = ?1",
        )?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let turn = stmt.query_row([id], |row| {
                Ok(SessionTurn {
                    session: row.get(0)?,
                    ordinal: row.get(1)?,
                    role: row.get(2)?,
                    ts: row.get(3)?,
                    tool_name: row.get(4)?,
                    text: row.get(5)?,
                })
            })?;
            out.push(turn);
        }
        Ok(out)
    }

    pub fn search_turns(
        &self,
        query: &str,
        mut keep: impl FnMut(&SessionTurn) -> bool,
    ) -> Result<Vec<SessionTurn>> {
        let snapshot = self.conn.unchecked_transaction()?;
        let mut ids: Vec<(i64, f64)> = rank_all(&snapshot, query)?;
        let mut start = 0;
        let mut stmt = snapshot.prepare_cached(
            "SELECT session_id, ordinal, role, ts, tool_name, text FROM turns WHERE rowid = ?1",
        )?;
        let mut turns = Vec::new();
        'search: while start < ids.len() {
            let end = settle_group(&snapshot, &mut ids, start)?;
            for &(id, _) in &ids[start..end] {
                let turn = stmt.query_row([id], |row| {
                    Ok(SessionTurn {
                        session: row.get(0)?,
                        ordinal: row.get(1)?,
                        role: row.get(2)?,
                        ts: row.get(3)?,
                        tool_name: row.get(4)?,
                        text: row.get(5)?,
                    })
                })?;
                if !keep(&turn) {
                    break 'search;
                }
                turns.push(turn);
            }
            start = end;
        }
        Ok(turns)
    }
}

fn rank_all(conn: &Connection, query: &str) -> Result<Vec<(i64, f64)>> {
    let mut stmt = conn.prepare_cached(RANK_SQL)?;
    let rows = stmt.query_map([query], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn settle_group(conn: &Connection, ids: &mut [(i64, f64)], start: usize) -> Result<usize> {
    let score = ids[start].1;
    let end = start + ids[start..].iter().take_while(|(_, s)| *s == score).count();
    if end - start > 1 {
        let mut key_of =
            conn.prepare_cached("SELECT ts, session_id, ordinal FROM turns WHERE rowid = ?1")?;
        let mut keyed = Vec::with_capacity(end - start);
        for &(id, s) in &ids[start..end] {
            let (ts, session, ordinal) = key_of.query_row([id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })?;
            keyed.push((ts, session, ordinal, id, s));
        }
        keyed.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        for (slot, (_, _, _, id, s)) in ids[start..end].iter_mut().zip(keyed) {
            *slot = (id, s);
        }
    }
    Ok(end)
}

fn ranked_top(conn: &Connection, query: &str, n: usize) -> Result<Vec<(i64, f64)>> {
    let mut ids = rank_all(conn, query)?;
    let mut start = 0;
    while start < ids.len() && start < n {
        start = settle_group(conn, &mut ids, start)?;
    }
    ids.truncate(n);
    Ok(ids)
}

fn tune_for_writing(conn: &Connection) -> Result<()> {
    match conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0)) {
        Ok(mode) if mode.eq_ignore_ascii_case("wal") => {}
        Ok(mode) => tracing::warn!("the index stays in journal mode {mode}, not wal"),
        Err(err) => tracing::warn!("the index could not enter WAL mode: {err}"),
    }
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

fn ensure_redactions(conn: &Connection, new: bool) -> Result<()> {
    conn.execute_batch(REDACTIONS_DDL)?;
    let since = if new {
        "full".to_owned()
    } else {
        OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default()
    };
    conn.execute(
        "INSERT OR IGNORE INTO index_meta(key, value) VALUES ('redactions_since', ?1)",
        [since],
    )?;
    Ok(())
}

fn has_redactions(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'redactions')",
        [],
        |row| row.get(0),
    )?)
}

fn has_session_scopes(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'session_scopes')",
        [],
        |row| row.get(0),
    )?)
}

fn delete_scope(conn: &Connection, session: &str) -> Result<()> {
    if has_session_scopes(conn)? {
        conn.execute(
            "DELETE FROM session_scopes WHERE session_id = ?1",
            [session],
        )?;
    }
    Ok(())
}

fn delete_turns(conn: &Connection, session: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM turns WHERE rowid IN (SELECT turn FROM turn_keys WHERE session_id = ?1)",
        [session],
    )?;
    conn.execute("DELETE FROM turn_keys WHERE session_id = ?1", [session])?;
    if has_redactions(conn)? {
        conn.execute("DELETE FROM redactions WHERE session_id = ?1", [session])?;
    }
    Ok(())
}

fn session_row_exists(conn: &Connection, id: &str) -> Result<bool> {
    let mut stmt = conn.prepare_cached("SELECT EXISTS(SELECT 1 FROM sessions WHERE id = ?1)")?;
    Ok(stmt.query_row([id], |row| row.get(0))?)
}

fn quote_phrase(query: &str) -> String {
    format!("\"{}\"", query.replace('"', "\"\""))
}

pub(crate) fn format_ts(ts: OffsetDateTime) -> Result<String> {
    ts.checked_to_offset(UtcOffset::UTC)
        .ok_or_else(|| format!("{ts:?} is out of range in UTC"))
        .and_then(|utc| utc.format(FIXED_TS).map_err(|e| e.to_string()))
        .map_err(|message| {
            Error::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("timestamp cannot be indexed: {message}"),
            ))
        })
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn remove_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::io_at(path, e)),
    }
}

fn remove_with_sidecars(path: &Path) -> Result<()> {
    remove_if_exists(path)?;
    remove_if_exists(&with_suffix(path, "-wal"))?;
    remove_if_exists(&with_suffix(path, "-shm"))
}

fn session_turn_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionTurn> {
    Ok(SessionTurn {
        session: row.get(0)?,
        ordinal: row.get(1)?,
        role: row.get(2)?,
        ts: row.get(3)?,
        tool_name: row.get(4)?,
        text: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::format_description::well_known::Rfc3339;

    fn at(ts: &str) -> OffsetDateTime {
        OffsetDateTime::parse(ts, &Rfc3339).unwrap()
    }

    fn files(dir: &Path) -> Vec<(String, u64, std::time::SystemTime)> {
        let mut out: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                !name.ends_with("-wal") && !name.ends_with("-shm")
            })
            .map(|e| {
                let meta = e.metadata().unwrap();
                (
                    e.file_name().to_string_lossy().into_owned(),
                    meta.len(),
                    meta.modified().unwrap(),
                )
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_read_only_open_reads_and_writes_nothing() {
        let home = tempfile::tempdir().unwrap();
        {
            let mut index = Index::open(home.path(), true).unwrap();
            let turns = [turn(0, Role::User, "2026-11-08T03:00:00Z", None, "one")];
            index
                .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
                .unwrap();
        }
        let before = files(home.path());
        {
            let mut index = Index::open_read_only(home.path()).unwrap();
            assert_eq!(index.turn_counts().unwrap()["s1"], 1);
            let turns = [turn(0, Role::User, "2026-11-08T03:00:00Z", None, "two")];
            assert!(
                index
                    .replace_session(&source("s2", Tool::Codex, "/t/s2.jsonl", "h2"), &turns)
                    .is_err(),
                "a read-only index cannot be written"
            );
        }
        assert_eq!(
            files(home.path()),
            before,
            "no file was created, changed or removed"
        );
    }

    #[test]
    fn a_read_only_open_of_no_index_is_missing_and_creates_nothing() {
        let home = tempfile::tempdir().unwrap();
        assert!(matches!(
            Index::open_read_only(home.path()),
            Err(Error::MissingIndex)
        ));
        assert!(files(home.path()).is_empty());
    }

    #[test]
    fn turn_counts_cover_every_indexed_session() {
        let home = tempfile::tempdir().unwrap();
        let mut index = Index::open(home.path(), true).unwrap();
        assert!(index.turn_counts().unwrap().is_empty());
        let turns = [
            turn(0, Role::User, "2026-11-08T03:00:00Z", None, "one"),
            turn(1, Role::Assistant, "2026-11-08T03:00:01Z", None, "two"),
        ];
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();
        index
            .replace_session(&source("s2", Tool::Codex, "/t/s2.jsonl", "h2"), &turns[..1])
            .unwrap();
        let counts = index.turn_counts().unwrap();
        assert_eq!(counts.len(), 2);
        assert_eq!((counts["s1"], counts["s2"]), (2, 1));
    }

    fn failed_result_fixture(index: &mut Index) {
        let texts: [(Role, &str, &str); 24] = [
            (Role::Tool, "2026-11-08T03:00:00Z", "Exit code 1\nboom"),
            (Role::Tool, "2026-11-08T03:00:01Z", "Exit code 0\nfine"),
            (
                Role::Tool,
                "2026-11-08T03:00:02Z",
                "Exit code: 2\nCodex style",
            ),
            (
                Role::Tool,
                "2026-11-08T03:00:03Z",
                "<tool_use_error>File not found</tool_use_error>",
            ),
            (Role::Tool, "2026-11-08T03:00:04Z", "<tool_use_error>"),
            (Role::Tool, "2026-11-08T03:00:05Z", "exit code 1 lower case"),
            (Role::Tool, "2026-11-08T03:00:06Z", "EXIT CODE 1 upper case"),
            (Role::Tool, "2026-11-08T03:00:07Z", "Exit Code 1 title case"),
            (Role::Tool, "2026-11-08T03:00:08Z", "<TOOL_USE_ERROR>upper"),
            (Role::Tool, "2026-11-08T03:00:09Z", "Exit code"),
            (Role::Tool, "2026-11-08T03:00:10Z", "Exit code\n1"),
            (Role::Tool, "2026-11-08T03:00:11Z", "Exit codes: 3"),
            (Role::Tool, "2026-11-08T03:00:12Z", "Exit code:2 no space"),
            (
                Role::Tool,
                "2026-11-08T03:00:13Z",
                " Exit code 1 leading space",
            ),
            (
                Role::Tool,
                "2026-11-08T03:00:14Z",
                "\nExit code 1 leading newline",
            ),
            (
                Role::Tool,
                "2026-11-08T03:00:15Z",
                "```\nExit code 1 in a fence",
            ),
            (Role::Tool, "2026-11-08T03:00:16Z", "> Exit code 1 quoted"),
            (
                Role::Tool,
                "2026-11-08T03:00:17Z",
                "The run said Exit code 1 and <tool_use_error> later",
            ),
            (
                Role::Tool,
                "2026-11-08T03:00:18Z",
                "<tool_use_errors>plural",
            ),
            (
                Role::Tool,
                "2026-11-08T03:00:19Z",
                "<tool use error> spaces",
            ),
            (
                Role::User,
                "2026-11-08T03:00:20Z",
                "Exit code 1 typed by a person",
            ),
            (
                Role::Assistant,
                "2026-11-08T03:00:21Z",
                "<tool_use_error>quoted",
            ),
            (Role::Tool, "2026-10-01T00:00:00Z", "Exit code 1 long ago"),
            (Role::Tool, "2026-11-20T00:00:00Z", "Exit code: 9 later"),
        ];
        let turns: Vec<Turn> = texts
            .iter()
            .enumerate()
            .map(|(i, (role, ts, text))| turn(i as u32, *role, ts, Some("Bash"), text))
            .collect();
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();
        index
            .replace_session(&source("s0", Tool::Codex, "/t/s0.jsonl", "h0"), &turns[..4])
            .unwrap();
    }

    #[test]
    fn the_prefilter_returns_what_the_scan_returns_for_failed_results() {
        let (_home, mut index) = open_new();
        failed_result_fixture(&mut index);
        assert!(index.turns_tokenizer_is_ours().unwrap());
        let since = at("2026-11-01T00:00:00Z");
        let scan = index
            .failed_results_with(FAILED_RESULTS_SCAN_SQL, since, 4000)
            .unwrap();
        let fast = index.failed_results_since(since, 4000).unwrap();
        assert_eq!(fast, scan);
        let got: Vec<(&str, u32)> = fast
            .iter()
            .map(|t| (t.session.as_str(), t.ordinal))
            .collect();
        assert_eq!(
            got,
            vec![
                ("s0", 0),
                ("s0", 1),
                ("s0", 2),
                ("s0", 3),
                ("s1", 0),
                ("s1", 1),
                ("s1", 2),
                ("s1", 3),
                ("s1", 4),
                ("s1", 23),
            ]
        );
        assert_eq!(
            index.failed_results_since(since, 6).unwrap()[0].text,
            "Exit c"
        );
        let all = index
            .failed_results_since(at("2026-01-01T00:00:00Z"), 4000)
            .unwrap();
        assert_eq!(all.len(), 11);
        assert!(all.iter().any(|t| t.text == "Exit code 1 long ago"));
    }

    #[test]
    fn another_tokenizer_gets_the_scan_for_failed_results() {
        let (_home, mut index) = open_new();
        failed_result_fixture(&mut index);
        let since = at("2026-11-01T00:00:00Z");
        let expected = index.failed_results_since(since, 4000).unwrap();
        index
            .conn
            .execute_batch(
                "ALTER TABLE turns RENAME TO turns_old;
                 CREATE VIRTUAL TABLE turns USING fts5(session_id UNINDEXED, ordinal UNINDEXED, role UNINDEXED, ts UNINDEXED, tool_name UNINDEXED, text, tokenize='ascii');
                 INSERT INTO turns(rowid, session_id, ordinal, role, ts, tool_name, text) SELECT rowid, session_id, ordinal, role, ts, tool_name, text FROM turns_old;
                 DROP TABLE turns_old;",
            )
            .unwrap();
        assert!(!index.turns_tokenizer_is_ours().unwrap());
        assert_eq!(index.failed_results_since(since, 4000).unwrap(), expected);
    }

    #[test]
    fn openings_are_the_first_user_turns_cut_short_and_sources_name_transcripts() {
        let home = tempfile::tempdir().unwrap();
        let mut index = Index::open(home.path(), true).unwrap();
        let mut turns = vec![
            turn(0, Role::User, "2026-11-08T03:00:00Z", None, "first ask"),
            turn(1, Role::Assistant, "2026-11-08T03:00:01Z", None, "reply"),
            turn(
                2,
                Role::Tool,
                "2026-11-08T03:00:02Z",
                Some("Bash"),
                "Bash {}",
            ),
            turn(
                3,
                Role::User,
                "2026-11-08T03:00:03Z",
                None,
                "second ask, longer",
            ),
            turn(4, Role::User, "2026-11-08T03:00:04Z", None, "third"),
        ];
        turns.push(turn(12, Role::User, "2026-11-08T03:00:12Z", None, "late"));
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();
        index
            .replace_session(
                &source("s2", Tool::Codex, "/t/s2.jsonl", "h2"),
                &turns[1..3],
            )
            .unwrap();
        let openings = index.openings(2, 10).unwrap();
        assert_eq!(openings.len(), 1, "s2 has no user turn");
        assert_eq!(openings["s1"], vec!["first ask", "second ask"]);
        assert_eq!(index.openings(9, 100).unwrap()["s1"].len(), 3);
        let sources = index.sources().unwrap();
        assert_eq!(
            sources["s2"],
            ("codex".to_string(), PathBuf::from("/t/s2.jsonl"))
        );
        assert_eq!(sources.len(), 2);
    }

    #[test]
    fn a_new_index_looks_sessions_up_by_transcript_path() {
        let home = tempfile::tempdir().unwrap();
        let index = Index::open(home.path(), true).unwrap();
        let sql: String = index
            .conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'index' AND name = 'sessions_path'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            sql,
            "CREATE INDEX sessions_path ON sessions(transcript_path)"
        );
    }

    #[test]
    fn the_lazy_and_bounded_reads_agree_with_the_whole_ones() {
        let (_home, mut index) = open_new();
        let mut turns = vec![turn(
            0,
            Role::User,
            "2026-11-10T09:00:00Z",
            None,
            "crop the covers",
        )];
        for i in 1..=6u32 {
            let (role, tool, text) = if i % 2 == 0 {
                (Role::Assistant, None, "ok".to_owned())
            } else {
                (
                    Role::Tool,
                    Some("Bash"),
                    format!(r#"Bash {{"command":"run {i}"}}"#),
                )
            };
            turns.push(turn(
                i,
                role,
                &format!("2026-11-10T09:0{i}:00Z"),
                tool,
                &text,
            ));
        }
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();
        let got = index
            .newest_turn_before("s1", 6, 0, 4000, |t| t.role == "tool")
            .unwrap()
            .unwrap();
        let all = index.turns_before("s1", 6, 400, 4000).unwrap();
        assert_eq!(got, *all.iter().find(|t| t.role == "tool").unwrap());
        assert_eq!(got.ordinal, 5);
        index
            .replace_session(
                &source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h2"),
                &turns[..4],
            )
            .unwrap();
        let keys: i64 = index
            .conn
            .query_row("SELECT count(*) FROM turn_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(index.turn_total().unwrap(), keys as u64);
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h3"), &turns)
            .unwrap();
        assert!(index
            .newest_turn_before("s1", 6, 5, 4000, |t| t.role == "user")
            .unwrap()
            .is_none());
        let (start, end) = (at("2026-11-10T09:00:00Z"), at("2026-11-10T10:00:00Z"));
        let whole = index.turn_marks("s1", start, end).unwrap();
        let part = index.turn_marks_between("s1", 2, 5, start, end).unwrap();
        let cut: Vec<_> = whole
            .into_iter()
            .filter(|m| (2..5).contains(&m.ordinal))
            .collect();
        assert_eq!(part, cut);
        let calls = index.calls("s1").unwrap();
        assert_eq!(calls, index.calls_holding("s1", "Bash").unwrap());
        assert_eq!(calls.len(), 3);
        assert_eq!(index.calls_holding("s1", "run 3").unwrap().len(), 1);
    }

    #[test]
    fn turn_marks_read_a_time_span_and_a_call_s_file_description_and_command() {
        let (_home, mut index) = open_new();
        let turns = vec![
            turn(
                0,
                Role::User,
                "2026-11-10T09:00:00Z",
                None,
                "crop the covers",
            ),
            turn(
                1,
                Role::Tool,
                "2026-11-10T09:01:00Z",
                Some("Edit"),
                r#"Edit {"file_path":"/w/src/covers.rs","old_string":"a","new_string":"b"}"#,
            ),
            turn(
                2,
                Role::Tool,
                "2026-11-10T09:02:00Z",
                Some("Bash"),
                r#"Bash {"command":"cargo test covers","description":"Run the cover tests"}"#,
            ),
            turn(
                3,
                Role::Tool,
                "2026-11-10T09:03:00Z",
                Some("Bash"),
                "test result: ok",
            ),
            turn(4, Role::Assistant, "2026-11-10T10:00:00Z", None, "Done."),
        ];
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();
        let marks = index
            .turn_marks("s1", at("2026-11-10T09:01:00Z"), at("2026-11-10T10:00:00Z"))
            .unwrap();
        assert_eq!(
            marks.iter().map(|m| m.ordinal).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert!(marks[0].call);
        assert_eq!(marks[0].file.as_deref(), Some("/w/src/covers.rs"));
        assert_eq!(marks[1].about.as_deref(), Some("Run the cover tests"));
        assert_eq!(marks[1].command.as_deref(), Some("cargo test covers"));
        assert!(!marks[2].call);
        assert_eq!(marks[2].file, None);
        assert_eq!(index.turn_total().unwrap(), 5);
        assert_eq!(index.turns_holding("cover", 100).unwrap(), 3);
        assert_eq!(index.turns_holding("cover", 2).unwrap(), 2);
        assert_eq!(index.turns_holding("co\"ver", 100).unwrap(), 0);
    }

    #[test]
    fn timestamps_are_stored_fixed_width_in_utc_so_text_order_is_time_order() {
        assert_eq!(
            format_ts(at("2026-11-08T03:00:00Z")).unwrap(),
            "2026-11-08T03:00:00.000000Z"
        );
        assert_eq!(
            format_ts(at("2026-11-08T04:00:00.5+01:00")).unwrap(),
            "2026-11-08T03:00:00.500000Z"
        );
        let whole = format_ts(at("2026-11-08T03:00:00Z")).unwrap();
        let later = format_ts(at("2026-11-08T03:00:00.25Z")).unwrap();
        let next = format_ts(at("2026-11-08T03:00:01Z")).unwrap();
        assert!(whole < later && later < next);
    }

    fn turn(ordinal: u32, role: Role, ts: &str, tool_name: Option<&str>, text: &str) -> Turn {
        Turn {
            ordinal,
            role,
            ts: at(ts),
            tool_name: tool_name.map(str::to_owned),
            text: redact(text),
        }
    }

    fn source<'a>(id: &'a str, tool: Tool, path: &'a str, hash: &'a str) -> SessionSource<'a> {
        SessionSource {
            id,
            tool,
            transcript_path: Path::new(path),
            file_hash: hash,
        }
    }

    fn ids_of(hits: &[Hit]) -> Vec<(&str, u32)> {
        hits.iter()
            .map(|h| (h.session.as_str(), h.ordinal))
            .collect()
    }

    fn open_new() -> (tempfile::TempDir, Index) {
        let home = tempfile::tempdir().unwrap();
        let index = Index::open(home.path(), true).unwrap();
        (home, index)
    }

    fn file_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn journal_mode(index: &Index) -> String {
        index
            .conn
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap()
    }

    fn user_version(index: &Index) -> i64 {
        index
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn recall_ranks_by_bm25_then_newest_and_snippets_the_match() {
        let (_home, mut index) = open_new();
        let filler = "lorem ipsum dolor sit amet ".repeat(8);
        index
            .replace_session(
                &source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"),
                &[
                    turn(
                        0,
                        Role::User,
                        "2026-11-08T03:00:00Z",
                        None,
                        "invoice webhook retry",
                    ),
                    turn(
                        1,
                        Role::Assistant,
                        "2026-11-08T03:00:05Z",
                        None,
                        &format!("{filler}invoice webhook retry {filler}"),
                    ),
                ],
            )
            .unwrap();
        index
            .replace_session(
                &source("s2", Tool::Codex, "/t/s2.jsonl", "h2"),
                &[
                    turn(
                        0,
                        Role::User,
                        "2026-11-08T04:00:00Z",
                        None,
                        "invoice webhook retry",
                    ),
                    turn(
                        1,
                        Role::Tool,
                        "2026-11-08T04:00:01Z",
                        Some("Bash"),
                        "unrelated output about kubernetes",
                    ),
                    turn(
                        2,
                        Role::Assistant,
                        "2026-11-08T04:00:09Z",
                        None,
                        "the invoice webhook retry backs off for thirty seconds",
                    ),
                ],
            )
            .unwrap();

        let hits = index.recall("invoice webhook retry", 20, false).unwrap();
        assert_eq!(ids_of(&hits), [("s2", 0), ("s1", 0), ("s2", 2), ("s1", 1)]);
        assert!(hits.windows(2).all(|pair| pair[0].score <= pair[1].score));
        assert!(hits[0].score < 0.0);
        assert_eq!(hits[0].score, hits[1].score);
        assert!(hits[1].score < hits[2].score && hits[2].score < hits[3].score);
        assert_eq!(hits[0].tool, "codex");
        assert_eq!(hits[1].tool, "claude-code");
        assert_eq!(hits[0].role, "user");
        assert_eq!(hits[0].ts, "2026-11-08T04:00:00.000000Z");
        assert_eq!(hits[0].tool_name, None);
        assert_eq!(hits[0].snippet, "invoice webhook retry");
        let long = &hits[3].snippet;
        assert!(long.contains("invoice webhook retry"), "{long}");
        assert!(long.starts_with('…') && long.ends_with('…'), "{long}");
        assert!(long.split_whitespace().count() <= 24 + 2, "{long}");

        let hits = index.recall("kubernetes", 20, false).unwrap();
        assert_eq!(ids_of(&hits), [("s2", 1)]);
        assert_eq!(hits[0].role, "tool");
        assert_eq!(hits[0].tool_name.as_deref(), Some("Bash"));
        assert_eq!(hits[0].tool, "codex");
        assert!(index.recall("terraform", 20, false).unwrap().is_empty());
    }

    const OLD_RECALL_SQL: &str = "SELECT session_id, ordinal, role, ts, tool_name, snippet(turns, 5, '', '', '…', 24), bm25(turns) FROM turns WHERE turns MATCH ?1 ORDER BY bm25(turns), ts DESC LIMIT ?2";

    type Row = (String, u32, String, String, Option<String>, String, f64);

    #[test]
    fn two_step_recall_keeps_the_one_step_order_and_snippets() {
        let (_home, mut index) = open_new();
        for n in 0..8u32 {
            let ts = format!("2026-11-0{}T03:00:00Z", 1 + (n * 5) % 8);
            let longer = format!("retry {}", "pad ".repeat(n as usize));
            index
                .replace_session(
                    &source(&format!("s{n}"), Tool::ClaudeCode, "/t/x.jsonl", "h"),
                    &[
                        turn(0, Role::User, &ts, None, "invoice webhook retry"),
                        turn(1, Role::Assistant, &ts, None, &longer),
                        turn(2, Role::Tool, &ts, Some("Bash"), "retry retry retry"),
                    ],
                )
                .unwrap();
        }
        for query in ["\"invoice webhook retry\"", "\"retry\"", "retry OR invoice"] {
            for limit in [1usize, 3, 7, 50] {
                let two = index.recall(query, limit, true).unwrap();
                let mut stmt = index.conn.prepare(OLD_RECALL_SQL).unwrap();
                let one: Vec<Row> = stmt
                    .query_map(params![query, limit as i64], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                        ))
                    })
                    .unwrap()
                    .collect::<rusqlite::Result<_>>()
                    .unwrap();
                let two: Vec<_> = two
                    .into_iter()
                    .map(|h| {
                        (
                            h.session,
                            h.ordinal,
                            h.role,
                            h.ts,
                            h.tool_name,
                            h.snippet,
                            h.score,
                        )
                    })
                    .collect();
                assert_eq!(one, two, "query {query}, limit {limit}");
            }
            let mut stmt = index
                .conn
                .prepare("SELECT session_id, ordinal FROM turns WHERE turns MATCH ?1 ORDER BY bm25(turns), ts DESC")
                .unwrap();
            let old: Vec<(String, u32)> = stmt
                .query_map([query], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            let new: Vec<(String, u32)> = index
                .search_turns(query, |_| true)
                .unwrap()
                .into_iter()
                .map(|t| (t.session, t.ordinal))
                .collect();
            assert_eq!(old, new, "search_turns, query {query}");
        }
    }

    #[test]
    fn recall_folds_case_and_diacritics() {
        let (_home, mut index) = open_new();
        index
            .replace_session(
                &source("s1", Tool::Codex, "/t/s1.jsonl", "h1"),
                &[turn(
                    0,
                    Role::User,
                    "2026-11-08T03:00:00Z",
                    None,
                    "A quiet café",
                )],
            )
            .unwrap();
        for query in ["cafe", "CAFÉ", "Quiet Cafe"] {
            assert_eq!(index.recall(query, 20, false).unwrap().len(), 1, "{query}");
        }
    }

    #[test]
    fn non_raw_queries_are_one_quoted_phrase() {
        assert_eq!(quote_phrase("a b"), "\"a b\"");
        assert_eq!(quote_phrase("say \"hi\""), "\"say \"\"hi\"\"\"");

        let (_home, mut index) = open_new();
        index
            .replace_session(
                &source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"),
                &[
                    turn(
                        0,
                        Role::User,
                        "2026-11-08T03:00:00Z",
                        None,
                        "they say \"hello\" loudly",
                    ),
                    turn(
                        1,
                        Role::User,
                        "2026-11-08T03:00:01Z",
                        None,
                        "run the foo-bar flag",
                    ),
                    turn(
                        2,
                        Role::User,
                        "2026-11-08T03:00:02Z",
                        None,
                        "invoice webhook only",
                    ),
                    turn(
                        3,
                        Role::User,
                        "2026-11-08T03:00:03Z",
                        None,
                        "invoice and webhook",
                    ),
                ],
            )
            .unwrap();
        let hits = index.recall("say \"hello\"", 20, false).unwrap();
        assert_eq!(ids_of(&hits), [("s1", 0)]);
        let hits = index.recall("foo-bar", 20, false).unwrap();
        assert_eq!(ids_of(&hits), [("s1", 1)]);
        let hits = index.recall("invoice AND webhook", 20, false).unwrap();
        assert_eq!(ids_of(&hits), [("s1", 3)]);
        let hits = index.recall("invoice AND webhook", 20, true).unwrap();
        assert_eq!(ids_of(&hits), [("s1", 3), ("s1", 2)]);
        for query in [
            "", "\"", "\"\"", "AND", "(", "NEAR(", "*", "???", "a:b", "x -y",
        ] {
            index
                .recall(query, 20, false)
                .unwrap_or_else(|e| panic!("{query:?}: {e}"));
        }
    }

    #[test]
    fn raw_queries_with_invalid_syntax_fail_with_the_index_error() {
        let (_home, index) = open_new();
        for (query, message) in [
            ("AND", "fts5: syntax error near \"AND\""),
            ("a OR", "fts5: syntax error"),
            ("(a", "fts5: syntax error"),
            ("\"unterminated", "unterminated string"),
        ] {
            match index.recall(query, 20, true) {
                Err(Error::Sqlite(err)) => {
                    assert!(err.to_string().contains(message), "{query:?}: {err}");
                }
                other => panic!("{query:?}: expected an index error, got {other:?}"),
            }
        }
    }

    #[test]
    fn recall_limits_to_the_maximum() {
        let (_home, mut index) = open_new();
        let turns: Vec<Turn> = (0..250)
            .map(|n| {
                turn(
                    n,
                    Role::User,
                    "2026-11-08T03:00:00Z",
                    None,
                    "needle in a haystack",
                )
            })
            .collect();
        index
            .replace_session(&source("s1", Tool::Codex, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();
        assert_eq!(index.recall("needle", 5, false).unwrap().len(), 5);
        assert_eq!(index.recall("needle", 0, false).unwrap().len(), 0);
        assert_eq!(index.recall("needle", 200, false).unwrap().len(), 200);
        assert_eq!(
            index.recall("needle", 100_000, false).unwrap().len(),
            MAX_LIMIT
        );
    }

    #[test]
    fn exists_and_turns_for_session_return_what_was_stored() {
        let (_home, mut index) = open_new();
        index
            .replace_session(
                &source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"),
                &[
                    turn(
                        2,
                        Role::Assistant,
                        "2026-11-08T12:30:10+09:30",
                        None,
                        "third",
                    ),
                    turn(0, Role::User, "2026-11-08T03:00:00Z", None, "first"),
                    turn(
                        1,
                        Role::Tool,
                        "2026-11-08T03:00:01.25Z",
                        Some("Bash"),
                        "second",
                    ),
                ],
            )
            .unwrap();
        index
            .replace_session(
                &source("s2", Tool::Codex, "/t/s2.jsonl", "h2"),
                &[turn(0, Role::User, "2026-11-08T04:00:00Z", None, "other")],
            )
            .unwrap();

        for ordinal in 0..3 {
            assert!(index.exists("s1", ordinal).unwrap(), "s1/{ordinal}");
        }
        assert!(!index.exists("s1", 3).unwrap());
        assert!(!index.exists("s2", 1).unwrap());
        assert!(!index.exists("nope", 0).unwrap());

        let stored =
            |ordinal, role: &str, ts: &str, tool_name: Option<&str>, text: &str| StoredTurn {
                ordinal,
                role: role.into(),
                ts: ts.into(),
                tool_name: tool_name.map(str::to_owned),
                text: text.into(),
            };
        assert_eq!(
            index.turns_for_session("s1").unwrap(),
            [
                stored(0, "user", "2026-11-08T03:00:00.000000Z", None, "first"),
                stored(
                    1,
                    "tool",
                    "2026-11-08T03:00:01.250000Z",
                    Some("Bash"),
                    "second"
                ),
                stored(2, "assistant", "2026-11-08T03:00:10.000000Z", None, "third"),
            ]
        );
        assert_eq!(index.turns_for_session("s2").unwrap().len(), 1);
        assert!(index.turns_for_session("nope").unwrap().is_empty());
    }

    #[test]
    fn the_sessions_row_holds_the_tool_path_hash_and_first_and_last_turn_in_utc() {
        let (_home, mut index) = open_new();
        index
            .replace_session(
                &source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"),
                &[
                    turn(0, Role::User, "2026-11-08T12:30:00+09:30", None, "first"),
                    turn(
                        1,
                        Role::Assistant,
                        "2026-11-08T03:00:01.25Z",
                        None,
                        "middle",
                    ),
                    turn(
                        2,
                        Role::Assistant,
                        "2026-11-08T13:00:00+09:30",
                        None,
                        "last",
                    ),
                ],
            )
            .unwrap();
        let row: [String; 5] = index
            .conn
            .query_row(
                "SELECT tool, transcript_path, first_turn, last_turn, file_hash FROM sessions WHERE id = 's1'",
                [],
                |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]),
            )
            .unwrap();
        assert_eq!(
            row,
            [
                "claude-code",
                "/t/s1.jsonl",
                "2026-11-08T03:00:00.000000Z",
                "2026-11-08T03:30:00.000000Z",
                "h1"
            ]
        );
    }

    #[test]
    fn replace_session_replaces_the_turns_and_the_row() {
        let (_home, mut index) = open_new();
        let s1 = source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "old-hash");
        let s2 = source("s2", Tool::Codex, "/t/s2.jsonl", "h2");
        index
            .replace_session(
                &s1,
                &[
                    turn(0, Role::User, "2026-11-08T03:00:00Z", None, "alpha one"),
                    turn(1, Role::User, "2026-11-08T03:00:01Z", None, "alpha two"),
                ],
            )
            .unwrap();
        index
            .replace_session(
                &s2,
                &[turn(
                    0,
                    Role::User,
                    "2026-11-08T03:00:00Z",
                    None,
                    "alpha three",
                )],
            )
            .unwrap();
        assert_eq!(index.recall("alpha", 20, false).unwrap().len(), 3);

        let changed = source("s1", Tool::ClaudeCode, "/t/moved/s1.jsonl", "new-hash");
        index
            .replace_session(
                &changed,
                &[turn(
                    0,
                    Role::User,
                    "2026-11-08T05:00:00Z",
                    None,
                    "beta only",
                )],
            )
            .unwrap();
        assert_eq!(
            ids_of(&index.recall("alpha", 20, false).unwrap()),
            [("s2", 0)]
        );
        assert_eq!(
            ids_of(&index.recall("beta", 20, false).unwrap()),
            [("s1", 0)]
        );
        assert!(!index.exists("s1", 1).unwrap());
        let hashes = index.file_hashes().unwrap();
        assert_eq!(hashes.len(), 2);
        assert_eq!(hashes["/t/moved/s1.jsonl"], "new-hash");
        assert_eq!(hashes["/t/s2.jsonl"], "h2");
        let sessions: i64 = index
            .conn
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sessions, 2);
    }

    #[test]
    fn a_session_without_turns_has_null_first_and_last_turn() {
        let (_home, mut index) = open_new();
        index
            .replace_session(&source("empty", Tool::Codex, "/t/empty.jsonl", "h0"), &[])
            .unwrap();
        let (first, last): (Option<String>, Option<String>) = index
            .conn
            .query_row(
                "SELECT first_turn, last_turn FROM sessions WHERE id = 'empty'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((first, last), (None, None));
        assert!(index.turns_for_session("empty").unwrap().is_empty());
        assert_eq!(index.file_hashes().unwrap()["/t/empty.jsonl"], "h0");
    }

    #[test]
    fn turn_text_is_redacted_before_it_is_indexed() {
        let raw = RawTurn {
            ordinal: 0,
            role: Role::Tool,
            ts: at("2026-11-08T03:00:00Z"),
            tool_name: Some("Bash".into()),
            text: "aws AKIAFAKEFAKEFAKE0000".into(),
        };
        let from_raw = Turn::from_raw(raw);
        assert_eq!(from_raw.text.as_str(), "aws [redacted:aws]");
        assert_eq!(from_raw.tool_name.as_deref(), Some("Bash"));

        let (_home, mut index) = open_new();
        index
            .replace_session(
                &source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"),
                &[from_raw],
            )
            .unwrap();
        assert!(index
            .recall("AKIAFAKEFAKEFAKE0000", 20, false)
            .unwrap()
            .is_empty());
        assert_eq!(index.recall("redacted aws", 20, false).unwrap().len(), 1);
    }

    type SessionRow = (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
    );

    fn session_rows(index: &Index) -> Vec<SessionRow> {
        index
            .conn
            .prepare(
                "SELECT id, tool, transcript_path, first_turn, last_turn, file_hash, error \
                 FROM sessions ORDER BY id",
            )
            .unwrap()
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn row(
        id: &str,
        tool: &str,
        path: &str,
        turns: Option<(&str, &str)>,
        hash: &str,
        error: Option<&str>,
    ) -> SessionRow {
        (
            id.into(),
            tool.into(),
            path.into(),
            turns.map(|(first, _)| first.into()),
            turns.map(|(_, last)| last.into()),
            hash.into(),
            error.map(Into::into),
        )
    }

    #[test]
    fn a_transcript_that_never_parsed_gets_an_error_row_and_a_held_hash() {
        let (_home, mut index) = open_new();
        let error = redact("expected value at line 1 column 1");
        index
            .record_failure(Tool::Codex, Path::new("/t/bad.jsonl"), "h-bad", &error)
            .unwrap();

        assert_eq!(index.file_hashes().unwrap()["/t/bad.jsonl"], "h-bad");
        assert_eq!(
            session_rows(&index),
            [row(
                "error:/t/bad.jsonl",
                "codex",
                "/t/bad.jsonl",
                None,
                "h-bad",
                Some("expected value at line 1 column 1")
            )]
        );
        assert_eq!(
            index.failed_files().unwrap(),
            [FailedFile {
                transcript_path: "/t/bad.jsonl".into(),
                file_hash: "h-bad".into(),
                error: "expected value at line 1 column 1".into(),
            }]
        );
        assert!(!index.exists("error:/t/bad.jsonl", 0).unwrap());
        assert!(index
            .turns_for_session("error:/t/bad.jsonl")
            .unwrap()
            .is_empty());

        index
            .record_failure(
                Tool::Codex,
                Path::new("/t/bad.jsonl"),
                "h-bad-2",
                &redact("still bad"),
            )
            .unwrap();
        assert_eq!(index.file_hashes().unwrap()["/t/bad.jsonl"], "h-bad-2");
        assert_eq!(
            session_rows(&index),
            [row(
                "error:/t/bad.jsonl",
                "codex",
                "/t/bad.jsonl",
                None,
                "h-bad-2",
                Some("still bad")
            )]
        );
    }

    #[test]
    fn a_failure_is_stored_redacted() {
        let (_home, mut index) = open_new();
        let message = "invalid type: string \"aws AKIAFAKEFAKEFAKE0000\", expected a map";
        index
            .record_failure(
                Tool::ClaudeCode,
                Path::new("/t/leaky.jsonl"),
                "h1",
                &redact(message),
            )
            .unwrap();
        let failed = index.failed_files().unwrap();
        assert_eq!(
            failed[0].error,
            "invalid type: string \"aws [redacted:aws]\", expected a map"
        );
    }

    #[test]
    fn a_failure_keeps_the_rows_of_the_last_good_parse() {
        let (_home, mut index) = open_new();
        let turns = [turn(
            0,
            Role::User,
            "2026-11-08T03:00:00Z",
            None,
            "alpha words",
        )];
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();

        index
            .record_failure(
                Tool::ClaudeCode,
                Path::new("/t/s1.jsonl"),
                "h2",
                &redact("truncated"),
            )
            .unwrap();
        assert_eq!(
            session_rows(&index),
            [row(
                "s1",
                "claude-code",
                "/t/s1.jsonl",
                Some(("2026-11-08T03:00:00.000000Z", "2026-11-08T03:00:00.000000Z")),
                "h2",
                Some("truncated")
            )]
        );
        assert_eq!(index.file_hashes().unwrap()["/t/s1.jsonl"], "h2");
        assert_eq!(index.recall("alpha", 20, false).unwrap().len(), 1);
        assert_eq!(index.failed_files().unwrap().len(), 1);

        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h3"), &turns)
            .unwrap();
        assert!(index.failed_files().unwrap().is_empty());
        assert_eq!(session_rows(&index).len(), 1);
        assert_eq!(session_rows(&index)[0].6, None);
        assert_eq!(index.file_hashes().unwrap()["/t/s1.jsonl"], "h3");
    }

    #[test]
    fn a_good_parse_removes_the_other_rows_of_the_transcript() {
        let (_home, mut index) = open_new();
        index
            .record_failure(
                Tool::Codex,
                Path::new("/t/fixed.jsonl"),
                "h-bad",
                &redact("bad"),
            )
            .unwrap();
        index
            .replace_session(
                &source("fixed", Tool::Codex, "/t/fixed.jsonl", "h-good"),
                &[turn(
                    0,
                    Role::User,
                    "2026-11-08T03:00:00Z",
                    None,
                    "fixed words",
                )],
            )
            .unwrap();
        assert!(index.failed_files().unwrap().is_empty());
        let ids: Vec<String> = session_rows(&index).into_iter().map(|r| r.0).collect();
        assert_eq!(ids, ["fixed"]);
        assert_eq!(index.file_hashes().unwrap().len(), 1);

        index
            .replace_session(
                &source("other", Tool::Codex, "/t/other.jsonl", "h-other"),
                &[turn(
                    0,
                    Role::User,
                    "2026-11-08T03:00:00Z",
                    None,
                    "other words",
                )],
            )
            .unwrap();
        index
            .replace_session(
                &source("renamed", Tool::Codex, "/t/fixed.jsonl", "h-new"),
                &[turn(
                    0,
                    Role::User,
                    "2026-11-08T04:00:00Z",
                    None,
                    "renamed words",
                )],
            )
            .unwrap();
        let ids: Vec<String> = session_rows(&index).into_iter().map(|r| r.0).collect();
        assert_eq!(ids, ["other", "renamed"]);
        assert!(index.recall("fixed", 20, false).unwrap().is_empty());
        assert!(!index.exists("fixed", 0).unwrap());
        assert_eq!(
            ids_of(&index.recall("renamed", 20, false).unwrap()),
            [("renamed", 0)]
        );
        assert_eq!(
            ids_of(&index.recall("other", 20, false).unwrap()),
            [("other", 0)]
        );
        let hashes = index.file_hashes().unwrap();
        assert_eq!(hashes.len(), 2);
        assert_eq!(hashes["/t/fixed.jsonl"], "h-new");

        index
            .record_failure(
                Tool::Codex,
                Path::new("/t/fixed.jsonl"),
                "h-bad-again",
                &redact("bad"),
            )
            .unwrap();
        index
            .replace_session(
                &source("third", Tool::Codex, "/t/fixed.jsonl", "h-third"),
                &[],
            )
            .unwrap();
        let ids: Vec<String> = session_rows(&index).into_iter().map(|r| r.0).collect();
        assert_eq!(ids, ["other", "third"]);
        assert!(index.recall("renamed", 20, false).unwrap().is_empty());
        assert!(index.failed_files().unwrap().is_empty());
    }

    #[test]
    fn open_without_an_index_is_missing_unless_asked_to_create() {
        let home = tempfile::tempdir().unwrap();
        let result = Index::open(home.path(), false);
        assert!(matches!(result, Err(Error::MissingIndex)), "{result:?}");
        assert!(
            file_names(home.path()).is_empty(),
            "open(false) must not create anything"
        );
        let missing_home = home.path().join("not").join("there");
        let result = Index::open(&missing_home, false);
        assert!(matches!(result, Err(Error::MissingIndex)), "{result:?}");
        assert!(!missing_home.exists());

        fs::write(home.path().join(FILE_NAME), b"").unwrap();
        let result = Index::open(home.path(), false);
        assert!(matches!(result, Err(Error::MissingIndex)), "{result:?}");
        Index::open(home.path(), true).unwrap();
        Index::open(home.path(), false).unwrap();

        Index::open(&missing_home, true).unwrap();
        assert!(missing_home.join(FILE_NAME).is_file());
    }

    #[test]
    fn creating_writes_the_ddl_in_wal_mode_and_reopening_keeps_the_data() {
        let home = tempfile::tempdir().unwrap();
        {
            let mut index = Index::open(home.path(), true).unwrap();
            assert_eq!(journal_mode(&index), "wal");
            assert_eq!(user_version(&index), 2);
            assert_eq!(index.format(), 2);
            let schema: Vec<String> = index
                .conn
                .prepare("SELECT sql FROM sqlite_master WHERE type = 'table' AND name IN ('sessions', 'turns') ORDER BY name")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            assert_eq!(schema.len(), 2);
            assert_eq!(
                schema[0],
                "CREATE TABLE sessions(id TEXT PRIMARY KEY, tool TEXT NOT NULL, transcript_path TEXT NOT NULL, first_turn TEXT, last_turn TEXT, file_hash TEXT NOT NULL, error TEXT)"
            );
            assert!(schema[1].contains("USING fts5(session_id UNINDEXED, ordinal UNINDEXED, role UNINDEXED, ts UNINDEXED, tool_name UNINDEXED, text, tokenize='unicode61 remove_diacritics 2')"));
            index
                .replace_session(
                    &source("s1", Tool::Codex, "/t/s1.jsonl", "h1"),
                    &[turn(
                        0,
                        Role::User,
                        "2026-11-08T03:00:00Z",
                        None,
                        "persisted words",
                    )],
                )
                .unwrap();
        }
        let index = Index::open(home.path(), false).unwrap();
        assert_eq!(index.recall("persisted words", 20, false).unwrap().len(), 1);
        drop(index);
        assert_eq!(file_names(home.path()), [FILE_NAME]);
    }

    #[test]
    fn another_format_fails_naming_ingest_full() {
        let home = tempfile::tempdir().unwrap();
        drop(Index::open(home.path(), true).unwrap());
        let raw = Connection::open(home.path().join(FILE_NAME)).unwrap();
        raw.pragma_update(None, "user_version", 3).unwrap();
        drop(raw);
        for create in [false, true] {
            match Index::open(home.path(), create) {
                Err(Error::Io(err)) => {
                    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
                    let message = err.to_string();
                    assert!(
                        message
                            .contains("index format 3, expected 1 or 2; it was written by another version of cyber"),
                        "{message}"
                    );
                    assert!(message.contains(FILE_NAME), "{message}");
                }
                other => panic!("create={create}: expected a format error, got {other:?}"),
            }
        }
        let foreign = tempfile::tempdir().unwrap();
        let conn = Connection::open(foreign.path().join(FILE_NAME)).unwrap();
        conn.execute_batch("CREATE TABLE other(x)").unwrap();
        drop(conn);
        let result = Index::open(foreign.path(), true);
        assert!(
            matches!(&result, Err(Error::Io(e)) if e.to_string().contains("index format 0")),
            "{result:?}"
        );
    }

    #[test]
    fn rebuild_swaps_in_a_new_index_and_leaves_no_sidecars() {
        let home = tempfile::tempdir().unwrap();
        {
            let mut old = Index::open(home.path(), true).unwrap();
            old.replace_session(
                &source("old", Tool::Codex, "/t/old.jsonl", "h-old"),
                &[turn(0, Role::User, "2026-11-08T03:00:00Z", None, "alpha")],
            )
            .unwrap();
        }
        for stale in [
            "index.sqlite-wal",
            "index.sqlite-shm",
            "index.sqlite.tmp",
            "index.sqlite.tmp-wal",
        ] {
            fs::write(home.path().join(stale), b"stale bytes").unwrap();
        }

        let written = Index::rebuild(home.path(), |index| {
            index.replace_session(
                &source("new", Tool::ClaudeCode, "/t/new.jsonl", "h-new"),
                &[turn(0, Role::User, "2026-11-08T03:00:00Z", None, "beta")],
            )?;
            Ok(7)
        })
        .unwrap();
        assert_eq!(written, 7);
        assert_eq!(file_names(home.path()), [FILE_NAME]);

        let index = Index::open(home.path(), false).unwrap();
        assert_eq!(journal_mode(&index), "delete");
        assert_eq!(
            ids_of(&index.recall("beta", 20, false).unwrap()),
            [("new", 0)]
        );
        assert!(index.recall("alpha", 20, false).unwrap().is_empty());
        assert_eq!(index.file_hashes().unwrap().len(), 1);
        drop(index);
        assert_eq!(file_names(home.path()), [FILE_NAME]);

        let index = Index::open(home.path(), true).unwrap();
        assert_eq!(journal_mode(&index), "wal");
        assert_eq!(index.recall("beta", 20, false).unwrap().len(), 1);
    }

    #[test]
    fn rebuild_without_an_old_index_creates_one() {
        let home = tempfile::tempdir().unwrap();
        let nested = home.path().join("fresh").join("home");
        Index::rebuild(&nested, |_| Ok(())).unwrap();
        assert_eq!(file_names(&nested), [FILE_NAME]);
        let index = Index::open(&nested, false).unwrap();
        assert!(index.recall("anything", 20, false).unwrap().is_empty());
    }

    #[test]
    fn a_failed_rebuild_keeps_the_old_index_and_cleans_up() {
        let home = tempfile::tempdir().unwrap();
        {
            let mut old = Index::open(home.path(), true).unwrap();
            old.replace_session(
                &source("old", Tool::Codex, "/t/old.jsonl", "h-old"),
                &[turn(0, Role::User, "2026-11-08T03:00:00Z", None, "alpha")],
            )
            .unwrap();
        }
        let result: Result<()> = Index::rebuild(home.path(), |index| {
            index.replace_session(
                &source("new", Tool::Codex, "/t/new.jsonl", "h-new"),
                &[turn(0, Role::User, "2026-11-08T03:00:00Z", None, "beta")],
            )?;
            Err(Error::MissingIndex)
        });
        assert!(matches!(result, Err(Error::MissingIndex)), "{result:?}");
        assert_eq!(file_names(home.path()), [FILE_NAME]);
        let index = Index::open(home.path(), false).unwrap();
        assert_eq!(
            ids_of(&index.recall("alpha", 20, false).unwrap()),
            [("old", 0)]
        );
        assert!(index.recall("beta", 20, false).unwrap().is_empty());
    }

    fn three_days() -> (tempfile::TempDir, Index) {
        let (home, mut index) = open_new();
        let a = [
            turn(
                0,
                Role::User,
                "2026-11-07T10:00:00Z",
                None,
                "webhook retry plan",
            ),
            turn(
                1,
                Role::Assistant,
                "2026-11-08T09:00:00Z",
                None,
                "the retry backs off",
            ),
        ];
        index
            .replace_session(&source("a", Tool::ClaudeCode, "/t/a.jsonl", "h1"), &a)
            .unwrap();
        let b = [
            turn(0, Role::User, "2026-11-09T00:00:00Z", None, "unrelated"),
            turn(
                1,
                Role::Tool,
                "2026-11-09T00:00:01Z",
                Some("Bash"),
                "webhook webhook",
            ),
            turn(2, Role::Assistant, "2026-11-09T00:00:02Z", None, "done"),
        ];
        index
            .replace_session(&source("b", Tool::Codex, "/t/rollout-b.jsonl", "h2"), &b)
            .unwrap();
        (home, index)
    }

    #[test]
    fn sessions_between_takes_turns_from_start_up_to_end() {
        let (_home, index) = three_days();
        let between = |start, end| index.sessions_between(at(start), at(end)).unwrap();
        assert_eq!(
            between("2026-11-08T00:00:00Z", "2026-11-09T00:00:00Z"),
            ["a"]
        );
        assert_eq!(
            between("2026-11-09T00:00:00Z", "2026-11-10T00:00:00Z"),
            ["b"]
        );
        assert_eq!(
            between("2026-11-07T00:00:00Z", "2026-11-10T00:00:00Z"),
            ["a", "b"]
        );
        assert!(between("2026-11-10T00:00:00Z", "2026-11-11T00:00:00Z").is_empty());
    }

    #[test]
    fn last_ordinals_and_single_turns() {
        let (_home, index) = three_days();
        let last = index.last_ordinals().unwrap();
        assert_eq!(last.get("a"), Some(&1));
        assert_eq!(last.get("b"), Some(&2));
        let tool = index.turn("b", 1).unwrap().unwrap();
        assert_eq!(
            (
                tool.session.as_str(),
                tool.role.as_str(),
                tool.tool_name.as_deref()
            ),
            ("b", "tool", Some("Bash"))
        );
        assert_eq!(tool.text, "webhook webhook");
        assert!(index.turn("b", 3).unwrap().is_none());
        assert!(index.turn("missing", 0).unwrap().is_none());
    }

    #[test]
    fn search_turns_ranks_whole_turns_and_stops_where_keep_refuses() {
        let (_home, index) = three_days();
        let all = index.search_turns("\"webhook\"", |_| true).unwrap();
        let ids: Vec<(&str, u32)> = all
            .iter()
            .map(|t| (t.session.as_str(), t.ordinal))
            .collect();
        assert_eq!(ids, [("b", 1), ("a", 0)]);
        assert_eq!(all[1].text, "webhook retry plan");
        let mut seen = 0;
        let first = index
            .search_turns("\"webhook\" OR \"retry\"", |_| {
                seen += 1;
                seen <= 1
            })
            .unwrap();
        assert_eq!(first.len(), 1);
        assert!(index
            .search_turns("\"absent\"", |_| true)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_full_tie_breaks_by_session_id_whatever_the_write_order() {
        let (_home, mut index) = open_new();
        for id in ["second", "first"] {
            index
                .replace_session(
                    &source(id, Tool::ClaudeCode, &format!("/t/{id}.jsonl"), "h"),
                    &[turn(
                        0,
                        Role::User,
                        "2026-11-08T03:00:00Z",
                        None,
                        "tied words",
                    )],
                )
                .unwrap();
        }
        for limit in [1usize, 2] {
            let hits = index.recall("\"tied words\"", limit, true).unwrap();
            assert_eq!(hits.len(), limit);
            assert_eq!(hits[0].session, "first");
        }
        let walked = index.search_turns("\"tied words\"", |_| true).unwrap();
        let ids: Vec<&str> = walked.iter().map(|t| t.session.as_str()).collect();
        assert_eq!(ids, ["first", "second"]);
        let one = index.search_turns("\"tied words\"", |_| false).unwrap();
        assert!(one.is_empty());
    }

    #[test]
    fn search_turns_reads_one_snapshot_while_a_writer_re_ingests() {
        let (home, mut index) = open_new();
        for (n, id) in ["a", "b", "c"].iter().enumerate() {
            index
                .replace_session(
                    &source(id, Tool::ClaudeCode, &format!("/t/{id}.jsonl"), "h"),
                    &[turn(
                        0,
                        Role::User,
                        &format!("2026-11-0{}T03:00:00Z", n + 1),
                        None,
                        &format!("shared words {id}"),
                    )],
                )
                .unwrap();
        }
        let q = "\"shared words\"";
        let quiet: Vec<(String, u32)> = index
            .search_turns(q, |_| true)
            .unwrap()
            .into_iter()
            .map(|t| (t.session, t.ordinal))
            .collect();
        assert_eq!(quiet.len(), 3);
        let mut writer = Index::open(home.path(), true).unwrap();
        let mut first = true;
        let busy: Vec<(String, u32)> = index
            .search_turns(q, |_| {
                if first {
                    first = false;
                    writer
                        .replace_session(
                            &source("c", Tool::ClaudeCode, "/t/c.jsonl", "h2"),
                            &[turn(
                                0,
                                Role::User,
                                "2026-11-09T03:00:00Z",
                                None,
                                "other text",
                            )],
                        )
                        .unwrap();
                }
                true
            })
            .unwrap()
            .into_iter()
            .map(|t| (t.session, t.ordinal))
            .collect();
        assert_eq!(busy, quiet);
    }

    const DDL_1: &str = "\
CREATE TABLE sessions(id TEXT PRIMARY KEY, tool TEXT NOT NULL, transcript_path TEXT NOT NULL, first_turn TEXT, last_turn TEXT, file_hash TEXT NOT NULL, error TEXT);
CREATE INDEX sessions_path ON sessions(transcript_path);
CREATE VIRTUAL TABLE turns USING fts5(session_id UNINDEXED, ordinal UNINDEXED, role UNINDEXED, ts UNINDEXED, tool_name UNINDEXED, text, tokenize='unicode61 remove_diacritics 2');
PRAGMA user_version=1;";

    fn format_1_home() -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        let conn = Connection::open(home.path().join(FILE_NAME)).unwrap();
        conn.execute_batch(DDL_1).unwrap();
        for (id, path, turns) in [("a", "/t/a.jsonl", 2), ("b", "/t/b.jsonl", 3)] {
            conn.execute(
                "INSERT INTO sessions(id, tool, transcript_path, first_turn, last_turn, file_hash) VALUES (?1, 'codex', ?2, '2026-11-08T00:00:00.000000Z', '2026-11-08T00:00:00.000000Z', 'h')",
                params![id, path],
            )
            .unwrap();
            for ordinal in 0..turns {
                conn.execute(
                    "INSERT INTO turns(session_id, ordinal, role, ts, tool_name, text) VALUES (?1, ?2, 'user', '2026-11-08T00:00:00.000000Z', NULL, ?3)",
                    params![id, ordinal, format!("{id} turn {ordinal}")],
                )
                .unwrap();
            }
        }
        home
    }

    fn keys(index: &Index) -> Vec<(String, u32, i64)> {
        index
            .conn
            .prepare("SELECT session_id, ordinal, turn FROM turn_keys ORDER BY session_id, ordinal")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn rowids(index: &Index) -> Vec<(String, u32, i64)> {
        index
            .conn
            .prepare("SELECT session_id, ordinal, rowid FROM turns ORDER BY session_id, ordinal")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn a_reader_opens_format_1_unchanged_and_a_writer_upgrades_it_keeping_every_turn() {
        let home = format_1_home();
        let reader = Index::open(home.path(), false).unwrap();
        assert_eq!(reader.format(), 1);
        assert_eq!(user_version(&reader), 1);
        assert_eq!(reader.turns_for_session("b").unwrap().len(), 3);
        drop(reader);
        let has_keys = |home: &Path| -> bool {
            Connection::open(home.join(FILE_NAME))
                .unwrap()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'turn_keys')",
                    [],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert!(!has_keys(home.path()), "a reader must not upgrade");

        let writer = Index::open(home.path(), true).unwrap();
        assert_eq!(writer.format(), 2);
        assert_eq!(user_version(&writer), 2);
        assert_eq!(keys(&writer), rowids(&writer));
        assert_eq!(keys(&writer).len(), 5);
        assert_eq!(writer.turns_for_session("a").unwrap().len(), 2);
        assert_eq!(writer.turn("b", 2).unwrap().unwrap().text, "b turn 2");
        assert_eq!(writer.recall("turn", 20, false).unwrap().len(), 5);
        drop(writer);
        assert_eq!(Index::open(home.path(), false).unwrap().format(), 2);
    }

    #[test]
    fn replacing_and_moving_a_session_keep_turn_keys_equal_to_the_turns() {
        let (_home, mut index) = open_new();
        let two = [
            turn(0, Role::User, "2026-11-08T03:00:00Z", None, "one"),
            turn(1, Role::User, "2026-11-08T03:00:01Z", None, "two"),
        ];
        index
            .replace_session(&source("s1", Tool::Codex, "/t/x.jsonl", "h1"), &two)
            .unwrap();
        index
            .replace_session(&source("s2", Tool::Codex, "/t/y.jsonl", "h2"), &two)
            .unwrap();
        assert_eq!(keys(&index), rowids(&index));
        assert_eq!(keys(&index).len(), 4);
        index
            .replace_session(&source("s1", Tool::Codex, "/t/x.jsonl", "h3"), &two[..1])
            .unwrap();
        assert_eq!(keys(&index), rowids(&index));
        assert_eq!(keys(&index).len(), 3);
        index
            .replace_session(&source("s3", Tool::Codex, "/t/x.jsonl", "h4"), &two)
            .unwrap();
        assert_eq!(keys(&index), rowids(&index));
        assert_eq!(keys(&index).len(), 4);
        assert!(index.turns_for_session("s1").unwrap().is_empty());
    }

    #[test]
    fn every_read_gives_the_same_rows_on_formats_1_and_2() {
        let old_home = format_1_home();
        let old = Index::open(old_home.path(), false).unwrap();
        let new_home = format_1_home();
        let new = Index::open(new_home.path(), true).unwrap();
        assert_eq!((old.format(), new.format()), (1, 2));
        assert_eq!(
            old.turns_for_session("b").unwrap(),
            new.turns_for_session("b").unwrap()
        );
        assert_eq!(old.turn("a", 1).unwrap(), new.turn("a", 1).unwrap());
        assert_eq!(old.turn("a", 2).unwrap(), new.turn("a", 2).unwrap());
        assert_eq!(old.exists("b", 2).unwrap(), new.exists("b", 2).unwrap());
        assert_eq!(old.exists("b", 3).unwrap(), new.exists("b", 3).unwrap());
        assert_eq!(old.turn_counts().unwrap(), new.turn_counts().unwrap());
        assert_eq!(old.last_ordinals().unwrap(), new.last_ordinals().unwrap());
        let pairs: Vec<(String, u32)> = vec![
            ("b".into(), 2),
            ("a".into(), 0),
            ("a".into(), 9),
            ("zz".into(), 0),
            ("b".into(), 2),
        ];
        assert_eq!(old.turns(&pairs).unwrap(), new.turns(&pairs).unwrap());
    }

    #[test]
    fn turns_keeps_the_pairs_order_and_leaves_out_a_missing_pair() {
        let (_home, index) = three_days();
        let pairs: Vec<(String, u32)> = vec![
            ("b".into(), 2),
            ("a".into(), 0),
            ("nope".into(), 0),
            ("a".into(), 7),
            ("b".into(), 0),
        ];
        let got: Vec<(String, u32)> = index
            .turns(&pairs)
            .unwrap()
            .into_iter()
            .map(|t| (t.session, t.ordinal))
            .collect();
        assert_eq!(
            got,
            [
                ("b".to_string(), 2),
                ("a".to_string(), 0),
                ("b".to_string(), 0)
            ]
        );
        assert!(index.turns(&[]).unwrap().is_empty());
    }

    #[test]
    fn a_format_1_scan_works_across_chunks_of_sessions() {
        let home = tempfile::tempdir().unwrap();
        let conn = Connection::open(home.path().join(FILE_NAME)).unwrap();
        conn.execute_batch(DDL_1).unwrap();
        let count = SCAN_CHUNK * 2 + 7;
        let mut pairs = Vec::new();
        for i in 0..count {
            let id = format!("s{i}");
            conn.execute(
                "INSERT INTO sessions(id, tool, transcript_path, file_hash) VALUES (?1, 'codex', ?2, 'h')",
                params![id, format!("/t/{i}")],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO turns(session_id, ordinal, role, ts, tool_name, text) VALUES (?1, 0, 'user', 't', NULL, 'x')",
                [&id],
            )
            .unwrap();
            pairs.push((id, 0));
        }
        drop(conn);
        pairs.reverse();
        let index = Index::open(home.path(), false).unwrap();
        assert_eq!(index.format(), 1);
        let got = index.turns(&pairs).unwrap();
        assert_eq!(got.len(), count);
        assert_eq!(got[0].session, format!("s{}", count - 1));
        assert_eq!(got[count - 1].session, "s0");
    }

    #[test]
    fn turns_for_session_on_format_2_goes_through_turn_keys() {
        let (_home, index) = three_days();
        let plan: Vec<String> = index
            .conn
            .prepare("EXPLAIN QUERY PLAN SELECT k.ordinal, t.role, t.ts, t.tool_name, t.text FROM turn_keys k JOIN turns t ON t.rowid = k.turn WHERE k.session_id = ?1 ORDER BY k.ordinal")
            .unwrap()
            .query_map(["a"], |r| r.get(3))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let plan = plan.join("\n");
        assert!(
            plan.contains("SEARCH k USING PRIMARY KEY (session_id=?)"),
            "{plan}"
        );
        assert!(!plan.contains("SCAN k"), "{plan}");
    }
    #[test]
    fn sessions_active_since_reads_last_turns() {
        let (_home, mut index) = open_new();
        index
            .replace_session(
                &source("old", Tool::ClaudeCode, "/t/old.jsonl", "h1"),
                &[turn(
                    0,
                    Role::User,
                    "2026-11-01T03:00:00Z",
                    None,
                    "old work",
                )],
            )
            .unwrap();
        index
            .replace_session(
                &source("long", Tool::ClaudeCode, "/t/long.jsonl", "h2"),
                &[
                    turn(0, Role::User, "2026-11-01T03:00:00Z", None, "start"),
                    turn(
                        1,
                        Role::Assistant,
                        "2026-11-08T03:00:00Z",
                        None,
                        "still going",
                    ),
                ],
            )
            .unwrap();
        assert_eq!(
            index
                .sessions_active_since(at("2026-11-07T00:00:00Z"))
                .unwrap(),
            ["long"]
        );
        assert_eq!(
            index
                .sessions_active_since(at("2026-10-01T00:00:00Z"))
                .unwrap(),
            ["long", "old"]
        );
    }

    fn scope_of(kind: &str, folder: &str, at_ts: &str) -> StoredScope {
        StoredScope {
            kind: kind.to_owned(),
            key: Some(format!("key-of-{folder}")),
            folder: Some(PathBuf::from(folder)),
            root: (kind != "folder").then(|| PathBuf::from("/r/main")),
            resolved_at: at(at_ts),
        }
    }

    fn has_table(index: &Index, name: &str) -> bool {
        index
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = ?1)",
                [name],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn a_fresh_index_has_session_scopes_and_stays_format_2() {
        let (_home, index) = open_new();
        assert!(has_table(&index, "session_scopes"));
        let version: i64 = index
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, FORMAT_VERSION);
        assert!(index.scopes().unwrap().is_empty());
        assert!(index.scope_folders().unwrap().is_empty());
    }

    #[test]
    fn an_existing_index_gains_session_scopes_when_a_writer_opens_it() {
        let home = tempfile::tempdir().unwrap();
        let index = Index::open(home.path(), true).unwrap();
        index
            .conn
            .execute_batch("DROP TABLE session_scopes")
            .unwrap();
        drop(index);

        let read = Index::open(home.path(), false).unwrap();
        assert!(!has_table(&read, "session_scopes"));
        assert!(read.scopes().unwrap().is_empty());
        assert!(read.scope_folders().unwrap().is_empty());
        drop(read);

        let index = Index::open(home.path(), true).unwrap();
        assert!(has_table(&index, "session_scopes"));
    }

    #[test]
    fn a_scope_is_stored_once_and_survives_reindexing() {
        let (_home, mut index) = open_new();
        let turns = [turn(0, Role::User, "2026-11-08T03:00:00Z", None, "one")];
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h1"), &turns)
            .unwrap();
        let first = scope_of("repository-remote", "/w/app", "2026-11-08T03:00:00Z");
        index.put_scope("s1", &first).unwrap();
        index
            .put_scope(
                "s1",
                &scope_of("folder", "/w/moved", "2026-11-09T03:00:00Z"),
            )
            .unwrap();
        index
            .replace_session(&source("s1", Tool::ClaudeCode, "/t/s1.jsonl", "h2"), &turns)
            .unwrap();
        let scopes = index.scopes().unwrap();
        assert_eq!(scopes.len(), 1);
        assert_eq!(scopes["s1"], first);

        let unknown = StoredScope {
            kind: "unknown".to_owned(),
            key: None,
            folder: None,
            root: None,
            resolved_at: at("2026-11-08T03:00:00Z"),
        };
        index.put_scope("s2", &unknown).unwrap();
        index
            .put_scope("s3", &scope_of("folder", "/w/app", "2026-11-08T03:00:00Z"))
            .unwrap();
        assert_eq!(index.scopes().unwrap()["s2"], unknown);
        assert_eq!(
            index.scope_folders().unwrap(),
            [PathBuf::from("/w/app")],
            "distinct folders, and none for unknown"
        );
    }

    #[test]
    fn a_session_dropped_from_its_transcript_loses_its_scope() {
        let (_home, mut index) = open_new();
        let turns = [turn(0, Role::User, "2026-11-08T03:00:00Z", None, "one")];
        index
            .replace_session(&source("old", Tool::Codex, "/t/x.jsonl", "h1"), &turns)
            .unwrap();
        index
            .put_scope("old", &scope_of("folder", "/w/a", "2026-11-08T03:00:00Z"))
            .unwrap();
        index
            .replace_session(&source("new", Tool::Codex, "/t/x.jsonl", "h2"), &turns)
            .unwrap();
        assert!(index.scopes().unwrap().is_empty());

        let error = redact("expected value at line 1 column 1");
        index
            .record_failure(Tool::Codex, Path::new("/t/bad.jsonl"), "h-bad", &error)
            .unwrap();
        let id = format!("{ERROR_ID_PREFIX}/t/bad.jsonl");
        index
            .put_scope(&id, &scope_of("folder", "/w/b", "2026-11-08T03:00:00Z"))
            .unwrap();
        assert!(index.forget_failure("/t/bad.jsonl").unwrap());
        assert!(index.scopes().unwrap().is_empty());
    }

    #[test]
    fn keeping_scopes_from_nothing_changes_nothing() {
        let (_home, mut index) = open_new();
        index
            .put_scope("s1", &scope_of("folder", "/w/a", "2026-11-08T03:00:00Z"))
            .unwrap();
        let before = index.scopes().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();

        index
            .keep_scopes_from(&elsewhere.path().join(FILE_NAME))
            .unwrap();
        assert_eq!(index.scopes().unwrap(), before);

        let old = Index::open(elsewhere.path(), true).unwrap();
        old.conn.execute_batch("DROP TABLE session_scopes").unwrap();
        drop(old);
        index
            .keep_scopes_from(&elsewhere.path().join(FILE_NAME))
            .unwrap();
        assert_eq!(index.scopes().unwrap(), before);
    }

    #[test]
    fn keeping_scopes_puts_back_the_old_rows_of_sessions_both_hold() {
        let turns = [turn(0, Role::User, "2026-11-08T03:00:00Z", None, "one")];
        let old_home = tempfile::tempdir().unwrap();
        let mut old = Index::open(old_home.path(), true).unwrap();
        for id in ["kept", "gone"] {
            old.replace_session(
                &source(id, Tool::Codex, &format!("/t/{id}.jsonl"), "h"),
                &turns,
            )
            .unwrap();
        }
        let first = scope_of("repository-remote", "/w/wt", "2026-11-08T03:00:00Z");
        old.put_scope("kept", &first).unwrap();
        old.put_scope("gone", &scope_of("folder", "/w/g", "2026-11-08T03:00:00Z"))
            .unwrap();
        drop(old);

        let (_home, mut index) = open_new();
        for id in ["kept", "fresh"] {
            index
                .replace_session(
                    &source(id, Tool::Codex, &format!("/t/{id}.jsonl"), "h"),
                    &turns,
                )
                .unwrap();
        }
        index
            .put_scope("kept", &scope_of("folder", "/w/wt", "2026-11-09T03:00:00Z"))
            .unwrap();
        let fresh = scope_of("folder", "/w/f", "2026-11-09T03:00:00Z");
        index.put_scope("fresh", &fresh).unwrap();

        index
            .keep_scopes_from(&old_home.path().join(FILE_NAME))
            .unwrap();
        let scopes = index.scopes().unwrap();
        assert_eq!(scopes.len(), 2, "{scopes:?}");
        assert_eq!(scopes["kept"], first);
        assert_eq!(scopes["fresh"], fresh);
        let attached: i64 = index
            .conn
            .query_row("SELECT count(*) FROM pragma_database_list", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(attached, 1);
    }
}
