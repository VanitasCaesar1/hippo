use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::listing::Listing;
use crate::adapters::{self, Adapter};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::index::Index;
use crate::ingest::{self, Found, Sink};
use crate::settings;
use crate::util::{hex, sha256};

const DIR: &str = "onboard-scratch";

pub(crate) fn root(home: &Path) -> PathBuf {
    home.join(DIR)
}

pub(crate) fn part_dir(home: &Path, source: &Path) -> PathBuf {
    let digest = hex(&sha256(source.to_string_lossy().as_bytes()));
    root(home).join(format!("part-{}", &digest[..12]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "result", content = "parts", rename_all = "snake_case")]
pub enum Cleanup {
    Nothing,
    Removed(usize),
    Busy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Committed {
    pub sessions: u64,
    pub parts: usize,
    pub excluded: Vec<PathBuf>,
}

fn parts(home: &Path) -> Result<usize> {
    let dir = root(home);
    match fs::read_dir(&dir) {
        Ok(entries) => Ok(entries.flatten().count()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(Error::io_at(&dir, e)),
    }
}

pub fn abandon(home: &Path) -> Result<usize> {
    let count = parts(home)?;
    let dir = root(home);
    match fs::remove_dir_all(&dir) {
        Ok(()) => Ok(count),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(Error::io_at(&dir, e)),
    }
}

pub fn cleanup(home: &Path) -> Result<Cleanup> {
    if !root(home).exists() {
        return Ok(Cleanup::Nothing);
    }
    let Some(_lock) = crate::ingest::lock(home)? else {
        return Ok(Cleanup::Busy);
    };
    Ok(match abandon(home)? {
        0 => Cleanup::Nothing,
        n => Cleanup::Removed(n),
    })
}

pub(crate) fn discover_dir(
    cfg: &Config,
    adapters: &[Box<dyn Adapter>],
    dir: &Path,
    index: &mut Index,
) -> Result<Vec<Found>> {
    let mut own = cfg.clone();
    own.transcript_roots = vec![glob::Pattern::escape(&dir.to_string_lossy())];
    own.exclude_roots = Vec::new();
    Ok(ingest::discover(&own, adapters, index)?.0)
}

pub fn commit(cfg: &Config, listing: &Listing, included: &[PathBuf]) -> Result<Committed> {
    let Some(_lock) = crate::ingest::lock(&cfg.home)? else {
        return Err(Error::Refused(
            "another read is running; wait for it to finish".to_owned(),
        ));
    };
    let mut index = Index::open(&cfg.home, true)?;
    let mut done = commit_into(cfg, listing, included, &mut index)?;
    let late: Vec<&Path> = listing
        .readable()
        .filter(|f| f.protected && included.contains(&f.path))
        .map(|f| f.path.as_path())
        .collect();
    if !late.is_empty() {
        let adapters = adapters::all();
        let mut found: Vec<Found> = Vec::new();
        for dir in late {
            found.extend(discover_dir(cfg, &adapters, dir, &mut index)?);
        }
        found.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.path.cmp(&b.path))
        });
        let mut sink = Sink::new(&cfg.home, index)?;
        for file in &found {
            if sink.file(adapters[file.adapter].as_ref(), file)?.is_some() {
                done.sessions += 1;
            }
        }
        drop(sink.into_index());
        if !found.is_empty() {
            crate::ingest::mark_rollup_pending(&cfg.home.join(crate::ingest::ROLLUP_PENDING));
        }
    }
    Ok(done)
}

pub(crate) fn commit_into(
    cfg: &Config,
    listing: &Listing,
    included: &[PathBuf],
    index: &mut Index,
) -> Result<Committed> {
    let mut sessions = 0;
    let mut parts = 0;
    let mut excluded = Vec::new();
    for dir in listing.readable() {
        let part = part_dir(&cfg.home, &dir.path);
        if !included.contains(&dir.path) {
            excluded.push(dir.path.clone());
            remove(&part)?;
            continue;
        }
        let file = part.join(crate::index::FILE_NAME);
        if file.exists() {
            sessions += index.absorb(&file)?;
            parts += 1;
        }
        remove(&part)?;
    }
    write_excluded(&cfg.home, &excluded)?;
    if sessions > 0 {
        crate::ingest::mark_rollup_pending(&cfg.home.join(crate::ingest::ROLLUP_PENDING));
    }
    let _ = fs::remove_dir(root(&cfg.home));
    Ok(Committed {
        sessions,
        parts,
        excluded,
    })
}

fn remove(dir: &Path) -> Result<()> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::io_at(dir, e)),
    }
}

fn write_excluded(home: &Path, excluded: &[PathBuf]) -> Result<()> {
    let ops: Vec<settings::Op> = excluded
        .iter()
        .map(|dir| settings::Op::Add(dir.to_string_lossy().into_owned()))
        .collect();
    edit_config(home, "exclude_roots", &ops)
}

pub(crate) fn edit_config(home: &Path, key: &str, ops: &[settings::Op]) -> Result<()> {
    if ops.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(home).map_err(|e| Error::io_at(home, e))?;
    let path = home.join("config.toml");
    let read = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(Error::io_at(&path, e)),
    };
    let mut text = read.clone();
    let mut last = None;
    for op in ops {
        let plan = settings::plan_text(settings::File::Config, &path, &text, key, op, None)?;
        text.clone_from(&plan.text);
        last = Some(plan);
    }
    if let Some(mut plan) = last {
        plan.read = read;
        settings::apply(&plan)?;
    }
    Ok(())
}
