pub mod checks;
pub mod detect;
pub mod draft;
pub mod groups;
pub mod memory;
pub mod repeats;
pub mod route;
mod rules_cache;
pub mod team;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use ulid::Ulid;

use crate::config::{Config, Workspace};
use crate::dream::apply;
use crate::dream::reviewer::Review;
use crate::dream::{sections, validate};
use crate::error::{Error, Result};
use crate::index::Index;
use crate::notes::{self, Notes};
use crate::records::{self, ProposalKind, Verdict};
use crate::rollup::Rollup;
use crate::util::{hex, json_files, sha256, write_atomic, write_atomic_relaxed};
pub use rules_cache::{rules_view, RulesView};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Correction,
    Failure,
    AskRule,
    AskNote,
    Miss,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Correction => "correction",
            Kind::Failure => "failure",
            Kind::AskRule => "ask-rule",
            Kind::AskNote => "ask-note",
            Kind::Miss => "miss",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Pending,
    Kept,
    Dismissed,
    Declined,
    Rejected,
    Retired,
    Unknown(String),
}

impl Status {
    pub fn closed(&self) -> bool {
        matches!(
            self,
            Status::Dismissed | Status::Declined | Status::Rejected
        )
    }

    pub fn as_str(&self) -> &str {
        match self {
            Status::Pending => "pending",
            Status::Kept => "kept",
            Status::Dismissed => "dismissed",
            Status::Declined => "declined",
            Status::Rejected => "rejected",
            Status::Retired => "retired",
            Status::Unknown(raw) => raw,
        }
    }
}

impl Serialize for Status {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Status {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        Ok(match raw.as_str() {
            "pending" => Status::Pending,
            "kept" => Status::Kept,
            "dismissed" => Status::Dismissed,
            "declined" => Status::Declined,
            "rejected" => Status::Rejected,
            "retired" => Status::Retired,
            _ => Status::Unknown(raw),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Guard,
    Check,
    Prose,
    Unknown(String),
}

impl Route {
    pub fn as_str(&self) -> &str {
        match self {
            Route::Guard => "guard",
            Route::Check => "check",
            Route::Prose => "prose",
            Route::Unknown(raw) => raw,
        }
    }
}

impl Serialize for Route {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Route {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        Ok(match raw.as_str() {
            "guard" => Route::Guard,
            "check" => Route::Check,
            "prose" => Route::Prose,
            _ => Route::Unknown(raw),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardProposal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
    #[serde(rename = "match", default, skip_serializing_if = "Option::is_none")]
    pub r#match: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unless: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<Vec<String>>,
    pub action: crate::guard::Action,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckProposal {
    pub kind: String,
    pub ecosystem: String,
    #[serde(default)]
    pub params: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Replay {
    pub days: u32,
    pub evidence_sessions: u32,
    pub caught: u32,
    pub other_calls: u64,
    pub other_fires: u64,
    pub noise: f64,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
}

impl Eq for Replay {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<GuardProposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<CheckProposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<Replay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub by: Keeper,
    pub receipt: Ulid,
    #[serde(rename = "where")]
    pub where_: String,
    pub rule: String,
    pub name: String,
}

pub const REOPEN_AFTER: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub session: String,
    pub ordinal: u32,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub quote: String,
    #[serde(default)]
    pub action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub note: PathBuf,
    #[serde(default)]
    pub section: Option<String>,
    #[serde(default)]
    pub new: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub sessions: usize,
    pub profiles: Vec<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub first: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last: OffsetDateTime,
    #[serde(default)]
    pub most_in_a_day: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LessonReview {
    pub reviewer: String,
    pub invocation: String,
    pub verdict: Verdict,
    pub notes: String,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<crate::runners::RunnerRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptBy {
    pub receipt: Ulid,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub edited: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Keeper>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Keeper {
    Person,
    Agent,
    Auto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Machine,
    Workspace,
    Unknown(String),
}

impl Scope {
    pub fn as_str(&self) -> &str {
        match self {
            Scope::Machine => "machine",
            Scope::Workspace => "workspace",
            Scope::Unknown(raw) => raw,
        }
    }
}

impl Serialize for Scope {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Scope {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        Ok(match raw.as_str() {
            "machine" => Scope::Machine,
            "workspace" => Scope::Workspace,
            _ => Scope::Unknown(raw),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Links {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Ulid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supersedes: Vec<Ulid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<Ulid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drafts: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lesson {
    pub id: Ulid,
    pub kind: Kind,
    pub key: String,
    #[serde(default)]
    pub terms: Vec<String>,
    pub title: String,
    pub rule: String,
    pub target: Option<Target>,
    pub evidence: Vec<Evidence>,
    pub seen: Seen,
    pub status: Status,
    #[serde(default)]
    pub review: Option<LessonReview>,
    #[serde(with = "time::serde::rfc3339")]
    pub created: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated: OffsetDateTime,
    #[serde(default)]
    pub closed_sessions: Option<usize>,
    #[serde(default)]
    pub kept: Option<KeptBy>,
    #[serde(default)]
    pub ask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<Route>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Proposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied: Option<Applied>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<String>,
    #[serde(flatten)]
    pub links: Links,
    #[serde(flatten)]
    pub other: BTreeMap<String, serde_json::Value>,
}

impl Lesson {
    pub fn save(&self, home: &Path) -> Result<()> {
        let dir = dir(home);
        fs::create_dir_all(&dir).map_err(|e| Error::io_at(&dir, e))?;
        write_atomic(
            &dir.join(format!("{}.json", self.id)),
            &records::encode_shared(self)?,
        )?;
        let _ = fs::remove_file(rules_cache::cache_path(home));
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Lesson> {
        #[cfg(test)]
        rules_cache::READS.with(|r| r.set((r.get().0 + 1, r.get().1)));
        let mut value: serde_json::Value =
            records::decode(&fs::read(path).map_err(|e| Error::io_at(path, e))?)?;
        let raw = value.as_object_mut().and_then(|o| o.remove("proposal"));
        let raw_applied = value.as_object_mut().and_then(|o| o.remove("applied"));
        let mut lesson: Lesson = serde_json::from_value(value)?;
        lesson.other.remove("protocol");
        lesson.other.remove("cyber_version");
        if let Some(raw) = raw {
            match serde_json::from_value::<Proposal>(raw.clone()) {
                Ok(p) if serde_json::to_value(&p).ok().as_ref() == Some(&raw) => {
                    lesson.proposal = Some(p);
                }
                _ => {
                    lesson.other.insert("proposal".to_owned(), raw);
                }
            }
        }
        if let Some(raw) = raw_applied {
            match serde_json::from_value::<Applied>(raw.clone()) {
                Ok(a) if serde_json::to_value(&a).ok().as_ref() == Some(&raw) => {
                    lesson.applied = Some(a);
                }
                _ => {
                    lesson.other.insert("applied".to_owned(), raw);
                }
            }
        }
        Ok(lesson)
    }

    pub fn set_route(&mut self, routed: route::Routed) {
        self.route = Some(routed.route);
        self.proposal = routed.proposal;
        self.why = routed.why;
        self.other.remove("proposal");
    }
}

pub fn dir(home: &Path) -> PathBuf {
    home.join("lessons")
}

pub fn list(home: &Path) -> Result<Vec<Lesson>> {
    let mut out: Vec<Lesson> = json_files(&dir(home))?
        .iter()
        .filter_map(|p| Lesson::load(p).ok())
        .collect();
    out.sort_by(|a, b| b.seen.last.cmp(&a.seen.last).then_with(|| b.id.cmp(&a.id)));
    Ok(out)
}

pub fn pending(home: &Path) -> Result<Vec<Lesson>> {
    Ok(list(home)?
        .into_iter()
        .filter(|l| l.status == Status::Pending)
        .collect())
}

pub fn get(home: &Path, id: Ulid) -> Result<Lesson> {
    let path = dir(home).join(format!("{id}.json"));
    if !path.exists() {
        return Err(Error::Record(format!(
            "no lesson {id}; cyber lessons --all lists the lessons"
        )));
    }
    Lesson::load(&path)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub at: Option<OffsetDateTime>,
    pub days: u32,
    pub sessions: usize,
    pub candidates: usize,
    pub drafted: usize,
    pub confirmed: usize,
    pub model_calls: usize,
    pub error: Option<String>,
    #[serde(default)]
    pub shared_matched: usize,
    #[serde(default)]
    pub placed: usize,
    #[serde(default)]
    pub match_calls: usize,
    #[serde(default)]
    pub left: usize,
}

impl State {
    pub fn path(home: &Path) -> PathBuf {
        home.join("lessons-state.json")
    }

    pub fn load(home: &Path) -> Option<State> {
        fs::read(State::path(home))
            .ok()
            .and_then(|b| records::decode(&b).ok())
    }

    pub fn save(&self, home: &Path) -> Result<()> {
        write_atomic(&State::path(home), &records::encode(self)?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub lesson: Lesson,
    pub receipt: records::Receipt,
    pub proposal: records::Proposal,
    pub replaced: Vec<String>,
}

pub fn keep(
    cfg: &Config,
    ws: &Workspace,
    id: Ulid,
    title: Option<&str>,
    text: Option<&str>,
    now: OffsetDateTime,
) -> Result<Kept> {
    let lesson = get(&cfg.home, id)?;
    keep_lesson(cfg, ws, lesson, title, text, now)
}

pub fn keep_lesson(
    cfg: &Config,
    ws: &Workspace,
    lesson: Lesson,
    title: Option<&str>,
    text: Option<&str>,
    now: OffsetDateTime,
) -> Result<Kept> {
    keep_lesson_by(cfg, ws, lesson, title, text, now, keeper())
}

fn keep_lesson_by(
    cfg: &Config,
    ws: &Workspace,
    mut lesson: Lesson,
    title: Option<&str>,
    text: Option<&str>,
    now: OffsetDateTime,
    by: Keeper,
) -> Result<Kept> {
    let id = lesson.id;
    let dir = team::dir_name(id);
    let shared = team::read(ws);
    let groups = team::groups(&shared);
    let linked: Vec<String> = match team::group_of(&shared, &groups, &dir) {
        Some(g) => groups[g].iter().map(|&i| shared[i].dir.clone()).collect(),
        None => vec![dir.clone()],
    };
    let linked_refs: Vec<&str> = linked.iter().map(String::as_str).collect();
    if let Some((note, _)) = team::markers_in_notes(ws, &linked_refs).into_iter().next() {
        return Err(Error::Record(format!(
            "lesson {dir} is already kept: its marker is in {}",
            note.display()
        )));
    }
    if lesson.status != Status::Pending {
        return Err(Error::Record(format!(
            "lesson {id} is {}, not pending",
            serde_json::to_value(lesson.status)?
                .as_str()
                .unwrap_or("closed")
        )));
    }
    let target = lesson
        .target
        .clone()
        .ok_or_else(|| Error::Record(format!("lesson {id} has no target note")))?;
    let edited = title.is_some_and(|t| t.trim() != lesson.title)
        || text.is_some_and(|t| t.trim() != lesson.rule);
    let title = title.map_or(lesson.title.clone(), |t| t.trim().to_owned());
    let rule = text.map_or(lesson.rule.clone(), |t| t.trim().to_owned());
    if title.is_empty() || rule.is_empty() {
        return Err(Error::Record("a rule needs a title and a text".to_owned()));
    }
    let note_path = ws.root.join(&target.note);
    let exists = note_path.exists();
    let date = now.to_offset(crate::usage::local_offset_at(now)).date();
    let (kind, old, new, before) = if !exists {
        notes::validate_new_note_path(&ws.root, &ws.notes_dir, &target.note)?;
        let new = format!(
            "---\ntype: policy\nstatus: current\nupdated: {date}\n---\n\n# {title}\n\n{} {}\n",
            rule.trim_end(),
            team::marker(&dir)
        );
        (ProposalKind::Create, String::new(), new, Vec::new())
    } else {
        notes::validate_proposal_path(&ws.root, &ws.notes_dir, &target.note)?;
        if crate::dream::validate::is_guard_note(ws, &target.note) {
            return Err(Error::InvalidProposal(
                crate::dream::validate::GUARD_NOTE.to_owned(),
            ));
        }
        let bytes = fs::read(&note_path).map_err(|e| Error::io_at(&note_path, e))?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let bullet = bullet_marked(&title, &rule, date, &dir);
        let (kind, old, new) = insertion(&text, target.section.as_deref(), &bullet);
        (kind, old, new, bytes)
    };
    let after = notes::change(&before, kind, old.as_bytes(), new.as_bytes())?;
    let proposal = records::Proposal {
        id: Ulid::generate(),
        pass: "lessons".to_owned(),
        note: target.note.clone(),
        kind,
        before_hash: hex(&sha256(&before)),
        after_hash: hex(&sha256(&after)),
        old,
        new,
        evidence: lesson
            .evidence
            .iter()
            .map(|e| records::Evidence {
                session: e.session.clone(),
                ordinal: e.ordinal,
            })
            .collect(),
        reason: format!("lesson {id} ({}), kept by the person", lesson.kind.as_str()),
    };
    validate::write(ws, &proposal)?;
    let model = lesson.review.as_ref().map_or_else(
        || "no model review".to_owned(),
        |r| {
            format!(
                "{} {} it at {}",
                r.reviewer,
                if r.verdict == Verdict::Confirm {
                    "confirmed"
                } else {
                    "rejected"
                },
                r.at
            )
        },
    );
    let review = Review {
        verdict: Verdict::Confirm,
        notes: format!(
            "kept from lesson {id}; {model}{}",
            if edited {
                "; the person edited the text"
            } else {
                ""
            }
        ),
        reviewer: "human".to_owned(),
        invocation: format!("cyber lessons keep {id}"),
        at: now,
        runner: None,
    };
    let receipt = match apply::confirm(ws, &proposal, &review)? {
        apply::Applied::Written(r) => r,
        apply::Applied::NoteChanged(_) => {
            return Err(Error::Record(format!(
                "{} changed while the lesson was kept; try again",
                target.note.display()
            )))
        }
    };
    lesson.title = title;
    lesson.rule = rule;
    lesson.status = Status::Kept;
    lesson.updated = now;
    lesson.kept = Some(KeptBy {
        receipt: receipt.id,
        at: now,
        edited,
        by: Some(by),
    });
    if team::inbox_dir(ws).join(&dir).is_dir() {
        if let Some(member) = cfg.member.as_deref() {
            team::decide(
                ws,
                member,
                &dir,
                &team::Decision {
                    verdict: team::Verdict::Keep,
                    by: member.to_owned(),
                    at: now,
                    receipt: Some(receipt.id),
                    edited,
                    reason: None,
                    sessions_at: 0,
                },
            )?;
            lesson.shared = Some(dir.clone());
        }
    }
    lesson.save(&cfg.home)?;
    let mut replaced = Vec::new();
    for old in lesson.links.supersedes.clone() {
        replaced.push(supersede(cfg, ws, old, id, now)?);
    }
    Ok(Kept {
        lesson,
        receipt,
        proposal,
        replaced,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub id: Ulid,
    pub text: String,
    pub machine: bool,
    pub sessions: usize,
    pub terms: Vec<String>,
    pub route: Option<Route>,
    pub applied_rule: Option<String>,
}

pub fn kept_rules(home: &Path, ws: Option<&Workspace>) -> Vec<Rule> {
    RulesView::build(&list(home).unwrap_or_default()).rules(ws)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptRule {
    pub lesson: Lesson,
    pub note: Option<PathBuf>,
    pub receipt: Ulid,
    pub replaced: Vec<String>,
}

pub fn kept_log(home: &Path) -> PathBuf {
    dir(home).join("kept.jsonl")
}

pub fn keep_rule(
    cfg: &Config,
    ws: Option<&Workspace>,
    id: Ulid,
    title: Option<&str>,
    text: Option<&str>,
    into_note: bool,
    now: OffsetDateTime,
) -> Result<KeptRule> {
    keep_rule_by(cfg, ws, id, title, text, into_note, now, keeper())
}

#[allow(clippy::too_many_arguments)]
fn keep_rule_by(
    cfg: &Config,
    ws: Option<&Workspace>,
    id: Ulid,
    title: Option<&str>,
    text: Option<&str>,
    into_note: bool,
    now: OffsetDateTime,
    by: Keeper,
) -> Result<KeptRule> {
    let mut lesson = get(&cfg.home, id)?;
    let machine =
        lesson.target.is_none() || (lesson.links.scope == Some(Scope::Machine) && !into_note);
    if !machine {
        let ws = ws.ok_or(Error::NoWorkspace)?;
        if into_note {
            lesson.links.scope = Some(Scope::Workspace);
        }
        let kept = keep_lesson_by(cfg, ws, lesson, title, text, now, by)?;
        return Ok(KeptRule {
            note: Some(kept.proposal.note.clone()),
            receipt: kept.receipt.id,
            replaced: kept.replaced,
            lesson: kept.lesson,
        });
    }
    if lesson.status != Status::Pending {
        return Err(Error::Record(format!("lesson {id} is not pending")));
    }
    let edited = title.is_some_and(|t| t.trim() != lesson.title)
        || text.is_some_and(|t| t.trim() != lesson.rule);
    if let Some(t) = title {
        lesson.title = t.trim().to_owned();
    }
    if let Some(t) = text {
        lesson.rule = t.trim().to_owned();
    }
    if lesson.title.is_empty() || lesson.rule.is_empty() {
        return Err(Error::Record("a rule needs a title and a text".to_owned()));
    }
    let receipt = Ulid::generate();
    lesson.status = Status::Kept;
    lesson.links.scope = Some(Scope::Machine);
    lesson.updated = now;
    lesson.kept = Some(KeptBy {
        receipt,
        at: now,
        edited,
        by: Some(by),
    });
    log_kept(&cfg.home, receipt, &lesson, "keep", now)?;
    lesson.save(&cfg.home)?;
    let mut replaced = Vec::new();
    for old in lesson.links.supersedes.clone() {
        replaced.push(match ws {
            Some(ws) => supersede(cfg, ws, old, id, now)?,
            None => supersede_record(cfg, old, id, now)?,
        });
    }
    Ok(KeptRule {
        lesson,
        note: None,
        receipt,
        replaced,
    })
}

pub fn undo(cfg: &Config, ws: Option<&Workspace>, id: Ulid, now: OffsetDateTime) -> Result<String> {
    let mut lesson = get(&cfg.home, id)?;
    let Some(kept) = lesson
        .kept
        .clone()
        .filter(|_| lesson.status == Status::Kept)
    else {
        return Err(Error::Record(format!("lesson {id} is not kept")));
    };
    let in_note = lesson.target.is_some() && lesson.links.scope != Some(Scope::Machine);
    let line = if in_note {
        let ws = ws.ok_or(Error::NoWorkspace)?;
        let note = lesson
            .target
            .as_ref()
            .map(|t| t.note.clone())
            .unwrap_or_default();
        let text = fs::read_to_string(ws.root.join(&note)).unwrap_or_default();
        let marker = team::marker(&team::dir_name(id));
        let Some(bullet) = text
            .lines()
            .find(|l| l.contains(&marker))
            .map(|l| format!("{l}\n"))
        else {
            return Err(Error::Record(format!(
                "lesson {id}'s bullet is no longer in {}",
                note.display()
            )));
        };
        let reason = format!("lesson {id} taken back by the person");
        let receipt = remove_line(
            ws,
            &note,
            &text,
            &bullet,
            &reason,
            &format!("cyber lessons undo {id}"),
            now,
        )?;
        format!(
            "{id}: taken back; its bullet is out of {} (receipt {receipt}; cyber revert {receipt} puts it back)",
            note.display()
        )
    } else {
        log_kept(&cfg.home, kept.receipt, &lesson, "undo", now)?;
        format!("{id}: taken back; no session gets it now")
    };
    let line = match lesson.applied.take() {
        Some(applied) => {
            let removal = take_back_guard_rule(cfg, ws, &lesson, &applied, now)?;
            format!("{line}; {removal}")
        }
        None => line,
    };
    lesson.status = Status::Dismissed;
    lesson.closed_sessions = Some(lesson.seen.sessions);
    lesson.updated = now;
    lesson.save(&cfg.home)?;
    Ok(line)
}

fn take_back_guard_rule(
    cfg: &Config,
    ws: Option<&Workspace>,
    lesson: &Lesson,
    applied: &Applied,
    now: OffsetDateTime,
) -> Result<String> {
    let suffix = format!("[{}]", team::dir_name(lesson.id));
    let removed = crate::guard::remove_machine_rule(&cfg.home, &suffix)?;
    log_kept(&cfg.home, applied.receipt, lesson, "guard-remove", now)?;
    if !removed {
        return Ok(
            "its guard rule was no longer in machine.toml, so there was nothing to remove"
                .to_owned(),
        );
    }
    let waits = crate::guard::current(cfg, ws).ok().map(|compiled| {
        compiled
            .waiting
            .iter()
            .any(|w| w.starts_with("rule removed:") && w.contains(&suffix))
    });
    Ok(match waits {
        Some(true) => "its guard rule is out of machine.toml, but removing a rule waits for cyber accept: it stays in force until you run it".to_owned(),
        Some(false) => "its guard rule is out of machine.toml and no longer in force".to_owned(),
        None => "its guard rule is out of machine.toml; cyber guard status shows whether it is still in force or waits for cyber accept".to_owned(),
    })
}

pub const ASK_MAX: usize = 3;
pub const ASK_EVERY_HOURS: i64 = 24;

pub fn asked_path(home: &Path) -> PathBuf {
    home.join("lessons-asked.json")
}

fn load_asked(home: &Path) -> BTreeMap<String, String> {
    fs::read(asked_path(home))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn asked_at(asked: &BTreeMap<String, String>, id: Ulid) -> Option<OffsetDateTime> {
    asked
        .get(&id.to_string())
        .and_then(|t| OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).ok())
}

pub fn was_asked(home: &Path, id: Ulid, now: OffsetDateTime) -> bool {
    asked_at(&load_asked(home), id)
        .is_some_and(|t| now - t <= time::Duration::hours(ASK_EVERY_HOURS))
}

pub fn ask(home: &Path, now: OffsetDateTime) -> Option<(String, Vec<Ulid>)> {
    RulesView::build(&list(home).ok()?).ask(home, now)
}

pub fn mark_asked(home: &Path, ids: &[Ulid], now: OffsetDateTime) {
    let mut asked = load_asked(home);
    let stamp = now
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    for id in ids {
        asked.insert(id.to_string(), stamp.clone());
    }
    if let Ok(bytes) = serde_json::to_vec(&asked) {
        let _ = write_atomic_relaxed(&asked_path(home), &bytes);
    }
}

pub const AUTO_KEEP_SESSIONS: usize = 3;

pub fn auto_keep(cfg: &Config, ws: &Workspace, now: OffsetDateTime) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(all) = list(&cfg.home) else {
        return out;
    };
    for l in all {
        if l.status != Status::Pending
            || l.links.source.is_some()
            || !l.links.supersedes.is_empty()
            || l.seen.sessions < AUTO_KEEP_SESSIONS
        {
            continue;
        }
        match keep_rule_by(cfg, Some(ws), l.id, None, None, false, now, Keeper::Auto) {
            Ok(_) => out.push(format!(
                "auto_keep kept: {} (seen in {} sessions; cyber lessons undo {} takes it back)",
                l.title, l.seen.sessions, l.id
            )),
            Err(err) => out.push(format!("auto_keep could not keep {}: {err}", l.id)),
        }
    }
    out
}

fn log_kept(
    home: &Path,
    receipt: Ulid,
    lesson: &Lesson,
    action: &str,
    now: OffsetDateTime,
) -> Result<()> {
    use std::io::Write as _;
    let path = kept_log(home);
    fs::create_dir_all(dir(home)).map_err(|e| Error::io_at(&dir(home), e))?;
    let line = serde_json::json!({
        "receipt": receipt.to_string(),
        "lesson": lesson.id.to_string(),
        "action": action,
        "at": now.format(&time::format_description::well_known::Rfc3339).unwrap_or_default(),
        "by": lesson.kept.as_ref().and_then(|k| k.by),
        "title": lesson.title,
        "rule": lesson.rule,
    });
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| Error::io_at(&path, e))?;
    writeln!(f, "{line}").map_err(|e| Error::io_at(&path, e))?;
    Ok(())
}

fn supersede_record(cfg: &Config, old: Ulid, by: Ulid, now: OffsetDateTime) -> Result<String> {
    let mut lesson = get(&cfg.home, old)?;
    let line = format!("replaced: {}", lesson.title);
    lesson.status = Status::Dismissed;
    lesson.links.superseded_by = Some(by);
    lesson.closed_sessions = Some(lesson.seen.sessions);
    lesson.updated = now;
    lesson.save(&cfg.home)?;
    Ok(line)
}

pub fn supersede(
    cfg: &Config,
    ws: &Workspace,
    old: Ulid,
    by: Ulid,
    now: OffsetDateTime,
) -> Result<String> {
    let mut lesson = get(&cfg.home, old)?;
    let title = if lesson.title.is_empty() {
        old.to_string()
    } else {
        lesson.title.clone()
    };
    let mut line = format!("replaced: {title}");
    if lesson.status == Status::Kept {
        let dir = team::dir_name(old);
        let shared = lesson.shared.is_some() || team::inbox_dir(ws).join(&dir).is_dir();
        match lesson.target.clone() {
            _ if shared => {
                line = format!("{title}: a team rule; change the team note by hand");
            }
            Some(target) => {
                let note_path = ws.root.join(&target.note);
                let text = fs::read_to_string(&note_path).unwrap_or_default();
                let marker = team::marker(&dir);
                let bullet = text
                    .lines()
                    .find(|l| l.contains(&marker))
                    .map(|l| format!("{l}\n"));
                match bullet {
                    Some(bullet) => {
                        let reason =
                            format!("lesson {old} replaced by lesson {by}, kept by the person");
                        match remove_line(
                            ws,
                            &target.note,
                            &text,
                            &bullet,
                            &reason,
                            &format!("cyber lessons keep {by}"),
                            now,
                        ) {
                            Ok(receipt) => {
                                line = format!(
                                    "replaced: {title} (its bullet in {} removed, receipt {receipt})",
                                    target.note.display()
                                );
                            }
                            Err(err) => {
                                line = format!(
                                    "replaced: {title}; remove its bullet in {} by hand ({err})",
                                    target.note.display()
                                );
                            }
                        }
                    }
                    None => {
                        line = format!(
                            "replaced: {title}; its bullet is no longer in {}",
                            target.note.display()
                        );
                    }
                }
            }
            None => {}
        }
    }
    lesson.status = Status::Dismissed;
    lesson.links.superseded_by = Some(by);
    lesson.closed_sessions = Some(lesson.seen.sessions);
    lesson.updated = now;
    lesson.save(&cfg.home)?;
    Ok(line)
}

fn remove_line(
    ws: &Workspace,
    note: &Path,
    text: &str,
    bullet: &str,
    reason: &str,
    invocation: &str,
    now: OffsetDateTime,
) -> Result<Ulid> {
    notes::validate_proposal_path(&ws.root, &ws.notes_dir, note)?;
    let before = text.as_bytes();
    let after = notes::change(before, ProposalKind::Replace, bullet.as_bytes(), b"")?;
    let proposal = records::Proposal {
        id: Ulid::generate(),
        pass: "lessons".to_owned(),
        note: note.to_path_buf(),
        kind: ProposalKind::Replace,
        before_hash: hex(&sha256(before)),
        after_hash: hex(&sha256(&after)),
        old: bullet.to_owned(),
        new: String::new(),
        evidence: Vec::new(),
        reason: reason.to_owned(),
    };
    validate::write(ws, &proposal)?;
    let review = Review {
        verdict: Verdict::Confirm,
        notes: reason.to_owned(),
        reviewer: "human".to_owned(),
        invocation: invocation.to_owned(),
        at: now,
        runner: None,
    };
    match apply::confirm(ws, &proposal, &review)? {
        apply::Applied::Written(r) => Ok(r.id),
        apply::Applied::NoteChanged(_) => Err(Error::Record(format!(
            "{} changed meanwhile",
            note.display()
        ))),
    }
}

pub fn memory_pending(home: &Path) -> Result<Vec<Lesson>> {
    Ok(list(home)?
        .into_iter()
        .filter(|l| l.status == Status::Pending && l.links.source.is_some())
        .collect())
}

pub fn retire_sources(home: &Path, dry_run: bool, now: OffsetDateTime) -> Result<Vec<Lesson>> {
    let mut out = Vec::new();
    for mut lesson in memory_pending(home)? {
        if !dry_run {
            lesson.status = Status::Retired;
            lesson.retired_reason = Some("source-file".to_owned());
            lesson.updated = now;
            lesson.save(home)?;
            log_kept(home, Ulid::generate(), &lesson, "retire-source", now)?;
        }
        out.push(lesson);
    }
    Ok(out)
}

pub fn retire_sources_hint(count: usize) -> String {
    format!(
        "{count} pending {} came from agents' memory files; cyber lessons retire-sources --yes retires them",
        if count == 1 { "lesson" } else { "lessons" }
    )
}

pub fn dismiss(cfg: &Config, id: Ulid, now: OffsetDateTime) -> Result<Lesson> {
    let mut lesson = get(&cfg.home, id)?;
    if lesson.status != Status::Pending {
        return Err(Error::Record(format!("lesson {id} is not pending")));
    }
    lesson.status = Status::Dismissed;
    lesson.closed_sessions = Some(lesson.seen.sessions);
    lesson.updated = now;
    lesson.save(&cfg.home)?;
    Ok(lesson)
}

pub fn restore(cfg: &Config, id: Ulid, now: OffsetDateTime) -> Result<Lesson> {
    let mut lesson = get(&cfg.home, id)?;
    if lesson.status != Status::Dismissed {
        return Err(Error::Record(format!("lesson {id} is not dismissed")));
    }
    lesson.status = Status::Pending;
    lesson.closed_sessions = None;
    lesson.kept = None;
    lesson.updated = now;
    lesson.save(&cfg.home)?;
    Ok(lesson)
}

pub fn bullet_marked(title: &str, rule: &str, date: time::Date, dir: &str) -> String {
    let line = bullet(title, rule, date);
    format!("{} {}\n", line.trim_end(), team::marker(dir))
}

pub fn bullet(title: &str, rule: &str, date: time::Date) -> String {
    let title = title.trim().trim_end_matches(['.', ':', ';']);
    let rule = rule.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("- **{title}.** {rule} *(lesson kept {date})*\n")
}

pub fn insertion(
    text: &str,
    section: Option<&str>,
    bullet: &str,
) -> (ProposalKind, String, String) {
    let append = || {
        let lead = if text.is_empty() || text.ends_with("\n\n") {
            ""
        } else if text.ends_with('\n') {
            if last_line_is_bullet(text) {
                ""
            } else {
                "\n"
            }
        } else {
            "\n"
        };
        (
            ProposalKind::Append,
            String::new(),
            format!("{lead}{bullet}"),
        )
    };
    let Some(section) = section else {
        return append();
    };
    let parts = sections::sections(text.as_bytes());
    let wanted = section.trim().trim_start_matches('#').trim().to_lowercase();
    let Some(k) = parts.iter().position(|r| {
        let line = text[r.clone()].lines().next().unwrap_or_default();
        line.starts_with('#') && line.trim_start_matches('#').trim().to_lowercase() == wanted
    }) else {
        return append();
    };
    if k + 1 == parts.len() {
        return append();
    }
    let body = &text[parts[k].clone()];
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    let Some(last) = lines.iter().rposition(|l| !l.trim().is_empty()) else {
        return append();
    };
    for above in 0..5 {
        if above > last {
            break;
        }
        let mut old: String = lines[last - above..=last].concat();
        if !old.ends_with('\n') {
            old.push('\n');
        }
        let (count, _) = notes::occurrences(text.as_bytes(), old.as_bytes());
        if count == 1 {
            let gap = if lines[last].trim_start().starts_with("- ") {
                ""
            } else {
                "\n"
            };
            let new = format!("{old}{gap}{bullet}");
            if old.len() + new.len() <= text.len() / 2 {
                return (ProposalKind::Replace, old, new);
            }
            break;
        }
    }
    append()
}

fn last_line_is_bullet(text: &str) -> bool {
    text.trim_end()
        .lines()
        .last()
        .is_some_and(|l| l.trim_start().starts_with("- "))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Candidate {
    pub path: PathBuf,
    pub title: String,
    pub headings: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub agent_rules: bool,
}

pub fn candidate_notes(
    ws: &Workspace,
    notes: &Notes,
    terms: &[String],
    n: usize,
) -> Vec<Candidate> {
    let log = notes::normalise(&ws.log_path);
    let mut scored: Vec<(usize, Option<time::Date>, &PathBuf, &notes::Note)> = Vec::new();
    for (path, note) in &notes.notes {
        let full = notes::normalise(&ws.notes_dir.join(path));
        if full == log || note.frontmatter.r#type.as_deref() == Some("log") {
            continue;
        }
        let title = note.title().to_lowercase();
        let headings: Vec<String> = note.headings().iter().map(|h| h.to_lowercase()).collect();
        let score = terms
            .iter()
            .filter(|t| {
                title.contains(t.as_str()) || headings.iter().any(|h| h.contains(t.as_str()))
            })
            .count();
        if score > 0 {
            scored.push((score, note.frontmatter.updated, path, note));
        }
    }
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(b.2))
    });
    let mut chosen: Vec<(&PathBuf, &notes::Note)> = scored
        .into_iter()
        .take(n)
        .map(|(_, _, path, note)| (path, note))
        .collect();
    let rules: Vec<PathBuf> = std::iter::once(&ws.entry_note)
        .chain(&ws.required_notes)
        .filter_map(|w| {
            notes::normalise(w)
                .strip_prefix(notes::normalise(&ws.notes_dir))
                .map(Path::to_path_buf)
                .ok()
        })
        .collect();
    for wanted in std::iter::once(&ws.entry_note).chain(&ws.required_notes) {
        if chosen.len() >= n + 3 {
            break;
        }
        let Ok(rel) = notes::normalise(wanted)
            .strip_prefix(notes::normalise(&ws.notes_dir))
            .map(Path::to_path_buf)
        else {
            continue;
        };
        if let Some((path, note)) = notes.notes.get_key_value(&rel) {
            if !chosen.iter().any(|(p, _)| *p == path) {
                chosen.push((path, note));
            }
        }
    }
    chosen
        .into_iter()
        .map(|(path, note)| Candidate {
            agent_rules: rules.contains(path),
            path: notes::normalise(&ws.notes_dir.join(path)),
            title: note.title(),
            headings: note
                .headings()
                .iter()
                .map(|h| h.trim_start_matches('#').trim().to_owned())
                .filter(|h| !h.is_empty())
                .take(20)
                .collect(),
        })
        .collect()
}

pub fn new_note_path(ws: &Workspace, title: &str) -> PathBuf {
    let clean: String = title
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let stem: String = clean.chars().take(60).collect();
    let stem = if stem.is_empty() {
        "Lesson".to_owned()
    } else {
        stem
    };
    let mut path = ws.notes_dir.join(format!("{stem}.md"));
    let mut k = 2;
    while ws.root.join(&path).exists() {
        path = ws.notes_dir.join(format!("{stem} {k}.md"));
        k += 1;
    }
    notes::normalise(&path)
}

#[derive(Debug, Clone, Default)]
pub struct Scanned {
    pub state: State,
    pub notes: Vec<String>,
    pub confirmed: Vec<Lesson>,
}

pub fn first_scan_days(home: &Path) -> u32 {
    if home.join("lessons-state.json").exists() {
        7
    } else {
        21
    }
}

pub fn keeper() -> Keeper {
    if crate::accept::agent_marker(|k| std::env::var(k).ok()).is_some() {
        Keeper::Agent
    } else {
        Keeper::Person
    }
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub days: u32,
    pub dry_run: bool,
    pub backfill: bool,
    pub max_calls: usize,
    pub places: crate::hooks::AgentDirs,
}

pub const CORRECTION_DAYS: i64 = 30;
pub const MAX_DRAFTS: u32 = 3;
pub const DISMISSED_SESSIONS: usize = 2;
pub const DISMISSED_DAYS: i64 = 14;

pub fn scan(cfg: &Config, ws: &Workspace, days: u32, dry_run: bool) -> Result<Scanned> {
    scan_with(
        cfg,
        ws,
        &ScanOptions {
            days,
            dry_run,
            backfill: false,
            max_calls: groups::MATCH_CALLS_PER_RUN,
            places: crate::hooks::AgentDirs::from_env(),
        },
    )
}

pub fn wants_draft(g: &groups::Group, l: Option<&Lesson>, now: OffsetDateTime) -> bool {
    if g.sessions().len() < 2 {
        return false;
    }
    let Some(l) = l else { return true };
    let since = |t: OffsetDateTime| {
        let before: BTreeSet<&str> = g
            .members
            .iter()
            .filter(|m| m.at <= t)
            .filter_map(|m| m.session.as_deref())
            .collect();
        g.members
            .iter()
            .filter(|m| m.at > t)
            .filter_map(|m| m.session.as_deref())
            .filter(|s| !before.contains(s))
            .collect::<BTreeSet<_>>()
            .len()
    };
    match &l.status {
        Status::Pending | Status::Kept | Status::Retired | Status::Unknown(_) => false,
        Status::Declined | Status::Rejected => {
            l.links.drafts.unwrap_or(1) < MAX_DRAFTS && since(l.updated) >= 1
        }
        Status::Dismissed => {
            l.links.superseded_by.is_none()
                && since(l.updated) >= DISMISSED_SESSIONS
                && now - l.updated >= time::Duration::days(DISMISSED_DAYS)
        }
    }
}

pub fn scan_with(cfg: &Config, ws: &Workspace, opts: &ScanOptions) -> Result<Scanned> {
    let now = OffsetDateTime::now_utc();
    let offset = crate::usage::local_offset_at(now);
    let index = Index::open(&cfg.home, false)?;
    let rollup = Rollup::open(&cfg.home)?.ok_or(Error::MissingIndex)?;
    let days = opts.days;
    let dry_run = opts.dry_run;
    let since = now - time::Duration::days(i64::from(days.clamp(1, 30)));
    let sessions = detect::session_count(&rollup, since)?;
    let failures = detect::failures(&index, &rollup, since, offset)?;
    let notes = Notes::scan(&ws.notes_root())?;
    let mut records = list(&cfg.home)?;
    let mut out = Scanned {
        state: State {
            at: Some(now),
            days,
            sessions,
            ..State::default()
        },
        ..Scanned::default()
    };

    let corrections_since = if opts.backfill {
        OffsetDateTime::UNIX_EPOCH
    } else {
        now - time::Duration::days(CORRECTION_DAYS)
    };
    let (_, items) = detect::corrections(&index, &rollup, corrections_since)?;
    let mut store = groups::Store::load(&cfg.home)?;
    let titles = |g: &groups::Group| {
        g.lesson
            .and_then(|id| records.iter().find(|l| l.id == id))
            .filter(|l| !l.title.is_empty())
            .map(|l| l.title.clone())
    };
    let placed = groups::place(
        &mut store,
        items,
        groups::Calls::Model(cfg, opts.max_calls),
        &titles,
        now,
    );
    let mut lines = Vec::new();
    for source in memory::discover(&opts.places) {
        if memory::state(cfg, &source.id) == memory::State::On {
            for line in memory::lines(&source) {
                lines.push(groups::Member::from_memory(&source.id, &line, now));
            }
        }
    }
    let from_memory = groups::place_members(
        &mut store,
        lines,
        groups::Calls::Model(cfg, opts.max_calls.saturating_sub(placed.calls)),
        &titles,
        now,
    );
    for p in [&placed, &from_memory] {
        out.state.model_calls += p.calls;
        out.state.match_calls += p.calls;
        out.state.placed += p.local + p.new + p.model + p.unmatched;
        out.state.left += p.left;
        out.notes.extend(p.notes.iter().cloned());
    }
    if opts.backfill && placed.left == 0 {
        store.backfilled = Some(now);
        store.covered_from = Some(OffsetDateTime::UNIX_EPOCH);
    }
    if store.covered_from.is_none_or(|c| c > corrections_since) && placed.left == 0 {
        store.covered_from = Some(corrections_since);
    }
    for g in store.groups.iter_mut().filter(|g| g.lesson.is_none()) {
        let Some(cluster) = g.cluster(offset) else {
            continue;
        };
        if let Some(l) = records
            .iter_mut()
            .find(|l| l.kind == Kind::Correction && l.links.group.is_none() && matches(l, &cluster))
        {
            g.lesson = Some(l.id);
            l.links.group = Some(g.id);
            if !dry_run {
                l.save(&cfg.home)?;
            }
        }
    }
    let mut clusters: Vec<(Option<Ulid>, detect::Cluster)> = Vec::new();
    for g in &store.groups {
        let Some(mut c) = g.cluster(offset) else {
            continue;
        };
        c.reverses = reversed(&store, &records, g).map(|(_, rule)| rule);
        clusters.push((Some(g.id), c));
    }
    out.state.candidates = clusters.len() + failures.len();
    clusters.extend(failures.into_iter().map(|c| (None, c)));

    let team_on = team::enabled(ws);
    let shared = if team_on { team::read(ws) } else { Vec::new() };
    let team_groups = team::groups(&shared);
    let member = cfg
        .member
        .clone()
        .filter(|m| crate::settings::valid_handle(m));
    let writes_shared =
        team_on && !dry_run && member.is_some() && team::Share::of(cfg) == team::Share::Rules;

    let outdated_groups: BTreeSet<Ulid> = store.groups.iter().filter_map(|g| g.reverses).collect();
    let mut to_draft: Vec<(Option<Ulid>, detect::Cluster)> = Vec::new();
    for (gid, cluster) in clusters {
        let team_has = team_on && cluster.kind == Kind::Correction && {
            match team::find_group(&shared, &team_groups, &cluster.terms) {
                None => false,
                Some(tg) => {
                    let group = &team_groups[tg];
                    let held = match team::state(&shared, group) {
                        team::State::Kept | team::State::Crossed => true,
                        team::State::Open => true,
                        team::State::Dismissed => {
                            let at = team::decisions(&shared, group)
                                .iter()
                                .map(|d| d.record.sessions_at)
                                .max()
                                .unwrap_or(0);
                            team::sessions(&shared, group) < at + REOPEN_AFTER
                        }
                    };
                    if held {
                        out.state.shared_matched += 1;
                        if writes_shared {
                            let mine = records.iter().find(|l| record_of(l, gid, &cluster));
                            let dir = mine
                                .and_then(|l| l.shared.clone())
                                .filter(|d| group.iter().any(|&i| shared[i].dir == *d))
                                .unwrap_or_else(|| shared[group[0]].dir.clone());
                            team::write_seen(
                                ws,
                                member.as_deref().unwrap_or_default(),
                                &dir,
                                &team::Counts {
                                    sessions: cluster.sessions.len(),
                                    first: cluster.first,
                                    last: cluster.last,
                                    most_in_a_day: cluster.most_in_a_day,
                                    agents: cluster.profiles.iter().cloned().collect(),
                                },
                            )?;
                        }
                    }
                    held
                }
            }
        };
        let group = gid.and_then(|id| store.get(id));
        let outdated = gid.is_some_and(|id| outdated_groups.contains(&id));
        match records.iter_mut().find(|l| record_of(l, gid, &cluster)) {
            Some(l) => {
                let grew = cluster.sessions.len() > l.seen.sessions;
                merge(l, &cluster, now);
                let again = match group {
                    Some(g) => wants_draft(g, Some(l), now),
                    None => {
                        l.status.closed()
                            && l.seen.sessions >= l.closed_sessions.unwrap_or(0) + REOPEN_AFTER
                    }
                };
                if again && !team_has && !outdated {
                    to_draft.push((gid, cluster));
                } else if grew && !dry_run {
                    l.save(&cfg.home)?;
                }
            }
            None if team_has => {}
            None => {
                let draft = match group {
                    Some(g) => !outdated && wants_draft(g, None, now),
                    None => true,
                };
                if draft {
                    to_draft.push((gid, cluster));
                }
            }
        }
    }
    to_draft.sort_by(|a, b| {
        b.1.sessions
            .len()
            .cmp(&a.1.sessions.len())
            .then_with(|| b.1.last.cmp(&a.1.last))
    });
    let mut chosen: Vec<(Option<Ulid>, detect::Cluster)> = Vec::new();
    for kind in [Kind::Correction, Kind::Failure] {
        chosen.extend(
            to_draft
                .iter()
                .filter(|c| c.1.kind == kind)
                .take(draft::PER_RUN)
                .cloned(),
        );
    }
    let only: Vec<detect::Cluster> = chosen.iter().map(|(_, c)| c.clone()).collect();
    let drafted = draft::draft_clusters(cfg, ws, &notes, &only, &mut out)?;
    for ((gid, cluster), outcome) in chosen.iter().zip(drafted) {
        let Some(outcome) = outcome else { continue };
        let lesson = settle(
            cfg,
            &index,
            &mut store,
            &mut records,
            *gid,
            cluster,
            outcome,
            now,
            !dry_run,
        )?;
        if lesson.status == Status::Pending {
            out.state.confirmed += 1;
            out.confirmed.push(lesson);
        }
    }
    if team_on && !dry_run {
        share_after_scan(cfg, ws, &index, &mut records, member.as_deref(), &mut out)?;
    }
    if !dry_run {
        store.save(&cfg.home)?;
        if cfg.remember.auto_keep {
            let kept = auto_keep(cfg, ws, now);
            out.notes.extend(kept);
        }
        out.state.save(&cfg.home)?;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn settle(
    cfg: &Config,
    index: &Index,
    store: &mut groups::Store,
    records: &mut Vec<Lesson>,
    gid: Option<Ulid>,
    cluster: &detect::Cluster,
    outcome: draft::Outcome,
    now: OffsetDateTime,
    save: bool,
) -> Result<Lesson> {
    let existing = records.iter().position(|l| record_of(l, gid, cluster));
    let mut lesson = match existing {
        Some(i) => records[i].clone(),
        None => new_record(cluster, now),
    };
    merge(&mut lesson, cluster, now);
    if let Some(gid) = gid {
        lesson.links.group = Some(gid);
        lesson.links.drafts = Some(lesson.links.drafts.map_or(1, |d| d + 1));
        lesson.links.supersedes = store
            .get(gid)
            .and_then(|g| reversed(store, records, g))
            .and_then(|(id, _)| id)
            .filter(|id| {
                records
                    .iter()
                    .any(|l| l.id == *id && matches!(l.status, Status::Pending | Status::Kept))
            })
            .into_iter()
            .collect();
    }
    match outcome {
        draft::Outcome::Declined => {
            lesson.status = Status::Declined;
            lesson.closed_sessions = Some(lesson.seen.sessions);
        }
        draft::Outcome::Reviewed {
            title,
            rule,
            target,
            scope,
            review,
            route,
            proposal,
            route_ok,
        } => {
            lesson.title = title;
            lesson.rule = rule;
            lesson.target = target;
            lesson.links.scope = scope;
            let confirmed = review.verdict == Verdict::Confirm;
            lesson.review = Some(review);
            if confirmed {
                let routed = route::resolve(
                    &cfg.home,
                    index,
                    gid.and_then(|id| store.get(id)),
                    route.as_ref(),
                    proposal.as_ref(),
                    route_ok,
                );
                lesson.set_route(routed);
                lesson.status = Status::Pending;
                lesson.closed_sessions = None;
            } else {
                lesson.status = Status::Rejected;
                lesson.closed_sessions = Some(lesson.seen.sessions);
            }
        }
    }
    lesson.updated = now;
    if save {
        lesson.save(&cfg.home)?;
    }
    if let Some(g) = gid.and_then(|id| store.get_mut(id)) {
        g.lesson = Some(lesson.id);
    }
    match existing {
        Some(i) => records[i] = lesson.clone(),
        None => records.push(lesson.clone()),
    }
    Ok(lesson)
}

pub(crate) fn reversed(
    store: &groups::Store,
    records: &[Lesson],
    g: &groups::Group,
) -> Option<(Option<Ulid>, String)> {
    let old = store.get(g.reverses?)?;
    let lesson = old
        .lesson
        .and_then(|id| records.iter().find(|l| l.id == id))
        .filter(|l| !l.rule.is_empty());
    Some(match lesson {
        Some(l) => (Some(l.id), l.rule.clone()),
        None => (None, old.newest_quote()?.to_owned()),
    })
}

pub fn backfill_estimate(cfg: &Config) -> Result<groups::Estimate> {
    let now = OffsetDateTime::now_utc();
    let index = Index::open(&cfg.home, false)?;
    let rollup = Rollup::open(&cfg.home)?.ok_or(Error::MissingIndex)?;
    let (_, items) = detect::corrections(&index, &rollup, OffsetDateTime::UNIX_EPOCH)?;
    let store = groups::Store::load(&cfg.home)?;
    let records = list(&cfg.home)?;
    let draftable = |st: &groups::Store| {
        st.groups
            .iter()
            .filter(|g| {
                let l = g.lesson.and_then(|id| records.iter().find(|l| l.id == id));
                wants_draft(g, l, now)
            })
            .count()
    };
    Ok(groups::estimate(&store, items, &draftable, now))
}

fn needs_route(l: &Lesson) -> bool {
    l.status == Status::Kept
        && l.route.is_none()
        && l.links.source.is_none()
        && matches!(l.kind, Kind::Correction | Kind::Failure)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RoutesEstimate {
    pub lessons: usize,
    pub draft_calls_max: usize,
    pub reviews_max: usize,
}

pub fn routes_estimate(cfg: &Config) -> Result<RoutesEstimate> {
    let wanted: Vec<Lesson> = list(&cfg.home)?.into_iter().filter(needs_route).collect();
    let drafts = [Kind::Correction, Kind::Failure]
        .iter()
        .map(|k| {
            wanted
                .iter()
                .filter(|l| l.kind == *k)
                .count()
                .div_ceil(draft::BATCH)
        })
        .sum();
    Ok(RoutesEstimate {
        lessons: wanted.len(),
        draft_calls_max: drafts,
        reviews_max: wanted.len(),
    })
}

#[derive(Debug, Clone, Default)]
pub struct RoutesRun {
    pub routed: Vec<Lesson>,
    pub left: usize,
    pub model_calls: usize,
    pub notes: Vec<String>,
}

pub fn scan_routes(cfg: &Config, ws: &Workspace, max_calls: usize) -> Result<RoutesRun> {
    let now = OffsetDateTime::now_utc();
    let offset = crate::usage::local_offset_at(now);
    let index = Index::open(&cfg.home, false)?;
    let notes = Notes::scan(&ws.notes_root())?;
    let store = groups::Store::load(&cfg.home)?;
    let wanted: Vec<Lesson> = list(&cfg.home)?.into_iter().filter(needs_route).collect();
    let mut run = RoutesRun::default();
    let mut budget = max_calls;
    let mut chosen: Vec<Lesson> = Vec::new();
    for kind in [Kind::Correction, Kind::Failure] {
        let of_kind: Vec<&Lesson> = wanted.iter().filter(|l| l.kind == kind).collect();
        for chunk in of_kind.chunks(draft::BATCH) {
            let cost = 1 + chunk.len();
            if cost > budget {
                break;
            }
            budget -= cost;
            chosen.extend(chunk.iter().map(|l| (*l).clone()));
        }
    }
    run.left = wanted.len() - chosen.len();
    let mut groups_of: Vec<Option<groups::Group>> = Vec::new();
    let mut clusters: Vec<detect::Cluster> = Vec::new();
    for l in &chosen {
        let group = match (l.kind, l.links.group.and_then(|g| store.get(g))) {
            (_, Some(g)) => Some(g.clone()),
            (Kind::Correction, None) => Some(groups::Group {
                id: Ulid::generate(),
                reverses: None,
                lesson: Some(l.id),
                members: l
                    .evidence
                    .iter()
                    .map(|e| groups::Member::from_evidence(e, &l.terms, groups::Matched::New))
                    .collect(),
                created: now,
            }),
            _ => None,
        };
        let cluster = group
            .as_ref()
            .and_then(|g| g.cluster(offset))
            .unwrap_or_else(|| {
                detect::make_cluster(
                    l.kind,
                    l.key.clone(),
                    l.terms.iter().cloned().collect(),
                    l.evidence.clone(),
                    offset,
                )
            });
        groups_of.push(group);
        clusters.push(cluster);
    }
    let mut scanned = Scanned::default();
    let drafted = draft::draft_clusters(cfg, ws, &notes, &clusters, &mut scanned)?;
    run.model_calls = scanned.state.model_calls;
    run.notes = scanned.notes;
    for ((mut lesson, group), outcome) in chosen.into_iter().zip(groups_of).zip(drafted) {
        let Some(draft::Outcome::Reviewed {
            review,
            route,
            proposal,
            route_ok,
            ..
        }) = outcome
        else {
            run.notes.push(format!(
                "no route for {}: the drafter found no rule",
                lesson.id
            ));
            continue;
        };
        if review.verdict != Verdict::Confirm {
            run.notes.push(format!(
                "no route for {}: the reviewer did not confirm the draft",
                lesson.id
            ));
            continue;
        }
        let routed = route::resolve(
            &cfg.home,
            &index,
            group.as_ref(),
            route.as_ref(),
            proposal.as_ref(),
            route_ok,
        );
        lesson.set_route(routed);
        lesson.save(&cfg.home)?;
        run.routed.push(lesson);
    }
    Ok(run)
}

fn record_of(l: &Lesson, gid: Option<Ulid>, cluster: &detect::Cluster) -> bool {
    match gid {
        Some(g) => l.links.group == Some(g),
        None => matches(l, cluster),
    }
}

fn share_after_scan(
    cfg: &Config,
    ws: &Workspace,
    index: &Index,
    records: &mut [Lesson],
    member: Option<&str>,
    out: &mut Scanned,
) -> Result<()> {
    let writes = member.is_some() && team::Share::of(cfg) == team::Share::Rules;
    let origins = crate::session_meta::origins(index)?;
    let roots = team::workspace_roots(ws);
    let store = groups::Store::load(&cfg.home)?;
    let confirmed: Vec<Ulid> = out.confirmed.iter().map(|l| l.id).collect();
    for lesson in records.iter_mut() {
        if let (Some(dir), true, Some(m)) = (&lesson.shared, writes, member) {
            team::write_seen(ws, m, dir, &team::counts_of(lesson))?;
            continue;
        }
        if lesson.kind != Kind::Correction || !confirmed.contains(&lesson.id) {
            continue;
        }
        if !may_share(lesson, &store, &origins, &roots) {
            continue;
        }
        match (writes, member) {
            (true, Some(m)) => {
                lesson.shared = Some(team::share(ws, m, lesson)?);
                lesson.save(&cfg.home)?;
            }
            _ => out.notes.push(format!(
                "lesson {} can be shared with the team; cyber lessons share shows the files it would write",
                lesson.id
            )),
        }
    }
    Ok(())
}

pub fn shareable(cfg: &Config, ws: &Workspace) -> Result<Vec<Lesson>> {
    let index = Index::open(&cfg.home, false)?;
    let origins = crate::session_meta::origins(&index)?;
    let roots = team::workspace_roots(ws);
    let store = groups::Store::load(&cfg.home)?;
    Ok(list(&cfg.home)?
        .into_iter()
        .filter(|l| {
            l.kind == Kind::Correction
                && matches!(l.status, Status::Pending | Status::Kept)
                && l.shared.is_none()
                && may_share(l, &store, &origins, &roots)
        })
        .collect())
}

fn may_share(
    lesson: &Lesson,
    store: &groups::Store,
    origins: &std::collections::HashMap<String, crate::session_meta::Origin>,
    roots: &[PathBuf],
) -> bool {
    if lesson.links.scope == Some(Scope::Machine) || lesson.links.source.is_some() {
        return false;
    }
    if !team::from_workspace(lesson, origins, roots) {
        return false;
    }
    let Some(group) = lesson.links.group.and_then(|g| store.get(g)) else {
        return true;
    };
    !group.has_memory()
        && group.members.iter().all(|m| {
            m.session.as_ref().is_some_and(|s| {
                origins
                    .get(s)
                    .and_then(|o| o.cwd.as_ref())
                    .is_some_and(|cwd| {
                        let cwd = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.clone());
                        roots.iter().any(|r| cwd.starts_with(r))
                    })
            })
        })
}

pub fn share_lessons(
    cfg: &Config,
    ws: &Workspace,
    member: &str,
    lessons: &[Lesson],
    now: OffsetDateTime,
) -> Result<Vec<String>> {
    let mut dirs = Vec::new();
    for lesson in lessons {
        let mut lesson = lesson.clone();
        let dir = team::share(ws, member, &lesson)?;
        if let (Status::Kept, Some(kept)) = (&lesson.status, &lesson.kept) {
            team::decide(
                ws,
                member,
                &dir,
                &team::Decision {
                    verdict: team::Verdict::Keep,
                    by: member.to_owned(),
                    at: now,
                    receipt: Some(kept.receipt),
                    edited: kept.edited,
                    reason: None,
                    sessions_at: 0,
                },
            )?;
        }
        lesson.shared = Some(dir.clone());
        lesson.save(&cfg.home)?;
        dirs.push(dir);
    }
    Ok(dirs)
}

pub fn share_with_consent(
    cfg: &mut Config,
    ws: &Workspace,
    member: &str,
    lessons: &[Lesson],
    now: OffsetDateTime,
) -> Result<Vec<String>> {
    if !crate::settings::valid_handle(member) {
        return Err(Error::Record(format!(
            "{member:?} is not a handle: letters, digits, - and _, at most 32"
        )));
    }
    for (key, value) in [("member", member), ("share_lessons", "rules")] {
        let plan =
            crate::settings::plan(&cfg.home, key, &crate::settings::Op::Set(value.to_owned()))?;
        crate::settings::apply(&plan)?;
    }
    cfg.member = Some(member.to_owned());
    cfg.share_lessons = Some("rules".into());
    share_lessons(cfg, ws, member, lessons, now)
}

fn record_for_shared(cfg: &Config, ws: &Workspace, dir: &str) -> Result<Lesson> {
    let id: Ulid = dir
        .strip_prefix("L-")
        .and_then(|i| i.parse().ok())
        .ok_or_else(|| {
            Error::Record(format!(
                "{dir} is not a shared lesson id: it is L- and a lesson's 26 letters and digits, such as L-01M6X6VZNF8X666HVGCVJZD4FE; cyber lessons lists the shared ones"
            ))
        })?;
    if let Ok(local) = get(&cfg.home, id) {
        return Ok(local);
    }
    let shared = team::read(ws);
    let lesson = shared.iter().find(|l| l.dir == dir).ok_or_else(|| {
        Error::Record(format!(
            "no shared lesson {dir} in {}; cyber lessons lists the shared ones",
            team::inbox_dir(ws).display()
        ))
    })?;
    let wording = lesson
        .wordings
        .first()
        .ok_or_else(|| Error::Record(format!("shared lesson {dir} has no wording")))?;
    let now = OffsetDateTime::now_utc();
    let first = lesson
        .seen
        .iter()
        .map(|s| s.record.first)
        .min()
        .unwrap_or(now);
    let last = lesson
        .seen
        .iter()
        .map(|s| s.record.last)
        .max()
        .unwrap_or(now);
    let w = &wording.record;
    Ok(Lesson {
        id,
        kind: w.kind,
        key: w.terms.join(" "),
        terms: w.terms.clone(),
        title: w.title.clone(),
        rule: w.rule.clone(),
        target: w.target.clone(),
        evidence: Vec::new(),
        seen: Seen {
            sessions: lesson.seen.iter().map(|s| s.record.sessions).sum(),
            profiles: Vec::new(),
            first,
            last,
            most_in_a_day: 0,
        },
        status: Status::Pending,
        review: None,
        created: now,
        updated: now,
        closed_sessions: None,
        kept: None,
        ask: None,
        shared: Some(dir.to_owned()),
        route: None,
        proposal: None,
        applied: None,
        why: None,
        retired_reason: None,
        links: Links::default(),
        other: BTreeMap::new(),
    })
}

pub fn keep_shared(
    cfg: &Config,
    ws: &Workspace,
    dir: &str,
    title: Option<&str>,
    text: Option<&str>,
    now: OffsetDateTime,
) -> Result<Kept> {
    let lesson = record_for_shared(cfg, ws, dir)?;
    if cfg.member.is_none() {
        return Err(Error::Record(
            "a shared lesson's decision is written under your handle: set it first with cyber config set member <handle> --yes".into(),
        ));
    }
    keep_lesson(cfg, ws, lesson, title, text, now)
}

pub fn dismiss_shared(
    cfg: &Config,
    ws: &Workspace,
    dir: &str,
    reason: Option<&str>,
    of: Option<&str>,
    now: OffsetDateTime,
) -> Result<()> {
    let shared = team::read(ws);
    let groups = team::groups(&shared);
    let g = team::group_of(&shared, &groups, dir).ok_or_else(|| {
        Error::Record(format!(
            "no shared lesson {dir}; cyber lessons lists the shared ones"
        ))
    })?;
    let member = cfg.member.as_deref().ok_or_else(|| {
        Error::Record(
            "a shared lesson's decision is written under your handle: set it first with cyber config set member <handle> --yes".into(),
        )
    })?;
    if let Some(r) = reason {
        if !matches!(r, "wrong" | "duplicate" | "not-for-us") {
            return Err(Error::Record(format!(
                "--reason is wrong, duplicate or not-for-us, found {r:?}"
            )));
        }
    }
    if reason == Some("duplicate") {
        let other = of.ok_or_else(|| {
            Error::Record("a duplicate names the lesson it repeats: --of L-…".into())
        })?;
        if team::group_of(&shared, &groups, other).is_none() {
            return Err(Error::Record(format!("no shared lesson {other}")));
        }
        team::link(ws, member, dir, other, now)?;
    }
    team::decide(
        ws,
        member,
        dir,
        &team::Decision {
            verdict: team::Verdict::Dismiss,
            by: member.to_owned(),
            at: now,
            receipt: None,
            edited: false,
            reason: reason.map(str::to_owned),
            sessions_at: team::sessions(&shared, &groups[g]),
        },
    )?;
    if let Some(id) = dir.strip_prefix("L-").and_then(|i| i.parse::<Ulid>().ok()) {
        if let Ok(mut local) = get(&cfg.home, id) {
            if local.status == Status::Pending {
                local.status = Status::Dismissed;
                local.closed_sessions = Some(local.seen.sessions);
                local.updated = now;
                local.save(&cfg.home)?;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerPlan {
    pub lesson: Ulid,
    pub note: PathBuf,
    pub old: String,
    pub new: String,
}

pub fn plan_markers(cfg: &Config, ws: &Workspace) -> Result<Vec<MarkerPlan>> {
    let mut out = Vec::new();
    for lesson in list(&cfg.home)? {
        if lesson.status != Status::Kept {
            continue;
        }
        let Some(target) = &lesson.target else {
            continue;
        };
        let Ok(text) = fs::read_to_string(ws.root.join(&target.note)) else {
            continue;
        };
        let title = lesson.title.trim().trim_end_matches(['.', ':', ';']);
        let start = format!("- **{title}.**");
        let dir = team::dir_name(lesson.id);
        if text.contains(&team::marker(&dir)) {
            continue;
        }
        let found: Vec<&str> = text
            .lines()
            .filter(|l| {
                l.starts_with(&start)
                    && l.contains("*(lesson kept")
                    && !l.contains(team::MARKER_WORD)
            })
            .collect();
        if let [line] = found.as_slice() {
            let old = format!("{line}\n");
            if notes::occurrences(text.as_bytes(), old.as_bytes()).0 != 1 {
                continue;
            }
            out.push(MarkerPlan {
                lesson: lesson.id,
                note: target.note.clone(),
                new: format!("{} {}\n", line.trim_end(), team::marker(&dir)),
                old,
            });
        }
    }
    Ok(out)
}

pub fn write_markers(
    ws: &Workspace,
    plans: &[MarkerPlan],
    now: OffsetDateTime,
) -> Result<Vec<Ulid>> {
    let mut receipts = Vec::new();
    for plan in plans {
        let path = ws.root.join(&plan.note);
        let before = fs::read(&path).map_err(|e| Error::io_at(&path, e))?;
        let after = notes::change(
            &before,
            ProposalKind::Replace,
            plan.old.as_bytes(),
            plan.new.as_bytes(),
        )?;
        let proposal = records::Proposal {
            id: Ulid::generate(),
            pass: "lessons".to_owned(),
            note: plan.note.clone(),
            kind: ProposalKind::Replace,
            before_hash: hex(&sha256(&before)),
            after_hash: hex(&sha256(&after)),
            old: plan.old.clone(),
            new: plan.new.clone(),
            evidence: Vec::new(),
            reason: format!("marker for kept lesson {}", plan.lesson),
        };
        validate::write(ws, &proposal)?;
        let review = Review {
            verdict: Verdict::Confirm,
            notes: "the lesson's marker on its kept bullet".to_owned(),
            reviewer: "human".to_owned(),
            invocation: "cyber lessons markers --yes".to_owned(),
            at: now,
            runner: None,
        };
        match apply::confirm(ws, &proposal, &review)? {
            apply::Applied::Written(r) => receipts.push(r.id),
            apply::Applied::NoteChanged(_) => {
                return Err(Error::Record(format!(
                    "{} changed meanwhile; run cyber lessons markers again",
                    plan.note.display()
                )))
            }
        }
    }
    Ok(receipts)
}

fn matches(l: &Lesson, cluster: &detect::Cluster) -> bool {
    if l.kind != cluster.kind {
        return false;
    }
    if l.key == cluster.key {
        return true;
    }
    l.kind == Kind::Correction && {
        let terms: BTreeSet<String> = l.terms.iter().cloned().collect();
        detect::same_terms(&terms, &cluster.terms)
    }
}

fn new_record(cluster: &detect::Cluster, now: OffsetDateTime) -> Lesson {
    Lesson {
        id: Ulid::generate(),
        kind: cluster.kind,
        key: cluster.key.clone(),
        terms: cluster.terms.iter().cloned().collect(),
        title: String::new(),
        rule: String::new(),
        target: None,
        evidence: Vec::new(),
        seen: Seen {
            sessions: 0,
            profiles: Vec::new(),
            first: cluster.first,
            last: cluster.last,
            most_in_a_day: 0,
        },
        status: Status::Declined,
        review: None,
        created: now,
        updated: now,
        closed_sessions: None,
        kept: None,
        ask: None,
        shared: None,
        route: None,
        proposal: None,
        applied: None,
        why: None,
        retired_reason: None,
        links: Links::default(),
        other: BTreeMap::new(),
    }
}

fn merge(l: &mut Lesson, cluster: &detect::Cluster, now: OffsetDateTime) {
    for e in &cluster.evidence {
        if !l
            .evidence
            .iter()
            .any(|x| x.session == e.session && x.ordinal == e.ordinal)
        {
            l.evidence.push(e.clone());
        }
    }
    l.evidence.sort_by_key(|e| std::cmp::Reverse(e.at));
    l.evidence.truncate(detect::KEEP_EVIDENCE);
    let mut terms: BTreeSet<String> = l.terms.iter().cloned().collect();
    terms.extend(cluster.terms.iter().cloned());
    l.terms = terms.into_iter().collect();
    l.seen.sessions = l.seen.sessions.max(cluster.sessions.len());
    let mut profiles: BTreeSet<String> = l.seen.profiles.iter().cloned().collect();
    profiles.extend(cluster.profiles.iter().cloned());
    l.seen.profiles = profiles.into_iter().collect();
    l.seen.first = l.seen.first.min(cluster.first);
    l.seen.last = l.seen.last.max(cluster.last);
    l.seen.most_in_a_day = l.seen.most_in_a_day.max(cluster.most_in_a_day);
    let _ = now;
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests;

#[cfg(test)]
mod first_scan_tests {
    #[test]
    fn the_first_scan_reads_21_days_then_7() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(super::first_scan_days(home.path()), 21);
        std::fs::write(home.path().join("lessons-state.json"), "{}").unwrap();
        assert_eq!(super::first_scan_days(home.path()), 7);
    }
}
