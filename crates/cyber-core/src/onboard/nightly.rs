use std::path::Path;

use serde::Serialize;

use super::scratch::edit_config;
use super::state;
use crate::config::DREAM_AT;
use crate::error::Result;
use crate::settings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nightly {
    At(String),
    Skip,
}

impl Nightly {
    pub fn default_time() -> Nightly {
        Nightly::At(DREAM_AT.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Scheduled {
    pub at: Option<String>,
}

pub trait Scheduler {
    fn install(&self) -> Result<()>;
}

impl<F: Fn() -> Result<()>> Scheduler for F {
    fn install(&self) -> Result<()> {
        self()
    }
}

pub fn schedule(home: &Path, choice: Nightly, scheduler: &dyn Scheduler) -> Result<Scheduled> {
    let at = match choice {
        Nightly::Skip => None,
        Nightly::At(time) => {
            edit_config(home, "dream_at", &[settings::Op::Set(time.clone())])?;
            scheduler.install()?;
            Some(time)
        }
    };
    state::finish(home)?;
    Ok(Scheduled { at })
}
