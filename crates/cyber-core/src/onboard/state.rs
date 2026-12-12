use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::hooks::RowAgent;

pub const FILE_NAME: &str = "onboard-state.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Install,
    Detect,
    Index,
    Draft,
    Keep,
    Deliver,
    Schedule,
}

impl Step {
    pub const ALL: [Step; 7] = [
        Step::Install,
        Step::Detect,
        Step::Index,
        Step::Draft,
        Step::Keep,
        Step::Deliver,
        Step::Schedule,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Step::Install => "install",
            Step::Detect => "detect",
            Step::Index => "index",
            Step::Draft => "draft",
            Step::Keep => "keep",
            Step::Deliver => "deliver",
            Step::Schedule => "schedule",
        }
    }

    pub fn number(self) -> usize {
        Step::ALL.iter().position(|s| *s == self).unwrap_or(0) + 1
    }

    pub fn next(self) -> Option<Step> {
        Step::ALL.get(self.number()).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "step", rename_all = "snake_case")]
pub enum Status {
    NotStarted,
    InProgress(Step),
    Skipped(Step),
    Done,
}

impl Status {
    pub fn resume_at(self) -> Option<Step> {
        match self {
            Status::NotStarted => Some(Step::Install),
            Status::InProgress(step) | Status::Skipped(step) => Some(step),
            Status::Done => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    step: Step,
    #[serde(default)]
    skipped: bool,
    #[serde(default)]
    done: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    declined: Vec<RowAgent>,
}

pub fn path(home: &Path) -> PathBuf {
    home.join(FILE_NAME)
}

fn load(home: &Path) -> Result<Option<Record>> {
    let file = path(home);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::io_at(&file, e)),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| Error::Record(format!("{}: {e}", file.display())))
}

fn save(home: &Path, record: &Record) -> Result<()> {
    fs::create_dir_all(home).map_err(|e| Error::io_at(home, e))?;
    let mut text = serde_json::to_string_pretty(record)?;
    text.push('\n');
    crate::util::write_atomic(&path(home), text.as_bytes())
}

pub fn status(home: &Path) -> Result<Status> {
    Ok(match load(home)? {
        None => Status::NotStarted,
        Some(r) if r.done => Status::Done,
        Some(r) if r.skipped => Status::Skipped(r.step),
        Some(r) => Status::InProgress(r.step),
    })
}

fn declined_in(home: &Path) -> Result<Vec<RowAgent>> {
    Ok(load(home)?.map(|r| r.declined).unwrap_or_default())
}

pub fn declined(home: &Path) -> Vec<RowAgent> {
    declined_in(home).unwrap_or_default()
}

pub fn reach(home: &Path, step: Step) -> Result<()> {
    save(
        home,
        &Record {
            step,
            skipped: false,
            done: false,
            declined: declined_in(home)?,
        },
    )
}

pub(crate) fn reach_declining(home: &Path, step: Step, declined: &[RowAgent]) -> Result<()> {
    save(
        home,
        &Record {
            step,
            skipped: false,
            done: false,
            declined: declined.to_vec(),
        },
    )
}

pub fn finish(home: &Path) -> Result<()> {
    save(
        home,
        &Record {
            step: Step::Schedule,
            skipped: false,
            done: true,
            declined: declined_in(home)?,
        },
    )
}

pub fn skip(home: &Path, reached: Step) -> Result<()> {
    save(
        home,
        &Record {
            step: reached,
            skipped: true,
            done: false,
            declined: declined_in(home)?,
        },
    )?;
    super::scratch::cleanup(home).map(|_| ())
}
