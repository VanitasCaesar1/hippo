use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use time::OffsetDateTime;
use ulid::Ulid;

use super::state::{self, Step};
use crate::config::{Config, Workspace};
use crate::error::{Error, Result};
use crate::index::Index;
use crate::ingest;
use crate::lessons::detect::{self, Cluster};
use crate::lessons::draft::{self, BatchFailure, Draft};
use crate::lessons::{self, groups, Candidate, Lesson, Scope, Status};
use crate::model;
use crate::notes::Notes;
use crate::rollup::{self, Rollup};

pub const MAX_GROUPS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub id: usize,
    pub quote: String,
    pub sessions: usize,
    #[serde(with = "time::serde::rfc3339")]
    pub last: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Estimate {
    pub groups: Vec<Group>,
    pub calls: usize,
    pub command: Vec<String>,
    pub unmatched: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consent {
    calls: usize,
    command: Vec<String>,
}

impl Consent {
    pub fn to(estimate: &Estimate) -> Consent {
        Consent {
            calls: estimate.calls,
            command: estimate.command.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn new() -> Stop {
        Stop::default()
    }

    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Draft,
    Review,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Drafted {
    pub group: usize,
    pub title: String,
    pub rule: String,
    pub scope: Option<Scope>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Judged {
    pub group: usize,
    pub lesson: Ulid,
    pub confirmed: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoRule {
    pub group: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failed {
    pub stage: Stage,
    pub group: Option<usize>,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DraftEnd {
    pub confirmed: usize,
    pub rejected: usize,
    pub no_rule: usize,
    pub waiting: usize,
    pub calls: usize,
    pub failed: bool,
    pub stopped: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Drafted(Drafted),
    Verdict(Judged),
    NoRule(NoRule),
    Failed(Failed),
    End(DraftEnd),
}

pub struct Plan {
    cfg: Config,
    ws: Option<Workspace>,
    notes: Option<Notes>,
    store: groups::Store,
    chosen: Vec<(Ulid, Cluster)>,
    estimate: Estimate,
}

impl Plan {
    pub fn prepare(cfg: &Config, ws: Option<&Workspace>) -> Result<Plan> {
        let now = OffsetDateTime::now_utc();
        let offset = crate::usage::local_offset_at(now);
        let index = Index::open(&cfg.home, false)?;
        rollup::refresh_with(&cfg.home, ws, &index, None)?;
        ingest::clear_rollup_pending(&cfg.home.join(ingest::ROLLUP_PENDING));
        let rollup = Rollup::open(&cfg.home)?.ok_or(Error::MissingIndex)?;
        let since = now - time::Duration::days(lessons::CORRECTION_DAYS);
        let (_, items) = detect::corrections(&index, &rollup, since)?;
        let mut store = groups::Store::load(&cfg.home)?;
        let records = lessons::list(&cfg.home)?;
        let titles = |g: &groups::Group| {
            g.lesson
                .and_then(|id| records.iter().find(|l| l.id == id))
                .filter(|l| !l.title.is_empty())
                .map(|l| l.title.clone())
        };
        let placed = groups::place(&mut store, items, groups::Calls::None, &titles, now);
        let outdated: BTreeSet<Ulid> = store.groups.iter().filter_map(|g| g.reverses).collect();
        let mut chosen: Vec<(Ulid, Cluster)> = Vec::new();
        for g in &store.groups {
            if outdated.contains(&g.id) {
                continue;
            }
            let Some(mut cluster) = g.cluster(offset) else {
                continue;
            };
            if cluster.last < since {
                continue;
            }
            let lesson = g.lesson.and_then(|id| records.iter().find(|l| l.id == id));
            if !lessons::wants_draft(g, lesson, now) {
                continue;
            }
            cluster.reverses = lessons::reversed(&store, &records, g).map(|(_, rule)| rule);
            chosen.push((g.id, cluster));
        }
        chosen.sort_by(|a, b| {
            b.1.sessions
                .len()
                .cmp(&a.1.sessions.len())
                .then_with(|| b.1.last.cmp(&a.1.last))
                .then_with(|| a.0.cmp(&b.0))
        });
        chosen.truncate(MAX_GROUPS);
        let estimate = Estimate {
            groups: chosen
                .iter()
                .enumerate()
                .map(|(id, (_, c))| Group {
                    id,
                    quote: c
                        .evidence
                        .last()
                        .map(|e| e.quote.clone())
                        .unwrap_or_default(),
                    sessions: c.sessions.len(),
                    last: c.last,
                })
                .collect(),
            calls: if chosen.is_empty() {
                0
            } else {
                1 + chosen.len()
            },
            command: cfg.model_command.clone(),
            unmatched: placed.left,
        };
        let notes = match ws {
            Some(ws) => Some(Notes::scan(&ws.notes_root())?),
            None => None,
        };
        Ok(Plan {
            cfg: cfg.clone(),
            ws: ws.cloned(),
            notes,
            store,
            chosen,
            estimate,
        })
    }

    pub fn estimate(&self) -> &Estimate {
        &self.estimate
    }

    pub fn start(self, consent: Consent) -> Result<Drafting> {
        if consent != Consent::to(&self.estimate) {
            return Err(Error::Refused(
                "the consent was given for a different estimate; show the estimate again"
                    .to_owned(),
            ));
        }
        state::reach(&self.cfg.home, Step::Draft)?;
        let records = lessons::list(&self.cfg.home)?;
        Ok(Drafting {
            cfg: self.cfg,
            ws: self.ws,
            notes: self.notes,
            store: self.store,
            records,
            slots: self
                .chosen
                .into_iter()
                .map(|(gid, cluster)| Slot {
                    gid,
                    cluster,
                    state: Pending::Waiting,
                })
                .collect(),
            stop: Stop::new(),
            calls: 0,
            counts: Counts::default(),
        })
    }
}

enum Pending {
    Waiting,
    Drafted {
        draft: Draft,
        offered: Vec<Candidate>,
    },
    Done,
}

struct Slot {
    gid: Ulid,
    cluster: Cluster,
    state: Pending,
}

#[derive(Default)]
struct Counts {
    confirmed: usize,
    rejected: usize,
    no_rule: usize,
}

pub struct Drafting {
    cfg: Config,
    ws: Option<Workspace>,
    notes: Option<Notes>,
    store: groups::Store,
    records: Vec<Lesson>,
    slots: Vec<Slot>,
    stop: Stop,
    calls: usize,
    counts: Counts,
}

impl Drafting {
    pub fn stop_handle(&self) -> Stop {
        self.stop.clone()
    }

    pub fn run(&mut self, on: &mut dyn FnMut(&Event)) -> Result<DraftEnd> {
        let failed = self.work(on)?;
        let stopped = self.stop.is_stopped();
        let end = DraftEnd {
            confirmed: self.counts.confirmed,
            rejected: self.counts.rejected,
            no_rule: self.counts.no_rule,
            waiting: self
                .slots
                .iter()
                .filter(|s| !matches!(s.state, Pending::Done))
                .count(),
            calls: self.calls,
            failed,
            stopped,
        };
        if !failed {
            state::reach(&self.cfg.home, Step::Keep)?;
        }
        on(&Event::End(end.clone()));
        Ok(end)
    }

    fn work(&mut self, on: &mut dyn FnMut(&Event)) -> Result<bool> {
        let waiting: Vec<usize> = (0..self.slots.len())
            .filter(|i| matches!(self.slots[*i].state, Pending::Waiting))
            .collect();
        if !waiting.is_empty() && !self.stop.is_stopped() {
            let refs: Vec<&Cluster> = waiting.iter().map(|i| &self.slots[*i].cluster).collect();
            let place = self.ws.as_ref().zip(self.notes.as_ref());
            self.calls += 1;
            let result =
                model::with_stop(&self.stop.0, || draft::draft_batch(&self.cfg, place, &refs));
            let batch = match result {
                Ok(batch) => batch,
                Err(failure) => {
                    if self.stop.is_stopped() {
                        return Ok(false);
                    }
                    let error = match failure {
                        BatchFailure::Call(err) => err.to_string(),
                        BatchFailure::Reply(why) => format!("the reply was not usable: {why}"),
                    };
                    on(&Event::Failed(Failed {
                        stage: Stage::Draft,
                        group: None,
                        error,
                    }));
                    return Ok(true);
                }
            };
            for (k, at) in waiting.iter().enumerate() {
                match &batch.drafts[k] {
                    Some(
                        drafted @ Draft::Yes {
                            title, rule, scope, ..
                        },
                    ) => {
                        on(&Event::Drafted(Drafted {
                            group: *at,
                            title: title.clone(),
                            rule: rule.clone(),
                            scope: if self.ws.is_some() {
                                scope.clone()
                            } else {
                                Some(Scope::Machine)
                            },
                        }));
                        self.slots[*at].state = Pending::Drafted {
                            draft: drafted.clone(),
                            offered: batch.offered[k].clone(),
                        };
                    }
                    declined => {
                        if declined.is_some() {
                            self.settle(*at, draft::Outcome::Declined)?;
                        }
                        self.counts.no_rule += 1;
                        self.slots[*at].state = Pending::Done;
                        on(&Event::NoRule(NoRule { group: *at }));
                    }
                }
            }
        }
        for at in 0..self.slots.len() {
            if self.stop.is_stopped() {
                return Ok(false);
            }
            let Pending::Drafted { draft, offered } = &self.slots[at].state else {
                continue;
            };
            self.calls += 1;
            let result = model::with_stop(&self.stop.0, || {
                draft::review_draft(
                    &self.cfg,
                    self.ws.as_ref(),
                    &self.slots[at].cluster,
                    offered,
                    draft,
                )
            });
            match result {
                Ok(outcome) => {
                    let lesson = self.settle(at, outcome)?;
                    let confirmed = lesson.status == Status::Pending;
                    if confirmed {
                        self.counts.confirmed += 1;
                    } else {
                        self.counts.rejected += 1;
                    }
                    self.slots[at].state = Pending::Done;
                    on(&Event::Verdict(Judged {
                        group: at,
                        lesson: lesson.id,
                        confirmed,
                        reason: lesson.review.map(|r| r.notes).unwrap_or_default(),
                    }));
                }
                Err(err) => {
                    if self.stop.is_stopped() {
                        return Ok(false);
                    }
                    on(&Event::Failed(Failed {
                        stage: Stage::Review,
                        group: Some(at),
                        error: err.to_string(),
                    }));
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn settle(&mut self, at: usize, outcome: draft::Outcome) -> Result<Lesson> {
        let index = Index::open(&self.cfg.home, false)?;
        let slot = &self.slots[at];
        let lesson = lessons::settle(
            &self.cfg,
            &index,
            &mut self.store,
            &mut self.records,
            Some(slot.gid),
            &slot.cluster,
            outcome,
            OffsetDateTime::now_utc(),
            true,
        )?;
        self.store.save(&self.cfg.home)?;
        Ok(lesson)
    }
}
