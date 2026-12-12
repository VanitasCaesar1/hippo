use serde_json::Value;
use time::format_description::well_known::Rfc3339;
use time::{Month, OffsetDateTime};

use crate::data::agent_name;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    NotStarted,
    InProgress,
    Skipped,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    pub step: Option<String>,
    pub resume_at: Option<String>,
    pub set_up: bool,
}

impl Status {
    pub fn parse(line: &str) -> Option<Status> {
        let v: Value = serde_json::from_str(line).ok()?;
        if v["event"] != "status" {
            return None;
        }
        let phase = match v["state"].as_str()? {
            "not_started" => Phase::NotStarted,
            "in_progress" => Phase::InProgress,
            "skipped" => Phase::Skipped,
            "done" => Phase::Done,
            _ => return None,
        };
        let text = |key: &str| v[key].as_str().map(str::to_owned);
        Some(Status {
            phase,
            step: text("step"),
            resume_at: text("resume_at"),
            set_up: v["set_up"].as_bool().unwrap_or(false),
        })
    }

    pub fn opens_on_launch(&self) -> bool {
        match self.phase {
            Phase::NotStarted => !self.set_up,
            Phase::InProgress => true,
            Phase::Skipped | Phase::Done => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub path: String,
    pub display: String,
    pub profile: String,
    pub files: u64,
    pub protected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub tool: String,
    pub sessions: u64,
    pub oldest: Option<OffsetDateTime>,
    pub newest: Option<OffsetDateTime>,
    pub folders: Vec<Folder>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Detected {
    pub agents: Vec<Agent>,
    pub looked_in: Vec<String>,
}

fn stamp(v: &Value) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(v.as_str()?, &Rfc3339).ok()
}

impl Detected {
    pub fn parse(line: &str) -> Option<Detected> {
        let v: Value = serde_json::from_str(line).ok()?;
        if v["event"] != "detect" {
            return None;
        }
        let text = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_owned();
        let agents = v["agents"]
            .as_array()?
            .iter()
            .map(|a| Agent {
                tool: text(a, "tool"),
                sessions: a["sessions"].as_u64().unwrap_or(0),
                oldest: stamp(&a["oldest"]),
                newest: stamp(&a["newest"]),
                folders: a["dirs"]
                    .as_array()
                    .map(|dirs| {
                        dirs.iter()
                            .map(|d| Folder {
                                path: text(d, "path"),
                                display: text(d, "display"),
                                profile: text(d, "profile"),
                                files: d["files"].as_u64().unwrap_or(0),
                                protected: d["protected"].as_bool().unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        let looked_in = v["looked_in"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        Some(Detected { agents, looked_in })
    }

    pub fn folders(&self) -> Vec<(&Agent, &Folder)> {
        self.agents
            .iter()
            .flat_map(|a| a.folders.iter().map(move |f| (a, f)))
            .collect()
    }

    pub fn sessions(&self, ticks: &[bool]) -> u64 {
        self.folders()
            .iter()
            .zip(ticks)
            .filter(|(_, on)| **on)
            .map(|((_, f), _)| f.files)
            .sum()
    }

    pub fn agents_ticked(&self, ticks: &[bool]) -> usize {
        let mut at = 0;
        let mut n = 0;
        for a in &self.agents {
            let ticked = ticks.iter().skip(at).take(a.folders.len()).any(|t| *t);
            n += usize::from(ticked);
            at += a.folders.len();
        }
        n
    }

    pub fn chosen(&self, ticks: &[bool]) -> Vec<String> {
        self.folders()
            .iter()
            .zip(ticks)
            .filter(|(_, on)| **on)
            .map(|((_, f), _)| f.path.clone())
            .collect()
    }

    pub fn span(&self) -> Option<(OffsetDateTime, OffsetDateTime)> {
        let oldest = self.agents.iter().filter_map(|a| a.oldest).min()?;
        let newest = self.agents.iter().filter_map(|a| a.newest).max()?;
        Some((oldest, newest))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub calls: usize,
    pub command: String,
    pub model_found: bool,
    pub looked_for: Vec<String>,
}

impl Estimate {
    pub fn parse(line: &str) -> Option<Estimate> {
        let v: Value = serde_json::from_str(line).ok()?;
        if v["event"] != "estimate" {
            return None;
        }
        let words = |v: &Value| -> Vec<String> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|s| s.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        Some(Estimate {
            calls: v["calls"].as_u64()? as usize,
            command: words(&v["command"])
                .into_iter()
                .take(2)
                .collect::<Vec<_>>()
                .join(" "),
            model_found: v["model"]["found"].as_bool().unwrap_or(false),
            looked_for: words(&v["model"]["looked_for"]),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub id: u64,
    pub quote: String,
    pub count: u64,
    pub last: Option<OffsetDateTime>,
    pub agents: Vec<String>,
}

impl Quote {
    fn parse(v: &Value) -> Option<Quote> {
        Some(Quote {
            id: v["id"].as_u64()?,
            quote: v["quote"].as_str()?.to_owned(),
            count: v["count"].as_u64().unwrap_or(0),
            last: stamp(&v["last"]),
            agents: v["agents"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|s| s.as_str().map(agent_name))
                        .collect()
                })
                .unwrap_or_default(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thirty {
    pub corrections: u64,
    pub top: Vec<Quote>,
}

pub const QUOTES_SHOWN: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Reading {
    pub files_done: u64,
    pub files_total: u64,
    pub sessions: u64,
    pub corrections: u64,
    pub quotes: Vec<Quote>,
    pub thirty: Option<Thirty>,
    pub confirmed: bool,
    pub rebuild: bool,
    pub ended: bool,
    pub failed: Option<String>,
}

pub enum Change {
    None,
    Counted,
    Quote,
    Ranked,
}

impl Reading {
    pub fn apply(&mut self, line: &str) -> Change {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return Change::None;
        };
        let num = |key: &str| v[key].as_u64();
        match v["event"].as_str() {
            Some("count") => {
                self.files_done = num("files_done").unwrap_or(self.files_done);
                self.files_total = num("files_total").unwrap_or(self.files_total);
                self.sessions = num("sessions").unwrap_or(self.sessions);
                self.corrections = num("corrections").unwrap_or(self.corrections);
                Change::Counted
            }
            Some("repeated") => {
                let Some(q) = Quote::parse(&v) else {
                    return Change::None;
                };
                if std::mem::take(&mut self.rebuild) {
                    self.quotes.clear();
                }
                match self.quotes.iter_mut().find(|k| k.id == q.id) {
                    Some(k) => {
                        *k = q;
                        Change::Counted
                    }
                    None => {
                        self.quotes.push(q);
                        Change::Quote
                    }
                }
            }
            Some("thirty_days") => {
                let top = v["top"]
                    .as_array()
                    .map(|t| t.iter().filter_map(Quote::parse).collect())
                    .unwrap_or_default();
                self.thirty = Some(Thirty {
                    corrections: num("corrections").unwrap_or(0),
                    top,
                });
                self.rebuild = false;
                if self.confirmed {
                    Change::Ranked
                } else {
                    Change::Counted
                }
            }
            Some("confirmed") => {
                self.confirmed = true;
                self.rebuild = true;
                self.thirty = None;
                Change::Counted
            }
            Some("end") => {
                self.ended = true;
                self.files_done = num("files_done").unwrap_or(self.files_done);
                self.sessions = num("sessions").unwrap_or(self.sessions);
                self.corrections = num("corrections").unwrap_or(self.corrections);
                Change::Counted
            }
            Some("error") => {
                self.failed = Some(
                    v["message"]
                        .as_str()
                        .unwrap_or("The read stopped.")
                        .to_owned(),
                );
                Change::Counted
            }
            _ => Change::None,
        }
    }

    pub fn ranked(&self) -> Option<&Thirty> {
        self.thirty.as_ref().filter(|_| self.confirmed)
    }

    pub fn shown_quotes(&self) -> &[Quote] {
        &self.quotes[..self.quotes.len().min(QUOTES_SHOWN)]
    }
}

pub fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", number(n), if n == 1 { one } else { many })
}

pub fn number(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn month(m: Month) -> &'static str {
    match m {
        Month::January => "Jan",
        Month::February => "Feb",
        Month::March => "Mar",
        Month::April => "Apr",
        Month::May => "May",
        Month::June => "Jun",
        Month::July => "Jul",
        Month::August => "Aug",
        Month::September => "Sep",
        Month::October => "Oct",
        Month::November => "Nov",
        Month::December => "Dec",
    }
}

fn local(t: OffsetDateTime) -> OffsetDateTime {
    t.to_offset(cyber_core::usage::local_offset_at(t))
}

pub fn day(t: OffsetDateTime) -> String {
    let t = local(t);
    format!("{} {}", t.day(), month(t.month()))
}

pub fn span(from: OffsetDateTime, to: OffsetDateTime) -> String {
    let (a, b) = (local(from), local(to));
    if a.year() == b.year() {
        format!("{} to {}", day(from), day(to))
    } else {
        format!("{} {} to {} {}", day(from), a.year(), day(to), b.year())
    }
}

pub fn list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [first, last] => format!("{first} and {last}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DETECT: &str = r#"{"event":"detect","agents":[{"bytes":10,"dirs":[{"bytes":9,"display":"~/.claude/projects","excluded":false,"files":50,"newest":"2026-12-10T18:01:40Z","oldest":"2026-11-15T18:01:40Z","path":"/u/.claude/projects","profile":"default","protected":false,"tool":"claude-code"},{"bytes":1,"display":"~/Documents/.claude/projects","excluded":false,"files":5,"newest":"2026-12-10T18:01:40Z","oldest":"2026-05-26T18:01:40Z","path":"/u/Documents/.claude/projects","profile":"docs","protected":true,"tool":"claude-code"}],"newest":"2026-12-10T18:01:40Z","oldest":"2026-05-26T18:01:40Z","sessions":55,"tool":"claude-code"}],"bytes":10,"looked_in":["~/.claude*/projects","~/.codex/sessions"],"sessions":55}"#;

    #[test]
    fn status_opens_welcome_when_not_started_or_in_progress_and_not_when_set_up_skipped_or_done() {
        let of = |state: &str, set_up: bool| {
            Status::parse(&format!(
                r#"{{"event":"status","state":"{state}","step":"index","resume_at":"index","set_up":{set_up}}}"#
            ))
            .unwrap()
            .opens_on_launch()
        };
        assert!(of("not_started", false));
        assert!(of("in_progress", true));
        assert!(!of("not_started", true));
        assert!(!of("skipped", false));
        assert!(!of("done", true));
        assert!(Status::parse("{\"event\":\"end\"}").is_none());
        assert!(Status::parse("not json").is_none());
    }

    #[test]
    fn detect_lists_one_row_per_folder_and_totals_only_the_ticked() {
        let d = Detected::parse(DETECT).unwrap();
        assert_eq!(d.folders().len(), 2);
        assert_eq!(d.sessions(&[true, true]), 55);
        assert_eq!(d.sessions(&[true, false]), 50);
        assert_eq!(d.sessions(&[false, false]), 0);
        assert_eq!(d.agents_ticked(&[false, true]), 1);
        assert_eq!(d.agents_ticked(&[false, false]), 0);
        assert_eq!(d.chosen(&[false, true]), ["/u/Documents/.claude/projects"]);
        assert!(d.folders()[1].1.protected);
        assert_eq!(d.looked_in.len(), 2);
    }

    fn quote(id: u64, count: u64) -> String {
        format!(
            r#"{{"event":"repeated","id":{id},"quote":"q{id}","count":{count},"last":"2026-12-10T18:00:00Z","agents":["claude-code"]}}"#
        )
    }

    #[test]
    fn quotes_are_only_added_and_a_known_one_changes_its_count_in_place() {
        let mut r = Reading::default();
        assert!(matches!(r.apply(&quote(0, 2)), Change::Quote));
        assert!(matches!(r.apply(&quote(1, 2)), Change::Quote));
        assert!(matches!(r.apply(&quote(0, 3)), Change::Counted));
        assert_eq!(r.quotes.len(), 2);
        assert_eq!(r.quotes[0].count, 3);
        assert_eq!(r.quotes[0].agents, ["Claude Code"]);
        for id in 2..9 {
            r.apply(&quote(id, 2));
        }
        assert_eq!(r.shown_quotes().len(), QUOTES_SHOWN);
        assert_eq!(r.shown_quotes()[0].id, 0);
    }

    #[test]
    fn the_ranked_three_show_only_once_confirmed_and_replace_the_quotes_once() {
        let mut r = Reading::default();
        r.apply(&quote(0, 2));
        let top = r#"{"event":"thirty_days","corrections":51,"top":[{"id":0,"quote":"a","count":19,"last":"2026-12-10T18:00:00Z","agents":["codex"]}]}"#;
        assert!(matches!(r.apply(top), Change::Counted));
        assert!(
            r.ranked().is_none(),
            "before the commit the 30 days are not final"
        );
        r.apply(r#"{"event":"confirmed","excluded":[],"sessions":50,"corrections":50}"#);
        assert!(r.thirty.is_none());
        assert!(matches!(r.apply(top), Change::Ranked));
        assert_eq!(r.ranked().unwrap().top[0].agents, ["Codex"]);
        assert_eq!(r.ranked().unwrap().corrections, 51);
    }

    #[test]
    fn a_rebuild_after_the_commit_replaces_the_quotes_without_a_gap() {
        let mut r = Reading::default();
        r.apply(&quote(0, 5));
        r.apply(&quote(1, 4));
        r.apply(r#"{"event":"confirmed","excluded":[],"sessions":1,"corrections":1}"#);
        assert_eq!(r.quotes.len(), 2, "the rows stay until the new ones come");
        r.apply(&quote(0, 3));
        assert_eq!(r.quotes.len(), 1);
        assert_eq!(r.quotes[0].count, 3);
    }

    #[test]
    fn counts_end_and_errors_land() {
        let mut r = Reading::default();
        r.apply(r#"{"event":"count","files_done":3,"files_total":9,"sessions":3,"corrections":2,"reached":null}"#);
        assert_eq!((r.files_done, r.files_total, r.corrections), (3, 9, 2));
        r.apply(r#"{"event":"end","files_done":9,"sessions":8,"corrections":7,"committed":true}"#);
        assert!(r.ended);
        assert_eq!(r.sessions, 8);
        r.apply(r#"{"event":"error","message":"no agent history found"}"#);
        assert_eq!(r.failed.as_deref(), Some("no agent history found"));
    }

    #[test]
    fn the_estimate_names_the_command_and_how_many_calls() {
        let e = Estimate::parse(r#"{"event":"estimate","calls":4,"command":["claude","-p","--no-session-persistence"],"groups":[],"model":{"found":true,"looked_for":["claude"]},"unmatched":0}"#).unwrap();
        assert_eq!(
            (e.calls, e.command.as_str(), e.model_found),
            (4, "claude -p", true)
        );
        assert!(Estimate::parse("{\"event\":\"end\",\"calls\":4}").is_none());
    }

    #[test]
    fn numbers_group_with_a_narrow_space_and_words_agree_with_their_count() {
        assert_eq!(number(1240), "1\u{202f}240");
        assert_eq!(number(212), "212");
        assert_eq!(plural(1, "agent", "agents"), "1 agent");
        assert_eq!(plural(3, "agent", "agents"), "3 agents");
        assert_eq!(list(&["a".into(), "b".into(), "c".into()]), "a, b, and c");
    }
}
