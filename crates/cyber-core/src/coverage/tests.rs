use std::fs;

use super::report::p95;

use super::*;
use crate::adapters::Role;
use crate::hooks::RecordRow;
use crate::index::{SessionSource, Turn};
use crate::records::Tool;

const NOW: &str = "2026-12-08T12:00:00Z";

fn at(ts: &str) -> OffsetDateTime {
    OffsetDateTime::parse(ts, &time::format_description::well_known::Rfc3339).unwrap()
}

fn ago(hours: i64) -> OffsetDateTime {
    at(NOW) - Duration::hours(hours)
}

fn days(n: i64) -> i64 {
    n * 24
}

struct World {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    user: PathBuf,
    home: PathBuf,
    dirs: AgentDirs,
    cfg: Config,
    index: Index,
    rows: Vec<StatusRow>,
    record: HookRecord,
}

fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let user = base.join("u");
    let home = user.join(".cyber");
    fs::create_dir_all(&user).unwrap();
    let dirs = AgentDirs {
        user_home: Some(user.clone()),
        claude_config_dir: None,
        codex_home: Some(user.join(".codex")),
    };
    let cfg = Config::defaults_in(&home);
    let index = Index::open(&home, true).unwrap();
    World {
        _tmp: tmp,
        base,
        user,
        home,
        dirs,
        cfg,
        index,
        rows: Vec::new(),
        record: HookRecord::default(),
    }
}

fn status(
    agent: RowAgent,
    dir: Option<PathBuf>,
    file: Option<PathBuf>,
    state: RowState,
) -> StatusRow {
    StatusRow {
        agent,
        profile: (agent == RowAgent::ClaudeCode)
            .then(|| dir.as_deref().map(hooks::profile_name))
            .flatten(),
        dir,
        file,
        state,
        notes: Vec::new(),
        on_at: None,
    }
}

impl World {
    fn claude_row(&mut self, folder: &str, state: RowState) -> PathBuf {
        let dir = self.user.join(folder);
        fs::create_dir_all(dir.join("projects")).unwrap();
        self.rows.push(status(
            RowAgent::ClaudeCode,
            Some(dir.clone()),
            Some(dir.join("settings.json")),
            state,
        ));
        dir
    }

    fn codex_row(&mut self, state: RowState) -> PathBuf {
        let dir = self.user.join(".codex");
        fs::create_dir_all(dir.join("sessions")).unwrap();
        self.rows.push(status(
            RowAgent::Codex,
            Some(dir.clone()),
            Some(dir.join("hooks.json")),
            state,
        ));
        dir
    }

    fn agent_row(&mut self, agent: RowAgent, state: RowState) {
        self.rows.push(status(agent, None, None, state));
    }

    fn on(&mut self, agent: RowAgent, when: OffsetDateTime) {
        self.rows
            .iter_mut()
            .find(|r| r.agent == agent)
            .unwrap()
            .on_at = Some(when);
    }

    fn session(&mut self, id: &str, tool: Tool, path: &Path, ts: OffsetDateTime) {
        let turn = |ordinal: u32, role: Role, ts: OffsetDateTime| Turn {
            ordinal,
            role,
            ts,
            tool_name: None,
            text: crate::redact::redact("a synthetic turn"),
        };
        let source = SessionSource {
            id,
            tool,
            transcript_path: path,
            file_hash: id,
        };
        self.index
            .replace_session(
                &source,
                &[
                    turn(0, Role::User, ts),
                    turn(1, Role::Assistant, ts + Duration::minutes(1)),
                ],
            )
            .unwrap();
    }

    fn claude(&mut self, id: &str, dir: &Path, ts: OffsetDateTime) {
        let path = dir.join(format!("projects/p/{id}.jsonl"));
        self.session(id, Tool::ClaudeCode, &path, ts);
    }

    fn codex(&mut self, name: &str, source: Option<&str>, ts: OffsetDateTime) -> String {
        let dir = self.user.join(".codex");
        let path = dir.join(format!("sessions/rollout-{name}.jsonl"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let source = source.map_or(String::new(), |s| format!(",\"source\":{s}"));
        fs::write(
            &path,
            format!(
                "{{\"timestamp\":\"2026-12-01T08:00:00.000Z\",\"type\":\"session_meta\",\"payload\":{{\"id\":\"{name}\",\"cwd\":\"/work/app\"{source}}}}}\n"
            ),
        )
        .unwrap();
        let id = format!("codex-{name}");
        self.session(&id, Tool::Codex, &path, ts);
        id
    }

    fn folder_scope(&mut self, id: &str, folder: &Path) {
        self.index
            .put_scope(
                id,
                &StoredScope {
                    kind: "folder".to_owned(),
                    key: Some(folder.to_string_lossy().into_owned()),
                    folder: Some(folder.to_path_buf()),
                    root: None,
                    resolved_at: at(NOW),
                },
            )
            .unwrap();
    }

    fn append(&self, run: &HookRun) {
        hook_log::append(&self.home, run, true);
    }

    fn start(&self, agent: &str, session: &str, when: OffsetDateTime, outcome: Ran) -> HookRun {
        let mut run = HookRun::new(when, agent, session, Event::Start);
        run.outcome = outcome;
        run.source = Some("startup".to_owned());
        run.ms = 10;
        run
    }

    fn deliver(&self, agent: &str, id: &str, ts: OffsetDateTime) {
        self.append(&self.start(agent, id, ts + Duration::minutes(1), Ran::Delivered));
    }

    fn open_window(&self, hours: i64) {
        self.append(&self.start("claude-code", "opened", ago(hours), Ran::Empty));
    }

    fn context_at(&self, now: OffsetDateTime) -> Context {
        crate::rollup::refresh(&self.home, None, &self.index).unwrap();
        let rollup = Rollup::open(&self.home).unwrap().unwrap();
        context(
            &rollup,
            &self.index,
            &self.home,
            &self.dirs,
            &self.rows,
            &self.record,
            &self.cfg,
            Duration::days(14),
            now,
        )
    }

    fn report_at(&self, now: OffsetDateTime) -> Coverage {
        crate::rollup::refresh(&self.home, None, &self.index).unwrap();
        let rollup = Rollup::open(&self.home).unwrap().unwrap();
        report(
            &rollup,
            &self.index,
            &self.home,
            &self.dirs,
            &self.rows,
            &self.record,
            &self.cfg,
            Duration::days(14),
            now,
        )
    }

    fn report(&self) -> Coverage {
        self.report_at(at(NOW))
    }
}

fn miss<'a>(cov: &'a Coverage, id: &str) -> &'a Miss {
    cov.misses
        .iter()
        .find(|m| m.session == id)
        .unwrap_or_else(|| panic!("no miss for {id}: {:#?}", cov.misses))
}

fn record_on(
    agent: &str,
    file: Option<PathBuf>,
    state: RecordState,
    when: OffsetDateTime,
) -> RecordRow {
    RecordRow {
        agent: agent.to_owned(),
        profile: None,
        file,
        state,
        by: None,
        at: when,
        extra: Default::default(),
    }
}

#[test]
fn a_session_whose_only_turn_is_in_the_current_bucket_is_in_the_report() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(24);
    let now = at("2026-12-08T12:07:00Z");
    w.claude("fresh", &dir, at("2026-12-08T12:03:00Z"));
    let cov = w.report_at(now);
    assert_eq!(cov.eligible, 1);
    assert_eq!(miss(&cov, "fresh").reason, Reason::NoHookRun);
}

#[test]
fn ten_sessions_with_one_missing_run_plus_subagents_and_an_automated_one() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.codex_row(RowState::Installed);
    w.open_window(days(10));
    for i in 0..10 {
        let id = format!("s{i}");
        let ts = ago(days(1) + i);
        w.claude(&id, &dir, ts);
        if i != 3 {
            w.deliver("claude-code", &id, ts);
        }
    }
    w.codex("sub-a", Some(r#"{"subagent":"review"}"#), ago(30));
    w.codex(
        "sub-b",
        Some(r#"{"subagent":{"thread_spawn":{"parent_thread_id":"p"}}}"#),
        ago(31),
    );
    w.codex("exec", Some(r#""exec""#), ago(32));
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (10, 9));
    assert_eq!(cov.rate, Some(0.9));
    assert_eq!(cov.share().percent(), Some(90));
    assert_eq!((cov.automated.eligible, cov.automated.covered), (1, 0));
    assert_eq!(cov.misses.len(), 1);
    assert_eq!(miss(&cov, "s3").reason, Reason::NoHookRun);
    assert_eq!(cov.by_agent.len(), 1);
    assert_eq!(cov.by_agent[0].name, "claude-code");
}

#[test]
fn the_shown_percentage_is_floored_and_the_target_compares_the_exact_ratio() {
    assert_eq!(Rate::of(1000, 986).percent(), Some(98));
    assert!(Rate::of(1000, 989).below_target());
    assert!(!Rate::of(1000, 990).below_target());
    assert_eq!(Rate::of(0, 0).percent(), None);
    assert_eq!(Rate::of(0, 0).rate, None);
    assert!(!Rate::of(0, 0).below_target());
}

#[test]
fn a_rate_counts_from_twenty_eligible_sessions() {
    let mut cov = Coverage::unmeasured(Duration::days(14), &[], &[]);
    for (eligible, covered, measured, below) in [
        (0, 0, false, false),
        (19, 18, false, false),
        (20, 19, true, true),
        (20, 20, true, false),
        (1000, 989, true, true),
        (1000, 990, true, false),
    ] {
        cov.eligible = eligible;
        cov.covered = covered;
        assert_eq!(cov.measured(), measured, "{covered} of {eligible}");
        assert_eq!(cov.below_target(), below, "{covered} of {eligible}");
    }
}

#[test]
fn the_95th_percentile_is_taken_by_nearest_rank() {
    assert_eq!(p95(Vec::new()), None);
    assert_eq!(p95(vec![7]), Some(7));
    assert_eq!(p95((1..=20).collect()), Some(19));
    assert_eq!(p95((1..=100).rev().collect()), Some(95));
}

#[test]
fn start_runs_in_the_window_give_the_p95() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(5));
    for (i, ms) in (1..=20u64).enumerate() {
        let id = format!("s{i}");
        let ts = ago(days(1) + i as i64);
        w.claude(&id, &dir, ts);
        let mut run = w.start("claude-code", &id, ts, Ran::Delivered);
        run.ms = ms;
        w.append(&run);
    }
    let mut prompt = HookRun::new(ago(3), "claude-code", "s0", Event::Prompt);
    prompt.ms = 9999;
    w.append(&prompt);
    assert_eq!(w.report().p95_start_ms, Some(19));
}

#[test]
fn every_day_of_the_window_is_listed_with_its_counts() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(3));
    for (id, h, delivered) in [
        ("a", days(1), true),
        ("b", days(1) + 1, false),
        ("c", 5, true),
    ] {
        w.claude(id, &dir, ago(h));
        if delivered {
            w.deliver("claude-code", id, ago(h));
        }
    }
    let cov = w.report();
    let total: usize = cov.days.iter().map(|d| d.eligible).sum();
    let covered: usize = cov.days.iter().map(|d| d.covered).sum();
    assert_eq!((total, covered), (3, 2));
    assert!(cov.days.len() >= 4);
    assert!(cov.days.windows(2).all(|p| p[0].date < p[1].date));
    let local = |t: OffsetDateTime| t.to_offset(crate::usage::local_offset_at(t)).date();
    let day = cov.days.iter().find(|d| d.date == local(ago(5))).unwrap();
    assert!(day.eligible >= 1);
}

#[test]
fn with_no_log_line_and_no_install_time_the_window_has_not_opened() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.claude("old", &dir, ago(days(2)));
    fs::create_dir_all(w.home.join("logs")).unwrap();
    fs::write(
        hook_log::legacy_path(&w.home),
        r#"{"at":"2026-12-01T09:00:00Z","session":"p1","agent":"plugin","event":"start","rules":[],"notes":[],"bytes":10}"#,
    )
    .unwrap();
    let cov = w.report();
    assert_eq!(cov.window_start, None);
    assert_eq!(cov.rate, None);
    assert_eq!((cov.eligible, cov.covered), (0, 0));
    assert!(cov.days.is_empty());
    assert!(cov.misses.is_empty());
    assert!(cov.unmatched_profiles.is_empty());
}

#[test]
fn a_hooked_profile_no_root_covers_still_opens_hooked_not_read_before_the_window_opens() {
    let mut w = world();
    w.claude_row(".claude", RowState::Installed);
    w.cfg.transcript_roots.clear();
    let cov = w.report();
    assert_eq!(cov.window_start, None);
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::HookedNotRead);
    assert_eq!(cov.open[0].command, None);
    assert_eq!(cov.open[0].reason, None);
}

#[test]
fn a_hook_that_never_ran_still_opens_the_window_from_its_on_time() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.on(RowAgent::ClaudeCode, ago(days(3)));
    w.record.rows.push(record_on(
        "claude-code",
        Some(dir.join("settings.json")),
        RecordState::On,
        ago(days(3)),
    ));
    w.claude("after", &dir, ago(days(1)));
    w.claude("before", &dir, ago(days(5)));
    let cov = w.report();
    assert_eq!(cov.window_start, Some(ago(days(3))));
    assert_eq!(cov.eligible, 1);
    assert_eq!(miss(&cov, "after").reason, Reason::NoHookRun);
}

#[test]
fn sessions_from_before_the_first_log_line_are_outside_the_window() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("old", &dir, ago(days(6)));
    w.claude("new", &dir, ago(days(1)));
    w.deliver("claude-code", "new", ago(days(1)));
    let cov = w.report();
    assert_eq!(cov.eligible, 1);
    assert_eq!(cov.covered, 1);
    let ctx = w.context_at(at(NOW));
    let old = ctx.sessions.iter().find(|s| s.id == "old");
    assert!(old.is_none());
    let rollup = Rollup::open(&w.home).unwrap().unwrap();
    let facts = rollup.session("old").unwrap().unwrap();
    assert_eq!(classify(&ctx, &facts).outcome, Outcome::BeforeWindow);
}

#[test]
fn a_session_whose_only_line_is_an_error_is_a_miss() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("e", &dir, ago(5));
    let mut run = w.start("claude-code", "e", ago(5), Ran::Error);
    run.why = Some(Why::Budget);
    w.append(&run);
    let cov = w.report();
    let m = miss(&cov, "e");
    assert_eq!(m.reason, Reason::HookError);
    assert_eq!(m.why.as_deref(), Some("budget"));
    assert_eq!(m.source.as_deref(), Some("startup"));
}

#[test]
fn a_later_compact_that_failed_makes_a_delivered_session_a_miss() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("c", &dir, ago(5));
    w.append(&w.start("claude-code", "c", ago(5), Ran::Delivered));
    let mut failed = w.start("claude-code", "c", ago(4), Ran::Error);
    failed.source = Some("compact".to_owned());
    failed.why = Some(Why::Budget);
    w.append(&failed);
    let cov = w.report();
    let m = miss(&cov, "c");
    assert_eq!(m.reason, Reason::HookError);
    assert_eq!(m.source.as_deref(), Some("compact"));
    assert_eq!(m.why.as_deref(), Some("budget"));
}

#[test]
fn a_plugin_error_beside_a_full_start_that_delivered_is_covered() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("p", &dir, ago(5));
    let mut failed = w.start("claude-code", "p", ago(5), Ran::Error);
    failed.why = Some(Why::Timeout);
    w.append(&failed);
    w.append(&w.start(
        "claude-code",
        "p",
        ago(5) + Duration::seconds(1),
        Ran::Delivered,
    ));
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (1, 1));
    w.claude("q", &dir, ago(6));
    let mut failed = w.start("claude-code", "q", ago(6), Ran::Error);
    failed.source = Some("resume".to_owned());
    w.append(&failed);
    w.append(&w.start("claude-code", "q", ago(6), Ran::Delivered));
    assert_eq!(miss(&w.report(), "q").reason, Reason::HookError);
}

#[test]
fn an_empty_start_covers_and_the_other_reasons_follow_the_lines() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    let cases: [(&str, Ran, Option<Why>, Option<Reason>); 6] = [
        ("empty", Ran::Empty, None, None),
        (
            "noconf",
            Ran::Skipped,
            Some(Why::NoConfig),
            Some(Reason::NotConfigured),
        ),
        (
            "else",
            Ran::Skipped,
            Some(Why::HookedElsewhere),
            Some(Reason::NoHookRun),
        ),
        (
            "claimed",
            Ran::Skipped,
            Some(Why::Claimed),
            Some(Reason::ClaimedNotDelivered),
        ),
        ("old", Ran::EngineTooOld, None, Some(Reason::EngineTooOld)),
        ("none", Ran::Delivered, None, None),
    ];
    for (i, (id, outcome, why, _)) in cases.iter().enumerate() {
        let ts = ago(10 + i as i64);
        w.claude(id, &dir, ts);
        if *id != "none" {
            let mut run = w.start("claude-code", id, ts, outcome.clone());
            run.why = why.clone();
            w.append(&run);
        }
    }
    fs::write(
        w.home.join("format.json"),
        r#"{"format":2,"engine":"1.4.0"}"#,
    )
    .unwrap();
    let cov = w.report();
    for (id, _, _, want) in &cases {
        match want {
            Some(reason) => assert_eq!(miss(&cov, id).reason, *reason, "{id}"),
            None if *id == "none" => {
                assert_eq!(miss(&cov, id).reason, Reason::NoHookRun, "{id}")
            }
            None => assert!(cov.misses.iter().all(|m| m.session != *id), "{id}"),
        }
    }
    let ctx = w.context_at(at(NOW));
    let row = ctx.rows.iter().find(|r| r.state.is_some()).unwrap();
    let (fix, command) = Reason::EngineTooOld.fix(&ctx, row, None);
    assert_eq!(fix, "update cyber: this home needs version 1.4.0 or later");
    assert_eq!(command, None);
}

#[test]
fn a_rules_only_start_in_a_served_folder_is_a_miss_and_elsewhere_it_covers() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::RulesOnly);
    let workspace = w.base.join("ws");
    fs::create_dir_all(workspace.join("api")).unwrap();
    w.cfg.workspace = Some(workspace.clone());
    w.open_window(days(2));
    let elsewhere = w.base.join("elsewhere");
    for (id, folder) in [("served", workspace.join("api")), ("person", elsewhere)] {
        w.claude(id, &dir, ago(5));
        w.folder_scope(id, &folder);
        let mut run = w.start("claude-code", id, ago(5), Ran::Delivered);
        run.event = Event::RulesOnly;
        w.append(&run);
    }
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (2, 1));
    assert_eq!(miss(&cov, "served").reason, Reason::RulesOnly);
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::HookMissing);
    assert_eq!(
        cov.open[0].sentence,
        "default profile: rules only, 1 session without the workspace's memory"
    );
    assert_eq!(
        cov.open[0].command.as_deref(),
        Some(&["hooks", "install", "--agent", "claude-code"].map(String::from)[..])
    );
}

#[test]
fn a_rules_only_row_whose_sessions_are_all_covered_opens_no_gap() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::RulesOnly);
    w.open_window(days(2));
    w.claude("person", &dir, ago(5));
    w.folder_scope("person", &w.base.join("elsewhere"));
    let mut run = w.start("claude-code", "person", ago(5), Ran::Delivered);
    run.event = Event::RulesOnly;
    w.append(&run);
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (1, 1));
    assert!(cov.open.is_empty());
}

#[test]
fn the_plugins_start_covers_and_a_plugin_row_opens_no_gap() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Plugin);
    let workspace = w.base.join("ws");
    fs::create_dir_all(&workspace).unwrap();
    w.cfg.workspace = Some(workspace.clone());
    w.open_window(days(2));
    w.claude("plug", &dir, ago(5));
    w.folder_scope("plug", &workspace);
    w.deliver("claude-code", "plug", ago(5));
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (1, 1));
    assert!(cov.open.is_empty());
    w.claude("m1", &dir, ago(4));
    w.claude("m2", &dir, ago(3));
    let cov = w.report();
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::MissedSinceInstall);
    assert!(!cov.open[0].sentence.contains("without memory"));
}

#[test]
fn sessions_excluded_by_the_person_are_neither_covered_nor_misses() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.on(RowAgent::ClaudeCode, ago(days(3)));
    w.open_window(days(2));
    for i in 0..3 {
        let id = format!("x{i}");
        w.claude(&id, &dir, ago(10 + i));
        let mut run = w.start("claude-code", &id, ago(10 + i), Ran::Skipped);
        run.why = Some(Why::Excluded);
        w.append(&run);
    }
    w.claude("back", &dir, ago(20));
    let mut run = w.start("claude-code", "back", ago(20), Ran::Skipped);
    run.why = Some(Why::Excluded);
    w.append(&run);
    w.append(&w.start("claude-code", "back", ago(19), Ran::Delivered));
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (1, 1));
    assert!(cov.misses.is_empty());
    assert!(cov.open.is_empty());
    assert_eq!(cov.rows[0].eligible, Some(1));
}

#[test]
fn a_covered_row_reports_its_last_delivery() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("a", &dir, ago(30));
    w.deliver("claude-code", "a", ago(30));
    w.claude("b", &dir, ago(5));
    w.deliver("claude-code", "b", ago(5));
    let cov = w.report();
    assert_eq!(
        cov.rows[0].last_covered,
        Some(ago(5) + Duration::minutes(1))
    );
    assert_eq!(
        (cov.rows[0].eligible, cov.rows[0].covered),
        (Some(2), Some(2))
    );
}

#[test]
fn hooks_off_and_no_hook_installed_come_first() {
    let mut w = world();
    let off = w.claude_row(".claude-off", RowState::Off);
    let none = w.claude_row(".claude-none", RowState::Missing);
    let early = w.claude_row(".claude-early", RowState::Installed);
    w.rows[2].on_at = Some(ago(days(1)));
    w.open_window(days(3));
    w.claude("off", &off, ago(5));
    w.claude("none", &none, ago(5));
    w.claude("early", &early, ago(days(2)));
    for (id, hours) in [("off", 5), ("none", 5), ("early", days(2))] {
        let mut run = w.start("claude-code", id, ago(hours), Ran::Error);
        run.why = Some(Why::Budget);
        w.append(&run);
    }
    let cov = w.report();
    assert_eq!(miss(&cov, "off").reason, Reason::HooksOff);
    assert_eq!(miss(&cov, "none").reason, Reason::NoHookInstalled);
    assert_eq!(miss(&cov, "early").reason, Reason::NoHookInstalled);
    let off_key = format!("claude-code:{}", off.display());
    assert!(cov.open.iter().all(|g| g.row != off_key));
}

#[test]
fn misses_before_the_install_keep_their_reason_and_open_no_gap_after_it() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.on(RowAgent::ClaudeCode, ago(days(2)));
    w.open_window(days(5));
    w.claude("b1", &dir, ago(days(4)));
    w.claude("b2", &dir, ago(days(3)));
    let cov = w.report();
    assert_eq!(miss(&cov, "b1").reason, Reason::NoHookInstalled);
    assert_eq!(miss(&cov, "b2").reason, Reason::NoHookInstalled);
    assert!(cov.open.is_empty());
    w.claude("a1", &dir, ago(days(1)));
    w.claude("a2", &dir, ago(5));
    let cov = w.report();
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::MissedSinceInstall);
    assert_eq!(cov.open[0].reason, Some(Reason::NoHookRun));
    assert_eq!(
        cov.open[0].sentence,
        "default profile: 4 sessions missed, no hook run"
    );
    assert_eq!(
        cov.open[0].menu,
        "default profile: sessions miss their memory"
    );
}

#[test]
fn one_missed_session_does_not_raise_a_gap() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(3));
    w.claude("ok", &dir, ago(10));
    w.deliver("claude-code", "ok", ago(10));
    w.claude("bad", &dir, ago(5));
    assert!(w.report().open.is_empty());
}

#[test]
fn sessions_that_keep_missing_open_a_gap_a_run_of_covered_ones_closes() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(5));
    for i in 0..10 {
        let id = format!("s{i}");
        let ts = ago(days(2) - i);
        w.claude(&id, &dir, ts);
        if i % 2 == 0 {
            w.append(&w.start("claude-code", &id, ts, Ran::Delivered));
        } else {
            let mut run = w.start("claude-code", &id, ts, Ran::Error);
            run.why = Some(Why::Timeout);
            w.append(&run);
        }
    }
    w.claude("newest", &dir, ago(1));
    w.deliver("claude-code", "newest", ago(1));
    let cov = w.report();
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::KeepMissing);
    assert_eq!(cov.open[0].reason, Some(Reason::HookError));
    assert!(cov.open[0].fix.contains("timeout"));
    for i in 0..8 {
        let id = format!("later{i}");
        let ts = ago(i);
        w.claude(&id, &dir, ts);
        w.deliver("claude-code", &id, ts);
    }
    assert!(w.report().open.is_empty());
}

#[test]
fn a_missing_hook_opens_a_gap_and_installing_closes_it_with_the_rate_unchanged() {
    let mut w = world();
    let dir = w.claude_row(".claude-client", RowState::Missing);
    w.open_window(days(3));
    for i in 0..3 {
        w.claude(&format!("s{i}"), &dir, ago(10 + i));
    }
    let before = w.report();
    assert_eq!(before.open.len(), 1);
    let gap = &before.open[0];
    assert_eq!(gap.kind, OpenKind::HookMissing);
    assert_eq!(
        gap.sentence,
        "client profile: no hook, 3 sessions without memory"
    );
    assert_eq!(gap.menu, "client profile: sessions start without memory");
    assert_eq!(gap.fix, "run cyber hooks install --agent claude-code");
    assert_eq!(
        gap.command.as_deref(),
        Some(&["hooks", "install", "--agent", "claude-code"].map(String::from)[..])
    );
    assert_eq!(gap.row, format!("claude-code:{}", dir.display()));
    assert_eq!(gap.reason, None);
    w.rows[0].state = RowState::Installed;
    w.rows[0].on_at = Some(ago(1));
    let after = w.report();
    assert!(after.open.is_empty());
    assert_eq!(after.rate, before.rate);
    assert_eq!((after.eligible, after.covered), (3, 0));
}

#[test]
fn a_session_free_gap_equals_the_fallback_and_a_never_hooked_row_with_no_sessions_opens_none() {
    let mut w = world();
    w.claude_row(".claude-broken", RowState::Broken);
    w.claude_row(".claude-gone", RowState::Missing);
    w.rows[1].on_at = Some(ago(days(2)));
    w.claude_row(".claude-never", RowState::Missing);
    w.codex_row(RowState::Installed);
    w.cfg.transcript_roots.clear();
    w.open_window(days(2));
    let folder = w.user.join("work/claude");
    w.claude("f1", &folder, ago(5));
    w.claude("f2", &folder, ago(4));
    let cov = w.report();
    let fallback = hooks::fallback_gaps(&w.rows, &w.cfg, &w.dirs);
    assert_eq!(fallback.len(), 3);
    let keys: Vec<String> = w.rows.iter().map(hooks::row_key).collect();
    let session_free: Vec<&Open> = cov.open.iter().filter(|g| keys.contains(&g.row)).collect();
    assert_eq!(session_free.len(), 3);
    for (open, fb) in session_free.iter().zip(&fallback) {
        assert_eq!(open.agent, fb.agent);
        assert_eq!(open.dir, fb.dir);
        assert_eq!(open.row, fb.row);
        assert_eq!(open.sentence, fb.sentence);
        assert_eq!(open.menu, fb.menu);
        assert_eq!(open.fix, fb.fix);
        assert_eq!(open.command, fb.command);
    }
    assert_eq!(
        session_free[0].sentence,
        "broken profile: the hook's cyber is gone"
    );
    assert_eq!(session_free[1].sentence, "gone profile: no hook");
    assert_eq!(session_free[2].kind, OpenKind::HookedNotRead);
    assert!(cov.open.iter().all(|g| !g.row.contains("never")));
    let extra: Vec<&Open> = cov.open.iter().filter(|g| !keys.contains(&g.row)).collect();
    assert_eq!(extra.len(), 1);
    assert_eq!(extra[0].kind, OpenKind::HookMissing);
    assert_eq!(extra[0].command, None);
    assert!(fallback.iter().all(|fb| fb.row != extra[0].row));
}

#[test]
fn a_broken_row_counts_its_sessions_in_its_sentence() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Broken);
    w.open_window(days(2));
    w.claude("a", &dir, ago(5));
    w.claude("b", &dir, ago(4));
    let cov = w.report();
    assert_eq!(cov.open.len(), 1);
    assert_eq!(
        cov.open[0].sentence,
        "default profile: the hook's cyber is gone, 2 sessions without memory"
    );
    assert_eq!(
        cov.open[0].menu,
        "default profile: hook points at a missing cyber"
    );
}

#[test]
fn a_hooked_row_in_an_uncovered_folder_opens_hooked_not_read_with_no_session_floor() {
    let mut w = world();
    w.claude_row(".claude", RowState::Installed);
    w.cfg.transcript_roots.clear();
    w.open_window(days(2));
    let cov = w.report();
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::HookedNotRead);
    assert_eq!(
        cov.open[0].sentence,
        "default profile: hooked, but its sessions aren't read"
    );
    assert!(cov.open[0]
        .fix
        .starts_with("add ~/.claude/projects to transcript_roots"));
    assert_eq!(cov.open[0].command, None);
}

#[test]
fn excluded_and_not_a_profile_rows_never_open_a_gap() {
    let mut w = world();
    let a = w.claude_row(".claude-a", RowState::Excluded);
    w.claude_row(".claude-b", RowState::NotAProfile);
    w.cfg.transcript_roots.clear();
    w.open_window(days(2));
    w.claude("x", &a, ago(5));
    w.claude("y", &a, ago(4));
    assert!(w.report().open.is_empty());
}

#[test]
fn cursor_is_outside_the_target_with_null_counts_and_no_gap() {
    let mut w = world();
    w.agent_row(RowAgent::Cursor, RowState::Broken);
    w.rows[0].on_at = Some(ago(days(2)));
    w.open_window(days(3));
    let cursor_dir = w.user.join(".cursor/projects/p");
    for name in ["match", "other"] {
        let ts = ago(10);
        let id = format!("cursor-{name}");
        w.session(
            &id,
            Tool::Cursor,
            &cursor_dir.join(format!("{name}.jsonl")),
            ts,
        );
    }
    for id in ["cursor-match", "cursor-gone"] {
        w.append(&w.start("cursor", id, ago(10), Ran::Delivered));
    }
    let cov = w.report();
    assert_eq!(cov.eligible, 0);
    assert_eq!(cov.rows.len(), 1);
    assert_eq!(cov.rows[0].eligible, None);
    assert_eq!(cov.rows[0].covered, None);
    assert!(cov.open.is_empty());
    let cursor = cov
        .outside_target
        .iter()
        .find(|o| o.agent == "cursor")
        .unwrap();
    assert_eq!(cursor.sessions, 2);
    assert_eq!(cursor.id_match, Some(0.5));
}

#[test]
fn muse_and_command_code_are_counted_outside_the_target() {
    let mut w = world();
    w.open_window(days(3));
    w.session("muse-1", Tool::Muse, &w.base.join("m/1.jsonl"), ago(5));
    w.session("cc-1", Tool::CommandCode, &w.base.join("c/1.jsonl"), ago(5));
    let cov = w.report();
    let counted: Vec<(&str, usize)> = cov
        .outside_target
        .iter()
        .map(|o| (o.agent.as_str(), o.sessions))
        .collect();
    assert_eq!(counted, [("muse", 1), ("command-code", 1)]);
    assert!(cov.rows.is_empty());
}

#[test]
fn a_profile_hooked_but_not_ingested_and_one_ingested_but_not_hooked_are_named() {
    let mut w = world();
    w.claude_row(".claude-work", RowState::Installed);
    let client = w.claude_row(".claude-client", RowState::Missing);
    w.open_window(days(3));
    w.claude("c1", &client, ago(5));
    w.claude("c2", &client, ago(4));
    let cov = w.report();
    assert_eq!(
        cov.unmatched_profiles,
        [
            Unmatched {
                profile: "client".to_owned(),
                hooked: false,
                indexed: 2
            },
            Unmatched {
                profile: "work".to_owned(),
                hooked: true,
                indexed: 0
            },
        ]
    );
}

#[test]
fn a_profile_folder_only_sessions_name_is_a_row_checked_like_the_others() {
    let mut w = world();
    w.open_window(days(2));
    let folder = w.user.join("work/claude");
    w.claude("a", &folder, ago(5));
    w.claude("b", &folder, ago(4));
    let cov = w.report();
    assert_eq!(cov.rows.len(), 1);
    let row = &cov.rows[0];
    assert_eq!(row.profile.as_deref(), Some("claude"));
    assert_eq!(row.state, Some(RowState::Missing));
    assert_eq!(row.file, Some(folder.join("settings.json")));
    assert!(!row.installable);
    assert_eq!(cov.open.len(), 1);
    let gap = &cov.open[0];
    assert_eq!(gap.kind, OpenKind::HookMissing);
    assert_eq!(gap.command, None);
    assert_eq!(
        gap.sentence,
        "claude profile: no hook, 2 sessions without memory"
    );
    assert_eq!(
        gap.fix,
        "run cyber hooks install --agent claude-code from a shell where CLAUDE_CONFIG_DIR is ~/work/claude"
    );
    let ctx = w.context_at(at(NOW));
    let (text, command) = Reason::NoHookInstalled.fix(&ctx, &ctx.rows[0], None);
    assert_eq!(text, gap.fix);
    assert_eq!(command, None);
}

#[test]
fn two_folders_of_one_name_are_two_rows_with_two_keys_and_their_sentences_carry_the_folder() {
    let mut w = world();
    w.open_window(days(2));
    let a = w.user.join("a/claude");
    let b = w.user.join("b/claude");
    for (id, dir) in [("a1", &a), ("a2", &a), ("b1", &b), ("b2", &b)] {
        w.claude(id, dir, ago(5));
    }
    let cov = w.report();
    assert_eq!(cov.rows.len(), 2);
    assert_ne!(cov.rows[0].key(), cov.rows[1].key());
    assert_eq!(cov.open.len(), 2);
    assert_ne!(cov.open[0].row, cov.open[1].row);
    assert!(cov.open[0]
        .sentence
        .starts_with("claude profile (~/a/claude): no hook"));
    assert!(cov.open[1]
        .sentence
        .starts_with("claude profile (~/b/claude): no hook"));
    assert_eq!(cov.by_profile.len(), 2);
}

#[test]
fn a_transcript_outside_any_projects_folder_counts_under_the_unknown_profile() {
    let mut w = world();
    let known = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("known", &known, ago(9));
    w.deliver("claude-code", "known", ago(9));
    let path = w.base.join("custom/roots/one.jsonl");
    w.session("odd", Tool::ClaudeCode, &path, ago(5));
    w.session(
        "odd-ok",
        Tool::ClaudeCode,
        &w.base.join("custom/roots/two.jsonl"),
        ago(4),
    );
    w.deliver("claude-code", "odd-ok", ago(4));
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (3, 2));
    let unknown = cov.rows.iter().find(|r| r.state.is_none()).unwrap();
    assert_eq!(unknown.profile, None);
    assert_eq!(unknown.dir, None);
    assert_eq!(unknown.file, None);
    assert_eq!((unknown.eligible, unknown.covered), (Some(2), Some(1)));
    assert!(cov.open.is_empty());
    let m = miss(&cov, "odd");
    assert_eq!(m.reason, Reason::NoHookRun);
    let ctx = w.context_at(at(NOW));
    let row = ctx.rows.iter().find(|r| r.state.is_none()).unwrap();
    let (text, command) = m.reason.fix(&ctx, row, None);
    assert!(text.starts_with("cyber can't tell which profile ran this session"));
    assert_eq!(command, None);
}

#[test]
fn an_unknown_profile_session_takes_the_profile_its_own_line_names_when_one_row_has_it() {
    let mut w = world();
    let work = w.claude_row(".claude-work", RowState::Installed);
    w.open_window(days(2));
    let path = w.base.join("custom/one.jsonl");
    w.session("named", Tool::ClaudeCode, &path, ago(5));
    let mut run = w.start("claude-code", "named", ago(5), Ran::Skipped);
    run.why = Some(Why::HookedElsewhere);
    run.profile = Some("work".to_owned());
    w.append(&run);
    w.session(
        "two",
        Tool::ClaudeCode,
        &w.base.join("custom/two.jsonl"),
        ago(4),
    );
    let mut run = w.start("claude-code", "two", ago(4), Ran::Skipped);
    run.why = Some(Why::HookedElsewhere);
    run.profile = Some("work".to_owned());
    w.append(&run);
    let cov = w.report();
    let work_row = cov
        .rows
        .iter()
        .find(|r| r.dir.as_deref() == Some(work.as_path()))
        .unwrap();
    assert_eq!(work_row.eligible, Some(2));
    w.claude_row(".claude-other/work", RowState::Installed);
    w.rows.last_mut().unwrap().profile = Some("work".to_owned());
    let cov = w.report();
    let unknown = cov.rows.iter().find(|r| r.state.is_none()).unwrap();
    assert_eq!(unknown.eligible, Some(2));
}

#[test]
fn a_codex_session_joins_the_row_holding_its_transcript_and_else_an_unknown_codex_row() {
    let mut w = world();
    w.codex_row(RowState::Installed);
    w.open_window(days(2));
    let id = w.codex("in", Some(r#""cli""#), ago(5));
    w.deliver("codex", &id, ago(5));
    w.session(
        "codex-far",
        Tool::Codex,
        &w.base.join("relocated/sessions/rollout-far.jsonl"),
        ago(4),
    );
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (2, 1));
    let unknown = cov
        .rows
        .iter()
        .find(|r| r.agent == RowAgent::Codex && r.state.is_none())
        .unwrap();
    assert_eq!(unknown.dir, None);
    assert_eq!((unknown.eligible, unknown.covered), (Some(1), Some(0)));
    assert_eq!(miss(&cov, "codex-far").reason, Reason::NoHookRun);
    assert!(cov.open.is_empty());
    let ctx = w.context_at(at(NOW));
    let row = ctx.rows.iter().find(|r| r.state.is_none()).unwrap();
    assert!(Reason::NoHookRun
        .fix(&ctx, row, None)
        .0
        .starts_with("cyber can't tell which Codex home"));
}

#[test]
fn the_listed_misses_are_the_ten_newest_with_their_client() {
    let mut w = world();
    w.codex_row(RowState::Installed);
    w.open_window(days(3));
    for i in 0..12 {
        w.codex(&format!("m{i}"), Some(r#""vscode""#), ago(5 + i));
    }
    let cov = w.report();
    assert_eq!(cov.eligible, 12);
    assert_eq!(cov.misses.len(), 10);
    assert_eq!(cov.misses[0].session, "codex-m0");
    assert_eq!(cov.misses[9].session, "codex-m9");
    assert!(cov
        .misses
        .iter()
        .all(|m| m.client.as_deref() == Some("vscode")));
    assert!(cov.misses.iter().all(|m| m.agent == RowAgent::Codex));
    assert!(cov
        .misses
        .iter()
        .all(|m| m.session != "codex-m10" && m.session != "codex-m11"));
}

#[test]
fn an_opencode_row_comes_from_sessions_alone() {
    let mut w = world();
    w.open_window(days(3));
    let dir = w.user.join(".local/share/opencode");
    w.session("opencode-a", Tool::OpenCode, &dir.join("a.json"), ago(10));
    w.session("opencode-b", Tool::OpenCode, &dir.join("b.json"), ago(9));
    let cov = w.report();
    assert_eq!(cov.rows.len(), 1);
    assert_eq!(cov.rows[0].agent, RowAgent::OpenCode);
    assert_eq!(cov.rows[0].state, Some(RowState::NoPluginHook));
    assert_eq!(cov.rows[0].file, None);
    assert_eq!(miss(&cov, "opencode-a").reason, Reason::PluginNotUpdated);
    assert_eq!(cov.open.len(), 1);
    let gap = &cov.open[0];
    assert_eq!(gap.kind, OpenKind::MissedSinceInstall);
    assert_eq!(gap.reason, Some(Reason::PluginNotUpdated));
    assert_eq!(
        gap.sentence,
        "opencode: 2 sessions missed, the plugin doesn't call cyber"
    );
    assert_eq!(
        gap.fix,
        "install or update the cyber plugin for opencode, or update cyber if the plugin is current"
    );
    assert_eq!(gap.command, None);
}

#[test]
fn notes_are_empty_for_a_status_row_and_null_for_the_rows_it_has_none_for() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(3));
    w.claude("c", &dir, ago(10));
    w.session(
        "opencode-a",
        Tool::OpenCode,
        &w.user.join(".local/share/opencode/a.json"),
        ago(9),
    );
    w.session(
        "unknown",
        Tool::ClaudeCode,
        &w.user.join("custom/u.jsonl"),
        ago(8),
    );
    let cov = w.report();
    let notes = |agent: RowAgent, profile: Option<&str>| {
        let row = cov
            .rows
            .iter()
            .find(|r| r.agent == agent && r.profile.as_deref() == profile)
            .unwrap();
        serde_json::to_value(row).unwrap()["notes"].clone()
    };
    assert_eq!(
        notes(RowAgent::ClaudeCode, Some("default")),
        serde_json::json!([])
    );
    assert!(notes(RowAgent::OpenCode, None).is_null());
    assert!(notes(RowAgent::ClaudeCode, None).is_null());
}

#[test]
fn an_opencode_row_with_start_lines_is_plugin_and_two_misses_still_open_a_gap() {
    let mut w = world();
    w.open_window(days(3));
    let dir = w.user.join(".local/share/opencode");
    w.session("opencode-ok", Tool::OpenCode, &dir.join("ok.json"), ago(20));
    w.append(&w.start("opencode", "opencode-ok", ago(20), Ran::Delivered));
    w.session("opencode-x", Tool::OpenCode, &dir.join("x.json"), ago(10));
    w.session("opencode-y", Tool::OpenCode, &dir.join("y.json"), ago(9));
    let cov = w.report();
    assert_eq!(cov.rows[0].state, Some(RowState::Plugin));
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::MissedSinceInstall);
    assert_eq!(cov.open[0].row, "opencode");
}

#[test]
fn an_opencode_row_recorded_off_shows_hooks_off_and_opens_no_gap() {
    let mut w = world();
    w.agent_row(RowAgent::OpenCode, RowState::Off);
    w.open_window(days(3));
    let dir = w.user.join(".local/share/opencode");
    w.session("opencode-a", Tool::OpenCode, &dir.join("a.json"), ago(10));
    w.session("opencode-b", Tool::OpenCode, &dir.join("b.json"), ago(9));
    let cov = w.report();
    assert_eq!(cov.rows.len(), 1);
    assert_eq!(miss(&cov, "opencode-a").reason, Reason::HooksOff);
    assert!(cov.open.is_empty());
}

#[test]
fn a_dsh_row_in_an_excluded_root_reads_excluded() {
    let mut w = world();
    w.open_window(days(3));
    w.cfg.exclude_roots = vec![w.user.join(".dsh/sessions").to_string_lossy().into_owned()];
    w.session(
        "dsh-a",
        Tool::Dsh,
        &w.user.join(".dsh/sessions/a.jsonl"),
        ago(10),
    );
    let cov = w.report();
    assert_eq!(cov.rows[0].state, Some(RowState::Excluded));
    assert!(cov.open.is_empty());
}

#[test]
fn repositories_come_from_the_stored_scopes() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    let put = |w: &mut World, id: &str, kind: &str, key: Option<&str>, folder: &Path| {
        w.index
            .put_scope(
                id,
                &StoredScope {
                    kind: kind.to_owned(),
                    key: key.map(str::to_owned),
                    folder: Some(folder.to_path_buf()),
                    root: None,
                    resolved_at: at(NOW),
                },
            )
            .unwrap();
    };
    for (i, (id, kind, key, folder)) in [
        (
            "r1",
            "repository-remote",
            Some("github.com/acme/api"),
            "/x/api",
        ),
        (
            "r2",
            "repository-remote",
            Some("github.com/acme/api"),
            "/x/api2",
        ),
        ("n1", "folder", Some("/home/u/notes"), "/home/u/notes"),
        ("p1", "repository-path", Some("/x/site"), "/x/site"),
    ]
    .into_iter()
    .enumerate()
    {
        w.claude(id, &dir, ago(5 + i as i64));
        put(&mut w, id, kind, key, Path::new(folder));
        w.deliver("claude-code", id, ago(5 + i as i64));
    }
    w.claude("u1", &dir, ago(2));
    let cov = w.report();
    let by: Vec<(&str, Option<&str>, bool, usize, usize)> = cov
        .by_repository
        .iter()
        .map(|r| {
            (
                r.name.as_str(),
                r.key.as_deref(),
                r.repository,
                r.rate.eligible,
                r.rate.covered,
            )
        })
        .collect();
    assert_eq!(
        by,
        [
            (
                "github.com/acme/api",
                Some("github.com/acme/api"),
                true,
                2,
                2
            ),
            ("notes", Some("/home/u/notes"), false, 1, 1),
            ("site", Some("/x/site"), true, 1, 1),
            ("unknown", None, false, 1, 0),
        ]
    );
    let json = serde_json::to_value(&cov.by_repository[0]).unwrap();
    assert_eq!(json["repository"], true);
}

#[test]
fn classify_gives_the_same_answer_as_the_report() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("ok", &dir, ago(5));
    w.deliver("claude-code", "ok", ago(5));
    w.claude("bad", &dir, ago(4));
    let cov = w.report();
    let ctx = w.context_at(at(NOW));
    let ok = ctx.sessions.iter().find(|s| s.id == "ok").unwrap();
    let bad = ctx.sessions.iter().find(|s| s.id == "bad").unwrap();
    let done = classify(&ctx, ok);
    assert_eq!(done.outcome, Outcome::Covered);
    assert_eq!(done.lines.len(), 1);
    match classify(&ctx, bad).outcome {
        Outcome::Miss(m) => {
            let listed = miss(&cov, "bad");
            assert_eq!((m.reason, m.started), (listed.reason, listed.started));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_report_holds_every_key_of_the_output() {
    let mut w = world();
    let dir = w.claude_row(".claude-client", RowState::Missing);
    w.open_window(days(2));
    w.claude("a", &dir, ago(5));
    w.claude("b", &dir, ago(4));
    let json = serde_json::to_value(w.report()).unwrap();
    let top = json.as_object().unwrap();
    for key in [
        "window_days",
        "window_start",
        "eligible",
        "covered",
        "rate",
        "by_agent",
        "by_profile",
        "by_repository",
        "automated",
        "outside_target",
        "unmatched_profiles",
        "rows",
        "open",
        "misses",
        "days",
        "p95_start_ms",
    ] {
        assert!(top.contains_key(key), "{key}");
    }
    assert_eq!(top.len(), 16);
    let row = json["rows"][0].as_object().unwrap();
    for key in [
        "agent",
        "profile",
        "dir",
        "file",
        "state",
        "notes",
        "on_at",
        "eligible",
        "covered",
        "last_covered",
    ] {
        assert!(row.contains_key(key), "{key}");
    }
    assert_eq!(row.len(), 10);
    assert_eq!(json["rows"][0]["state"], "missing");
    let open = json["open"][0].as_object().unwrap();
    for key in [
        "agent", "profile", "dir", "row", "kind", "reason", "sentence", "menu", "fix", "command",
    ] {
        assert!(open.contains_key(key), "{key}");
    }
    assert_eq!(json["open"][0]["kind"], "hook-missing");
    assert_eq!(json["open"][0]["command"][2], "--agent");
    let miss = json["misses"][0].as_object().unwrap();
    for key in [
        "session", "agent", "profile", "dir", "client", "folder", "started", "reason", "why",
        "source",
    ] {
        assert!(miss.contains_key(key), "{key}");
    }
    assert_eq!(json["misses"][0]["reason"], "no-hook-installed");
    assert!(json["days"][0]["date"].as_str().unwrap().len() == 10);
    assert_eq!(json["by_agent"][0]["name"], "claude-code");
    assert_eq!(json["by_agent"][0]["eligible"], 2);
    assert_eq!(json["automated"]["rate"], serde_json::Value::Null);
}

#[test]
fn the_report_writes_nothing() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.claude("a", &dir, ago(5));
    w.deliver("claude-code", "a", ago(5));
    crate::rollup::refresh(&w.home, None, &w.index).unwrap();
    let rollup = Rollup::open(&w.home).unwrap().unwrap();
    let snapshot = |home: &Path| {
        let mut files: Vec<(PathBuf, u64, Option<std::time::SystemTime>)> =
            walkdir::WalkDir::new(home)
                .into_iter()
                .flatten()
                .filter(|e| e.file_type().is_file())
                .map(|e| {
                    let meta = e.metadata().unwrap();
                    (e.path().to_path_buf(), meta.len(), meta.modified().ok())
                })
                .collect();
        files.sort();
        files
    };
    let before = snapshot(&w.home);
    let run = || {
        report(
            &rollup,
            &w.index,
            &w.home,
            &w.dirs,
            &w.rows,
            &w.record,
            &w.cfg,
            Duration::days(14),
            at(NOW),
        )
    };
    assert_eq!(run().eligible, 1);
    assert_eq!(snapshot(&w.home), before);
}

#[test]
fn the_logged_name_is_judged_on_the_finished_table_whatever_the_session_order() {
    for a_first in [true, false] {
        let mut w = world();
        let work = w.claude_row(".claude-work", RowState::Installed);
        w.open_window(days(2));
        let (a_at, b_at) = if a_first {
            (ago(10), ago(5))
        } else {
            (ago(5), ago(10))
        };
        w.session("a", Tool::ClaudeCode, &w.base.join("custom/a.jsonl"), a_at);
        let mut run = w.start("claude-code", "a", a_at, Ran::Skipped);
        run.why = Some(Why::HookedElsewhere);
        run.profile = Some("work".to_owned());
        w.append(&run);
        w.claude("b", &w.user.join("x/work"), b_at);
        let cov = w.report();
        let unknown = cov.rows.iter().find(|r| r.state.is_none()).unwrap();
        assert_eq!(unknown.eligible, Some(1), "a first: {a_first}");
        let named = cov
            .rows
            .iter()
            .find(|r| r.dir.as_deref() == Some(work.as_path()))
            .unwrap();
        assert_eq!(named.eligible, Some(0), "a first: {a_first}");
    }
}

#[test]
fn the_first_line_that_names_a_profile_decides_the_join() {
    let mut w = world();
    let work = w.claude_row(".claude-work", RowState::Installed);
    w.open_window(days(2));
    w.session(
        "n",
        Tool::ClaudeCode,
        &w.base.join("custom/n.jsonl"),
        ago(5),
    );
    let mut first = w.start("claude-code", "n", ago(5), Ran::Skipped);
    first.why = Some(Why::HookedElsewhere);
    w.append(&first);
    let mut second = w.start(
        "claude-code",
        "n",
        ago(5) + Duration::seconds(1),
        Ran::Skipped,
    );
    second.why = Some(Why::Claimed);
    second.profile = Some("work".to_owned());
    w.append(&second);
    let cov = w.report();
    assert!(cov.rows.iter().all(|r| r.state.is_some()));
    let named = cov
        .rows
        .iter()
        .find(|r| r.dir.as_deref() == Some(work.as_path()))
        .unwrap();
    assert_eq!(named.eligible, Some(1));
}

#[test]
fn an_automated_run_with_a_scratch_profile_and_a_sub_agent_make_no_row() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    let path = w.base.join("sdk-x/projects/p/sdk1.jsonl");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        "{\"message\":{\"role\":\"user\",\"content\":\"hi\"},\"cwd\":\"/work/app\",\"sessionId\":\"sdk1\",\"entrypoint\":\"sdk-cli\"}\n",
    )
    .unwrap();
    w.session("sdk1", Tool::ClaudeCode, &path, ago(5));
    w.codex("sub", Some(r#"{"subagent":"review"}"#), ago(4));
    w.claude("real", &dir, ago(3));
    w.deliver("claude-code", "real", ago(3));
    let cov = w.report();
    assert_eq!((cov.automated.eligible, cov.automated.covered), (1, 0));
    assert_eq!((cov.eligible, cov.covered), (1, 1));
    assert_eq!(cov.rows.len(), 1);
    assert!(cov.unmatched_profiles.is_empty());
    assert!(cov.misses.is_empty());
}

#[test]
fn a_rules_only_row_opens_hook_missing_only_for_a_rules_only_miss() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::RulesOnly);
    w.rows[0].on_at = Some(ago(days(2)));
    let workspace = w.base.join("ws");
    fs::create_dir_all(workspace.join("api")).unwrap();
    w.cfg.workspace = Some(workspace.clone());
    w.open_window(days(5));
    for i in 0..3 {
        w.claude(&format!("pre{i}"), &dir, ago(days(4) + i));
    }
    for i in 0..3 {
        let id = format!("post{i}");
        w.claude(&id, &dir, ago(10 + i));
        w.folder_scope(&id, &w.base.join("elsewhere"));
        let mut run = w.start("claude-code", &id, ago(10 + i), Ran::Delivered);
        run.event = Event::RulesOnly;
        w.append(&run);
    }
    w.claude("err", &dir, ago(6));
    w.folder_scope("err", &w.base.join("elsewhere"));
    let mut run = w.start("claude-code", "err", ago(6), Ran::Error);
    run.why = Some(Why::Io);
    w.append(&run);
    let cov = w.report();
    assert_eq!(miss(&cov, "pre0").reason, Reason::NoHookInstalled);
    assert_eq!(miss(&cov, "err").reason, Reason::HookError);
    assert!(cov.open.is_empty(), "{:#?}", cov.open);
    w.claude("served", &dir, ago(2));
    w.folder_scope("served", &workspace.join("api"));
    let mut run = w.start("claude-code", "served", ago(2), Ran::Delivered);
    run.event = Event::RulesOnly;
    w.append(&run);
    let cov = w.report();
    assert_eq!(miss(&cov, "served").reason, Reason::RulesOnly);
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].kind, OpenKind::HookMissing);
    assert_eq!(
        cov.open[0].sentence,
        "default profile: rules only, 5 sessions without the workspace's memory"
    );
}

#[test]
fn a_session_left_in_the_unknown_profile_is_a_no_hook_run_whatever_its_lines_say() {
    let mut w = world();
    w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    w.session(
        "odd",
        Tool::ClaudeCode,
        &w.base.join("custom/odd.jsonl"),
        ago(5),
    );
    let mut run = w.start("claude-code", "odd", ago(5), Ran::Error);
    run.why = Some(Why::Budget);
    w.append(&run);
    let cov = w.report();
    let m = miss(&cov, "odd");
    assert_eq!(m.reason, Reason::NoHookRun);
    assert_eq!(m.why, None);
    assert_eq!(m.source, None);
}

#[test]
fn a_folder_only_row_is_named_from_the_path_as_found() {
    let mut w = world();
    w.open_window(days(2));
    let real = w.base.join("elsewhere/real-claude");
    fs::create_dir_all(real.join("projects")).unwrap();
    let link = w.user.join("work-claude");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    w.claude("s", &link, ago(5));
    let cov = w.report();
    assert_eq!(cov.rows.len(), 1);
    assert_eq!(cov.rows[0].profile.as_deref(), Some("work-claude"));
    assert_eq!(cov.rows[0].dir, Some(real));
}

#[test]
fn a_log_line_from_the_future_does_not_give_a_future_window() {
    let mut w = world();
    w.claude_row(".claude", RowState::Installed);
    w.append(&w.start(
        "claude-code",
        "later",
        at(NOW) + Duration::days(2),
        Ran::Empty,
    ));
    let cov = w.report();
    assert_eq!(cov.window_start, Some(at(NOW)));
    assert_eq!(cov.days.len(), 1);
}

#[test]
fn a_tool_outside_the_target_is_not_classified() {
    let mut w = world();
    w.open_window(days(2));
    w.session("cursor-a", Tool::Cursor, &w.base.join("c/a.jsonl"), ago(5));
    w.session("muse-a", Tool::Muse, &w.base.join("m/a.jsonl"), ago(5));
    let ctx = w.context_at(at(NOW));
    let rollup = Rollup::open(&w.home).unwrap().unwrap();
    for id in ["cursor-a", "muse-a"] {
        let facts = rollup.session(id).unwrap().unwrap();
        assert_eq!(
            classify(&ctx, &facts).outcome,
            Outcome::OutsideTarget,
            "{id}"
        );
    }
}

#[test]
fn a_gemini_row_with_no_status_row_gets_generic_agent_named_fixes() {
    let mut w = world();
    w.open_window(days(2));
    w.session(
        "gemini-a",
        Tool::Gemini,
        &w.user.join(".gemini/tmp/p/chats/a.jsonl"),
        ago(5),
    );
    let cov = w.report();
    assert_eq!(miss(&cov, "gemini-a").reason, Reason::NoHookRun);
    let ctx = w.context_at(at(NOW));
    let row = ctx
        .rows
        .iter()
        .find(|r| r.agent == RowAgent::Gemini)
        .unwrap();
    assert_eq!(row.state, None);
    let (text, command) = Reason::NoHookInstalled.fix(&ctx, row, None);
    assert_eq!(text, "run cyber hooks install --agent gemini");
    assert_eq!(
        command.as_deref(),
        Some(&["hooks", "install", "--agent", "gemini"].map(String::from)[..])
    );
    for reason in [
        Reason::HooksOff,
        Reason::NoHookInstalled,
        Reason::HookError,
        Reason::EngineTooOld,
        Reason::NotConfigured,
        Reason::RulesOnly,
        Reason::ClaimedNotDelivered,
        Reason::NoHookRun,
    ] {
        let (text, _) = reason.fix(&ctx, row, None);
        assert!(!text.contains("plugin"), "{reason:?}: {text}");
        assert!(!text.contains("CLAUDE_CONFIG_DIR"), "{reason:?}: {text}");
    }
}

#[test]
fn a_session_with_no_stored_scope_counts_as_unserved() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::RulesOnly);
    let workspace = w.base.join("ws");
    fs::create_dir_all(&workspace).unwrap();
    w.cfg.workspace = Some(workspace);
    w.open_window(days(2));
    w.claude("noscope", &dir, ago(5));
    let mut run = w.start("claude-code", "noscope", ago(5), Ran::Delivered);
    run.event = Event::RulesOnly;
    w.append(&run);
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (1, 1));
}

#[test]
fn a_delivery_forgives_a_failure_only_within_ten_seconds_with_the_same_source() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.open_window(days(2));
    let cases = [
        ("far", Ran::Error, 11, "startup"),
        ("far-before", Ran::Error, -11, "startup"),
        ("other-source", Ran::Error, 9, "resume"),
        ("near", Ran::Error, 9, "startup"),
        ("near-old", Ran::EngineTooOld, 5, "startup"),
    ];
    for (i, (id, outcome, secs, source)) in cases.iter().enumerate() {
        let ts = ago(10 + i as i64);
        w.claude(id, &dir, ts);
        w.append(&w.start("claude-code", id, ts, outcome.clone()));
        let mut delivery = w.start(
            "claude-code",
            id,
            ts + Duration::seconds(*secs),
            Ran::Delivered,
        );
        delivery.source = Some((*source).to_owned());
        w.append(&delivery);
    }
    let cov = w.report();
    assert_eq!(miss(&cov, "far").reason, Reason::HookError);
    assert_eq!(miss(&cov, "far-before").reason, Reason::HookError);
    assert_eq!(miss(&cov, "other-source").reason, Reason::HookError);
    assert!(cov.misses.iter().all(|m| m.session != "near"));
    assert!(cov.misses.iter().all(|m| m.session != "near-old"));
    assert_eq!((cov.eligible, cov.covered), (5, 2));
}

#[test]
fn the_reasons_are_taken_in_the_order_of_the_ladder() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    let workspace = w.base.join("ws");
    fs::create_dir_all(workspace.join("api")).unwrap();
    w.cfg.workspace = Some(workspace.clone());
    w.open_window(days(2));
    let rules_only = |w: &World, id: &str, ts: OffsetDateTime| {
        let mut run = w.start("claude-code", id, ts, Ran::Delivered);
        run.event = Event::RulesOnly;
        w.append(&run);
    };
    let skipped = |w: &World, id: &str, ts: OffsetDateTime, why: Why| {
        let mut run = w.start("claude-code", id, ts, Ran::Skipped);
        run.why = Some(why);
        w.append(&run);
    };
    let ts = ago(20);
    w.claude("error-first", &dir, ts);
    w.append(&w.start("claude-code", "error-first", ts, Ran::EngineTooOld));
    w.append(&w.start("claude-code", "error-first", ts, Ran::Error));
    let ts = ago(21);
    w.claude("noconfig-first", &dir, ts);
    w.folder_scope("noconfig-first", &workspace.join("api"));
    skipped(&w, "noconfig-first", ts, Why::Claimed);
    rules_only(&w, "noconfig-first", ts);
    skipped(&w, "noconfig-first", ts, Why::NoConfig);
    let ts = ago(22);
    w.claude("rules-first", &dir, ts);
    w.folder_scope("rules-first", &workspace.join("api"));
    skipped(&w, "rules-first", ts, Why::Claimed);
    rules_only(&w, "rules-first", ts);
    let cov = w.report();
    assert_eq!(miss(&cov, "error-first").reason, Reason::HookError);
    assert_eq!(miss(&cov, "noconfig-first").reason, Reason::NotConfigured);
    assert_eq!(miss(&cov, "rules-first").reason, Reason::RulesOnly);
}

fn decline(w: &World, agents: &[&str]) {
    let list: Vec<String> = agents.iter().map(|a| format!("\"{a}\"")).collect();
    fs::create_dir_all(&w.home).unwrap();
    fs::write(
        w.home.join("onboard-state.json"),
        format!(
            "{{\"step\": \"schedule\", \"skipped\": false, \"done\": false, \"declined\": [{}]}}\n",
            list.join(", ")
        ),
    )
    .unwrap();
}

fn two_agents() -> World {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.codex_row(RowState::Missing);
    w.open_window(days(5));
    for i in 0..4 {
        let id = format!("c{i}");
        let ts = ago(days(1) + i);
        w.claude(&id, &dir, ts);
        w.deliver("claude-code", &id, ts);
    }
    for i in 0..3 {
        w.codex(&format!("x{i}"), None, ago(days(1) + i));
    }
    w
}

#[test]
fn an_agent_with_no_hook_that_the_person_did_not_decline_counts_as_missed() {
    let w = two_agents();
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (7, 4));
    assert_eq!(cov.misses.len(), 3);
    assert_eq!(cov.by_agent.len(), 2);
}

#[test]
fn a_declined_agent_is_neither_covered_nor_missed() {
    let w = two_agents();
    decline(&w, &["codex"]);
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (4, 4));
    assert_eq!(cov.rate, Some(1.0));
    assert!(cov.misses.is_empty());
    assert_eq!(cov.by_agent.len(), 1);
    assert_eq!(cov.by_agent[0].name, "claude-code");
    assert!(cov.open.iter().all(|g| g.agent != RowAgent::Codex));
    let codex = cov
        .rows
        .iter()
        .find(|r| r.agent == RowAgent::Codex)
        .unwrap();
    assert_eq!((codex.eligible, codex.covered), (Some(0), Some(0)));
}

#[test]
fn a_declined_agent_whose_hooks_are_installed_still_counts() {
    let mut w = two_agents();
    w.rows
        .iter_mut()
        .find(|r| r.agent == RowAgent::Codex)
        .unwrap()
        .state = RowState::Installed;
    decline(&w, &["codex"]);
    let cov = w.report();
    assert_eq!(cov.eligible, 7);
}

#[test]
fn declining_does_not_hide_the_gaps_of_the_agents_that_were_kept() {
    let mut w = world();
    let dir = w.claude_row(".claude", RowState::Installed);
    w.codex_row(RowState::Missing);
    w.open_window(days(5));
    for i in 0..10 {
        let id = format!("s{i}");
        w.claude(&id, &dir, ago(days(2) - i));
    }
    decline(&w, &["codex"]);
    let cov = w.report();
    assert_eq!((cov.eligible, cov.covered), (10, 0));
    assert!(cov.open.iter().any(|g| g.agent == RowAgent::ClaudeCode));
}

#[test]
fn a_declined_agent_opens_no_gap_when_nothing_is_measured() {
    let mut w = world();
    w.claude_row(".claude", RowState::Broken);
    w.codex_row(RowState::Missing);
    w.rows
        .iter_mut()
        .find(|r| r.agent == RowAgent::Codex)
        .unwrap()
        .on_at = Some(ago(10));
    let with = |w: &World| {
        let gaps = hooks::fallback_gaps(&w.rows, &w.cfg, &w.dirs);
        Coverage::unmeasured(Duration::days(14), &w.rows, &gaps)
    };
    assert_eq!(with(&w).open.len(), 2);
    decline(&w, &["codex"]);
    let cov = with(&w);
    assert_eq!(cov.open.len(), 1);
    assert_eq!(cov.open[0].agent, RowAgent::ClaudeCode);
    assert_eq!(cov.rows.len(), 2);
}
