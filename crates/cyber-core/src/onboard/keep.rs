use std::path::PathBuf;

use serde::Serialize;
use time::OffsetDateTime;
use ulid::Ulid;

use super::state::{self, Status as Onboarding, Step};
use crate::config::{Config, Workspace};
use crate::error::Result;
use crate::lessons::{self, Evidence, Kind, Scope};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Waiting {
    pub id: Ulid,
    pub title: String,
    pub rule: String,
    pub scope: Option<Scope>,
    pub sessions: usize,
    pub evidence: Vec<Evidence>,
    pub reviewer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Keep,
    Edit { title: String, rule: String },
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decided {
    pub id: Ulid,
    pub kept: bool,
    pub edited: bool,
    pub note: Option<PathBuf>,
    pub receipt: Option<Ulid>,
    pub waiting: usize,
}

pub fn queue(home: &std::path::Path) -> Result<Vec<Waiting>> {
    let mut waiting: Vec<lessons::Lesson> = lessons::pending(home)?
        .into_iter()
        .filter(|l| l.kind == Kind::Correction && l.links.source.is_none())
        .collect();
    waiting.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| a.id.cmp(&b.id)));
    Ok(waiting
        .into_iter()
        .map(|l| Waiting {
            id: l.id,
            title: l.title,
            rule: l.rule,
            scope: l.links.scope,
            sessions: l.seen.sessions,
            evidence: l.evidence,
            reviewer: l.review.map(|r| r.notes),
        })
        .collect())
}

pub fn decide(
    cfg: &Config,
    ws: Option<&Workspace>,
    id: Ulid,
    decision: Decision,
    now: OffsetDateTime,
) -> Result<Decided> {
    let mut decided = Decided {
        id,
        kept: false,
        edited: false,
        note: None,
        receipt: None,
        waiting: 0,
    };
    match decision {
        Decision::Dismiss => {
            lessons::dismiss(cfg, id, now)?;
        }
        Decision::Keep | Decision::Edit { .. } => {
            let (title, rule) = match &decision {
                Decision::Edit { title, rule } => (Some(title.as_str()), Some(rule.as_str())),
                _ => (None, None),
            };
            let kept = lessons::keep_rule(cfg, ws, id, title, rule, false, now)?;
            decided.kept = true;
            decided.edited = kept.lesson.kept.as_ref().is_some_and(|k| k.edited);
            decided.note = kept.note;
            decided.receipt = Some(kept.receipt);
        }
    }
    decided.waiting = queue(&cfg.home)?.len();
    if decided.waiting == 0 && state::status(&cfg.home)? == Onboarding::InProgress(Step::Keep) {
        state::reach(&cfg.home, Step::Deliver)?;
    }
    Ok(decided)
}

pub fn leave(home: &std::path::Path) -> Result<()> {
    state::reach(home, Step::Deliver)
}
