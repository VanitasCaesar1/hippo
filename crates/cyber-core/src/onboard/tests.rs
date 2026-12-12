use std::collections::BTreeSet;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use super::*;
use crate::config::Config;
use crate::index::Index;

const KEY: &str = "AKIAFAKEFAKEFAKE0000";

thread_local! {
    static HELD: std::cell::RefCell<(usize, Option<std::sync::MutexGuard<'static, ()>>)> =
        const { std::cell::RefCell::new((0, None)) };
}

struct Gate;

impl Gate {
    fn enter() -> Gate {
        let already = HELD.with(|h| h.borrow().0);
        let guard = (already == 0).then(crate::util::serial);
        HELD.with(|h| {
            let mut held = h.borrow_mut();
            held.0 += 1;
            if guard.is_some() {
                held.1 = guard;
            }
        });
        Gate
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        let released = HELD.with(|h| {
            let mut held = h.borrow_mut();
            held.0 -= 1;
            if held.0 == 0 {
                held.1.take()
            } else {
                None
            }
        });
        drop(released);
    }
}

pub(super) struct Env {
    _tmp: tempfile::TempDir,
    pub(super) user: PathBuf,
    pub(super) home: PathBuf,
    pub(super) cfg: Config,
    _gate: Gate,
}

impl Env {
    pub(super) fn new() -> Env {
        let gate = Gate::enter();
        let tmp = tempfile::tempdir().unwrap();
        let user = tmp.path().join("user");
        let home = tmp.path().join("home");
        fs::create_dir_all(&user).unwrap();
        let mut cfg = Config::defaults_in(&home);
        cfg.transcript_roots = vec![format!("{}/.claude*/projects", user.display())];
        Env {
            _tmp: tmp,
            user,
            home,
            cfg,
            _gate: gate,
        }
    }

    pub(super) fn profile(&self, name: &str) -> PathBuf {
        self.user.join(format!(".claude{name}")).join("projects")
    }

    fn docs(&self) -> PathBuf {
        self.user.join("Documents/.claude-docs/projects")
    }

    fn session(&self, profile: &str, id: &str, age_days: i64, turns: &[(&str, &str)]) {
        self.session_at(&self.profile(profile), id, age_days, turns);
    }

    fn session_at(&self, projects: &Path, id: &str, age_days: i64, turns: &[(&str, &str)]) {
        let dir = projects.join("-work-example");
        fs::create_dir_all(&dir).unwrap();
        let start = OffsetDateTime::now_utc() - Duration::days(age_days);
        let mut text = String::new();
        let mut last = start;
        for (n, (role, body)) in turns.iter().enumerate() {
            last = start + Duration::seconds(n as i64 * 5);
            let at = last.format(&Rfc3339).unwrap();
            let content = if *role == "user" {
                serde_json::json!(body)
            } else {
                serde_json::json!([{"type": "text", "text": body}])
            };
            let line = serde_json::json!({
                "type": role,
                "sessionId": id,
                "cwd": "/work/example",
                "timestamp": at,
                "message": {"role": role, "content": content},
            });
            text.push_str(&line.to_string());
            text.push('\n');
        }
        let path = dir.join(format!("{id}.jsonl"));
        fs::write(&path, text).unwrap();
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(last.into()).unwrap();
    }

    pub(super) fn corrected(&self, profile: &str, id: &str, age_days: i64, said: &str) {
        self.corrected_at(&self.profile(profile), id, age_days, said);
    }

    fn corrected_at(&self, projects: &Path, id: &str, age_days: i64, said: &str) {
        self.session_at(
            projects,
            id,
            age_days,
            &[
                (
                    "user",
                    "Please set up the project dependencies for this repository",
                ),
                ("assistant", "Installing everything with npm install now"),
                ("user", said),
                ("assistant", "Understood, switching approach"),
            ],
        );
    }

    pub(super) fn listing(&self) -> Listing {
        detect(&self.cfg, Some(&self.user))
    }

    fn run(&self, listing: &Listing) -> (Vec<Event>, Outcome) {
        let reader = Reader::start(&self.cfg, listing).unwrap();
        let mut events = Vec::new();
        let outcome = reader.run(&mut |e| events.push(e.clone())).unwrap();
        (events, outcome)
    }

    fn scratch(&self) -> PathBuf {
        self.home.join("onboard-scratch")
    }

    fn sessions(&self) -> BTreeSet<String> {
        match Index::open_read_only(&self.home) {
            Ok(index) => index.session_hashes().unwrap().into_keys().collect(),
            Err(_) => BTreeSet::new(),
        }
    }
}

fn files(dir: &Path) -> BTreeSet<String> {
    match fs::read_dir(dir) {
        Ok(entries) => entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => BTreeSet::new(),
    }
}

fn holds(bytes: &[u8], needle: &str) -> bool {
    bytes
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

fn leaks(dir: &Path, needle: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        let path = e.path();
        if path.is_dir() {
            leaks(&path, needle)
        } else {
            fs::read(&path).is_ok_and(|b| holds(&b, needle))
        }
    })
}

#[test]
fn the_steps_are_the_seven_in_order() {
    let names: Vec<&str> = Step::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(
        names,
        ["install", "detect", "index", "draft", "keep", "deliver", "schedule"]
    );
    assert_eq!(Step::Install.number(), 1);
    assert_eq!(Step::Schedule.number(), 7);
    assert_eq!(Step::Detect.next(), Some(Step::Index));
    assert_eq!(Step::Schedule.next(), None);
}

#[test]
fn a_home_with_no_state_has_not_started() {
    let env = Env::new();
    assert_eq!(status(&env.home).unwrap(), Status::NotStarted);
    assert_eq!(Status::NotStarted.resume_at(), Some(Step::Install));
}

#[test]
fn resume_picks_up_at_each_step() {
    let env = Env::new();
    for step in Step::ALL {
        reach(&env.home, step).unwrap();
        let now = status(&env.home).unwrap();
        assert_eq!(now, Status::InProgress(step));
        assert_eq!(now.resume_at(), Some(step));
    }
    finish(&env.home).unwrap();
    assert_eq!(status(&env.home).unwrap(), Status::Done);
    assert_eq!(Status::Done.resume_at(), None);
    reach(&env.home, Step::Install).unwrap();
    assert_eq!(
        status(&env.home).unwrap(),
        Status::InProgress(Step::Install)
    );
}

#[test]
fn the_state_file_has_one_shape() {
    let env = Env::new();
    let read = |env: &Env| -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(path(&env.home)).unwrap()).unwrap()
    };
    reach(&env.home, Step::Detect).unwrap();
    assert_eq!(
        read(&env),
        serde_json::json!({"step": "detect", "skipped": false, "done": false})
    );
    skip(&env.home, Step::Index).unwrap();
    assert_eq!(
        read(&env),
        serde_json::json!({"step": "index", "skipped": true, "done": false})
    );
    finish(&env.home).unwrap();
    assert_eq!(
        read(&env),
        serde_json::json!({"step": "schedule", "skipped": false, "done": true})
    );
    assert_eq!(FILE_NAME, "onboard-state.json");
}

#[test]
fn a_state_file_that_is_not_json_is_an_error_naming_it() {
    let env = Env::new();
    fs::create_dir_all(&env.home).unwrap();
    fs::write(path(&env.home), "{not json").unwrap();
    let err = status(&env.home).unwrap_err().to_string();
    assert!(err.contains("onboard-state.json"), "{err}");
}

#[test]
fn state_writes_leave_no_temporary_file() {
    let env = Env::new();
    reach(&env.home, Step::Detect).unwrap();
    reach(&env.home, Step::Index).unwrap();
    assert_eq!(files(&env.home), BTreeSet::from([FILE_NAME.to_owned()]));
}

#[test]
fn a_skip_records_the_step_reached_and_writes_nothing_else() {
    let env = Env::new();
    fs::create_dir_all(&env.home).unwrap();
    assert!(files(&env.home).is_empty());
    skip(&env.home, Step::Detect).unwrap();
    assert_eq!(files(&env.home), BTreeSet::from([FILE_NAME.to_owned()]));
    assert_eq!(status(&env.home).unwrap(), Status::Skipped(Step::Detect));
    assert_eq!(
        Status::Skipped(Step::Detect).resume_at(),
        Some(Step::Detect)
    );
    assert!(!env.home.join("config.toml").exists());
    assert!(!env.home.join("index.sqlite").exists());
}

#[test]
fn a_skip_after_a_read_started_deletes_the_scratch_parts_and_still_writes_no_index() {
    let env = Env::new();
    env.corrected("", "s1", 2, "no, use pnpm here, never npm");
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    drop(reader);
    assert!(env.scratch().exists());
    skip(&env.home, Step::Detect).unwrap();
    assert!(!env.scratch().exists());
    assert!(!env.home.join("index.sqlite").exists());
    assert!(!env.home.join("config.toml").exists());
    assert_eq!(status(&env.home).unwrap(), Status::Skipped(Step::Detect));
}

#[test]
fn detect_lists_each_profile_with_its_sessions_and_span() {
    let env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    env.corrected("", "a2", 9, "no, use pnpm here, never npm");
    env.corrected("-work", "b1", 20, "no, use pnpm here, never npm");
    let listing = env.listing();
    assert_eq!(listing.agents.len(), 1);
    let agent = &listing.agents[0];
    assert_eq!(agent.tool, "claude-code");
    assert_eq!(agent.sessions, 3);
    assert_eq!(listing.sessions, 3);
    let rows: Vec<(Option<&str>, u64)> = listing
        .dirs()
        .map(|d| (d.profile.as_deref(), d.files))
        .collect();
    assert_eq!(rows, [(Some("default"), 2), (Some("work"), 1)]);
    let (oldest, newest) = listing.span().unwrap();
    assert!(newest - oldest > Duration::days(18));
    assert_eq!(listing.all().len(), 2);
    assert_eq!(listing.looked_in.len(), 1);
}

#[test]
fn detect_leaves_out_a_folder_config_already_excludes() {
    let mut env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    env.corrected("-work", "b1", 1, "no, use pnpm here, never npm");
    env.cfg.exclude_roots = vec![env.profile("-work").display().to_string()];
    let listing = env.listing();
    let tools: Vec<Option<&str>> = listing.dirs().map(|d| d.profile.as_deref()).collect();
    assert_eq!(tools, [Some("default")]);
}

#[test]
fn nothing_found_lists_where_it_looked() {
    let env = Env::new();
    let listing = env.listing();
    assert!(listing.agents.is_empty());
    assert_eq!(listing.sessions, 0);
    assert_eq!(listing.looked_in.len(), 1);
}

#[test]
fn the_read_goes_to_scratch_and_nothing_reaches_the_index_until_commit() {
    let env = Env::new();
    env.corrected("", "a1", 2, "no, use pnpm here, never npm");
    env.corrected("-work", "b1", 3, "no, use pnpm here, never npm");
    let listing = env.listing();
    let (_, outcome) = env.run(&listing);
    assert_eq!(outcome, Outcome::Complete { committed: None });
    assert!(!env.home.join("index.sqlite").exists());
    assert_eq!(files(&env.scratch()).len(), 2);
    for part in fs::read_dir(env.scratch()).unwrap().flatten() {
        let index = Index::open_read_only(&part.path()).unwrap();
        assert_eq!(index.session_count().unwrap(), 1);
    }
}

#[test]
fn commit_keeps_the_included_agents_and_never_lets_an_excluded_one_in() {
    let env = Env::new();
    env.corrected("", "a1", 2, "no, use pnpm here, never npm");
    env.corrected("", "a2", 4, "no, use pnpm here, never npm");
    env.corrected("-work", "b1", 3, "no, use pnpm here, never npm");
    let listing = env.listing();
    env.run(&listing);
    let kept = vec![env.profile("")];
    let done = commit(&env.cfg, &listing, &kept).unwrap();
    assert_eq!(done.sessions, 2);
    assert_eq!(done.parts, 1);
    assert_eq!(done.excluded, [env.profile("-work")]);
    assert_eq!(
        env.sessions(),
        BTreeSet::from(["a1".to_owned(), "a2".to_owned()])
    );
    assert!(!env.scratch().exists());
    let config = fs::read_to_string(env.home.join("config.toml")).unwrap();
    assert!(config.contains("exclude_roots"), "{config}");
    assert!(config.contains(&env.profile("-work").display().to_string()));
    assert!(!config.contains(&env.profile("").display().to_string()));
    let index = Index::open_read_only(&env.home).unwrap();
    assert!(index.turns_for_session("b1").unwrap().is_empty());
    assert_eq!(index.turns_for_session("a1").unwrap().len(), 4);
    assert!(env.home.join("rollup.pending").exists());
}

#[test]
fn a_committed_session_matches_what_a_normal_ingest_would_have_stored() {
    let env = Env::new();
    env.corrected("", "a1", 2, "no, use pnpm here, never npm");
    let listing = env.listing();
    env.run(&listing);
    commit(&env.cfg, &listing, &listing.all()).unwrap();

    let other = Env::new();
    let copy = other.profile("").join("-work-example");
    fs::create_dir_all(&copy).unwrap();
    fs::copy(
        env.profile("").join("-work-example/a1.jsonl"),
        copy.join("a1.jsonl"),
    )
    .unwrap();
    let mut cfg = other.cfg.clone();
    cfg.transcript_roots = vec![format!("{}/.claude/projects", other.user.display())];
    crate::ingest::ingest(&cfg, None, false).unwrap();

    let ours = Index::open_read_only(&env.home).unwrap();
    let theirs = Index::open_read_only(&other.home).unwrap();
    assert_eq!(
        ours.turns_for_session("a1").unwrap(),
        theirs.turns_for_session("a1").unwrap()
    );
    let hash = |i: &Index| i.session_hashes().unwrap()["a1"].0.clone();
    assert_eq!(hash(&ours), hash(&theirs));
}

#[test]
fn after_a_commit_a_normal_ingest_has_nothing_left_to_parse() {
    let env = Env::new();
    env.corrected("", "a1", 2, "no, use pnpm here, never npm");
    env.corrected("", "a2", 3, "no, use pnpm here, never npm");
    let listing = env.listing();
    env.run(&listing);
    commit(&env.cfg, &listing, &listing.all()).unwrap();
    let summary = crate::ingest::ingest(&env.cfg, None, false).unwrap();
    match summary {
        crate::ingest::IngestSummary::Done { indexed, .. } => assert_eq!(indexed, 0),
        other => panic!("{other}"),
    }
}

#[test]
fn a_confirm_in_the_middle_of_the_read_commits_and_reads_on_straight_to_the_index() {
    let env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    env.corrected("-work", "b1", 2, "no, use pnpm here, never npm");
    env.corrected("", "a2", 3, "no, use pnpm here, never npm");
    env.corrected("-work", "b2", 4, "no, use pnpm here, never npm");
    env.corrected("", "a3", 5, "no, use pnpm here, never npm");
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    assert_eq!(reader.total(), 5);
    let handle = reader.handle();
    let kept = vec![env.profile("")];
    let mut events = Vec::new();
    let mut seen = 0;
    let outcome = reader
        .run(&mut |e| {
            events.push(e.clone());
            if let Event::Count(_) = e {
                seen += 1;
                if seen == 2 {
                    handle.confirm(kept.clone());
                }
            }
        })
        .unwrap();
    let Outcome::Complete {
        committed: Some(done),
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(done.excluded, [env.profile("-work")]);
    assert_eq!(
        env.sessions(),
        BTreeSet::from(["a1".to_owned(), "a2".to_owned(), "a3".to_owned()])
    );
    assert!(!env.scratch().exists());
    let Event::End(end) = events.last().unwrap() else {
        panic!("{events:?}");
    };
    assert!(end.committed);
    let counts: Vec<&Count> = events
        .iter()
        .filter_map(|e| match e {
            Event::Count(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(counts.last().unwrap().files_done, 4);
    assert_eq!(counts.last().unwrap().files_total, 4);
    let config = fs::read_to_string(env.home.join("config.toml")).unwrap();
    assert!(config.contains(&env.profile("-work").display().to_string()));
}

#[test]
fn a_confirm_after_the_read_ended_commits_through_commit() {
    let env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    reader.handle().confirm(listing.all());
    let outcome = reader.run(&mut |_| {}).unwrap();
    let Outcome::Complete {
        committed: Some(done),
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(done.sessions, 0);
    assert_eq!(env.sessions(), BTreeSet::from(["a1".to_owned()]));
}

#[test]
fn an_abandon_deletes_every_scratch_part_and_writes_no_index() {
    let env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    env.corrected("-work", "b1", 2, "no, use pnpm here, never npm");
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    let handle = reader.handle();
    let mut seen = 0;
    let outcome = reader
        .run(&mut |e| {
            if let Event::Count(_) = e {
                seen += 1;
                handle.abandon();
            }
        })
        .unwrap();
    assert_eq!(outcome, Outcome::Abandoned);
    assert_eq!(seen, 1);
    assert!(!env.scratch().exists());
    assert!(!env.home.join("index.sqlite").exists());
    assert!(!env.home.join("config.toml").exists());
}

fn cleanup_when_free(home: &Path) -> Cleanup {
    for _ in 0..100 {
        match cleanup(home).unwrap() {
            Cleanup::Busy => std::thread::sleep(std::time::Duration::from_millis(20)),
            other => return other,
        }
    }
    cleanup(home).unwrap()
}

#[test]
fn a_crash_mid_read_leaves_parts_that_cleanup_deletes_and_no_excluded_session_gets_in() {
    let env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    env.corrected("-work", "b1", 2, "no, use pnpm here, never npm");
    env.corrected("-work", "b2", 3, "no, use pnpm here, never npm");
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    let mut seen = 0;
    let crashed = catch_unwind(AssertUnwindSafe(|| {
        reader.run(&mut |e| {
            if let Event::Count(_) = e {
                seen += 1;
                if seen == 2 {
                    panic!("the process died");
                }
            }
        })
    }));
    assert!(crashed.is_err());
    assert!(env.scratch().exists());
    assert!(!env.home.join("index.sqlite").exists());

    let held = crate::ingest::lock(&env.home).unwrap().unwrap();
    assert_eq!(cleanup(&env.home).unwrap(), Cleanup::Busy);
    assert!(env.scratch().exists());
    drop(held);

    assert!(matches!(cleanup_when_free(&env.home), Cleanup::Removed(n) if n >= 1));
    assert!(!env.scratch().exists());
    assert_eq!(cleanup_when_free(&env.home), Cleanup::Nothing);
    assert!(!env.home.join("index.sqlite").exists());

    env.run(&listing);
    commit(&env.cfg, &listing, &[env.profile("")]).unwrap();
    assert_eq!(env.sessions(), BTreeSet::from(["a1".to_owned()]));
}

#[test]
fn starting_a_read_deletes_what_a_crash_left_once_it_holds_the_lock() {
    let env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    let listing = env.listing();
    let stale = env.scratch().join("part-leftover");
    fs::create_dir_all(&stale).unwrap();
    fs::write(stale.join("index.sqlite"), "left behind").unwrap();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    assert!(!stale.exists());
    drop(reader);
}

#[test]
fn a_second_read_is_refused_while_one_holds_the_lock() {
    let env = Env::new();
    env.corrected("", "a1", 1, "no, use pnpm here, never npm");
    let listing = env.listing();
    let first = Reader::start(&env.cfg, &listing).unwrap();
    let err = Reader::start(&env.cfg, &listing).err().unwrap().to_string();
    assert!(err.contains("another read is running"), "{err}");
    drop(first);
    assert!(Reader::start(&env.cfg, &listing).is_ok());
}

#[test]
fn cleanup_with_no_scratch_does_not_touch_the_home() {
    let env = Env::new();
    fs::create_dir_all(&env.home).unwrap();
    assert_eq!(cleanup(&env.home).unwrap(), Cleanup::Nothing);
    assert!(files(&env.home).is_empty());
}

fn repeated_history(env: &Env) {
    let pnpm = "no, use pnpm here, never npm";
    let push = "don't push to main without asking first";
    let once = "stop adding comments to the code please";
    env.corrected("", "r1", 1, pnpm);
    env.corrected("", "r2", 2, push);
    env.corrected("", "r3", 3, pnpm);
    env.corrected("-work", "r4", 4, pnpm);
    env.corrected("", "r5", 5, once);
    env.corrected("-work", "r6", 6, push);
    env.corrected("", "o1", 40, pnpm);
    env.corrected("", "o2", 70, pnpm);
    env.corrected("", "o3", 100, push);
}

#[test]
fn the_thirty_day_result_comes_before_the_end_and_before_the_older_sessions() {
    let env = Env::new();
    repeated_history(&env);
    let listing = env.listing();
    let (events, _) = env.run(&listing);

    let at = |pick: fn(&Event) -> bool| events.iter().position(pick).unwrap();
    let thirty = at(|e| matches!(e, Event::ThirtyDays(_)));
    let end = at(|e| matches!(e, Event::End(_)));
    assert!(thirty < end);
    assert_eq!(end, events.len() - 1);
    let counts_before = events[..thirty]
        .iter()
        .filter(|e| matches!(e, Event::Count(_)))
        .count();
    assert_eq!(counts_before, 6);
    let counts_after = events[thirty..]
        .iter()
        .filter(|e| matches!(e, Event::Count(_)))
        .count();
    assert_eq!(counts_after, 3);
    assert!(events[thirty..]
        .iter()
        .all(|e| !matches!(e, Event::Repeated(_))));

    let Event::ThirtyDays(result) = &events[thirty] else {
        unreachable!()
    };
    assert_eq!(result.corrections, 6);
    assert_eq!(result.top.len(), 2);
    assert_eq!(result.top[0].quote, "no, use pnpm here, never npm");
    assert_eq!(result.top[0].count, 3);
    assert_eq!(result.top[0].agents, ["claude-code"]);
    assert_eq!(
        result.top[1].quote,
        "don't push to main without asking first"
    );
    assert_eq!(result.top[1].count, 2);
    assert!(result.top[0].last > result.top[1].last);

    let Event::End(done) = &events[end] else {
        unreachable!()
    };
    assert_eq!(done.files_done, 9);
    assert_eq!(done.sessions, 9);
    assert_eq!(done.corrections, 9);
    assert!(!done.committed);
}

#[test]
fn the_read_counts_up_newest_first() {
    let env = Env::new();
    repeated_history(&env);
    let listing = env.listing();
    let (events, _) = env.run(&listing);
    let counts: Vec<&Count> = events
        .iter()
        .filter_map(|e| match e {
            Event::Count(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(counts.len(), 9);
    for (n, c) in counts.iter().enumerate() {
        assert_eq!(c.files_done, n as u64 + 1);
        assert_eq!(c.files_total, 9);
    }
    let reached: Vec<OffsetDateTime> = counts.iter().map(|c| c.reached.unwrap()).collect();
    assert!(reached.windows(2).all(|w| w[0] >= w[1]));
    assert!(counts
        .windows(2)
        .all(|w| w[0].corrections <= w[1].corrections));
}

#[test]
fn a_repeated_correction_is_reported_when_first_found_and_each_time_its_count_changes() {
    let env = Env::new();
    repeated_history(&env);
    let listing = env.listing();
    let (events, _) = env.run(&listing);
    let repeats: Vec<(usize, usize, String)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Repeated(r) => Some((r.id, r.count, r.quote.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        repeats,
        [
            (0, 2, "no, use pnpm here, never npm".to_owned()),
            (0, 3, "no, use pnpm here, never npm".to_owned()),
            (1, 2, "don't push to main without asking first".to_owned()),
        ]
    );
    let first = events
        .iter()
        .position(|e| matches!(e, Event::Repeated(_)))
        .unwrap();
    assert!(events[..first].iter().all(|e| matches!(e, Event::Count(_))));
}

#[test]
fn a_history_with_no_corrections_still_ends_with_an_empty_thirty_day_result() {
    let env = Env::new();
    env.session(
        "",
        "q1",
        1,
        &[
            ("user", "Please list the files in this folder"),
            ("assistant", "Here they are"),
        ],
    );
    let listing = env.listing();
    let (events, _) = env.run(&listing);
    let Event::ThirtyDays(result) = events
        .iter()
        .find(|e| matches!(e, Event::ThirtyDays(_)))
        .unwrap()
    else {
        unreachable!()
    };
    assert_eq!(result.corrections, 0);
    assert!(result.top.is_empty());
    assert!(matches!(events.last().unwrap(), Event::End(_)));
}

#[test]
fn events_serialise_with_a_tag_for_the_app() {
    let env = Env::new();
    repeated_history(&env);
    let listing = env.listing();
    let (events, _) = env.run(&listing);
    let tags: BTreeSet<String> = events
        .iter()
        .map(|e| {
            serde_json::to_value(e).unwrap()["event"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        tags,
        BTreeSet::from(["count", "repeated", "thirty_days", "end"].map(str::to_owned))
    );
}

#[test]
fn secrets_are_redacted_in_the_scratch_part_the_index_and_every_event() {
    let env = Env::new();
    let said = format!("no, never paste {KEY} into the config again");
    env.corrected("", "k1", 1, &said);
    env.corrected("", "k2", 2, &said);
    let listing = env.listing();
    let (events, _) = env.run(&listing);

    assert!(env.scratch().exists());
    assert!(
        !leaks(&env.scratch(), KEY),
        "the scratch part holds the key"
    );
    let part = fs::read_dir(env.scratch())
        .unwrap()
        .flatten()
        .next()
        .unwrap();
    let index = Index::open_read_only(&part.path()).unwrap();
    assert!(!index.redactions("k1").unwrap().is_empty());
    let json = serde_json::to_string(&events).unwrap();
    assert!(!json.contains(KEY), "an event carries the key: {json}");
    assert!(json.contains("never paste"));

    commit(&env.cfg, &listing, &listing.all()).unwrap();
    assert!(!leaks(&env.home, KEY), "the index holds the key");
    let index = Index::open_read_only(&env.home).unwrap();
    assert!(!index.redactions("k1").unwrap().is_empty());
}

#[test]
fn secrets_are_redacted_when_the_read_goes_straight_to_the_index() {
    let env = Env::new();
    let said = format!("no, never paste {KEY} into the config again");
    env.corrected("", "k1", 1, &said);
    env.corrected("", "k2", 2, &said);
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    reader.handle().confirm(listing.all());
    let mut events = Vec::new();
    reader.run(&mut |e| events.push(e.clone())).unwrap();
    assert!(!leaks(&env.home, KEY));
    assert!(!serde_json::to_string(&events).unwrap().contains(KEY));
    assert_eq!(env.sessions().len(), 2);
}

const PNPM: &str = "no, use pnpm here, never npm";

fn confirm_history(env: &Env) {
    env.corrected("", "i1", 1, PNPM);
    env.corrected("-work", "x1", 2, PNPM);
    env.corrected("", "i2", 3, PNPM);
    env.corrected("-work", "x2", 4, PNPM);
    env.corrected("", "o1", 40, PNPM);
}

fn run_confirming(
    env: &Env,
    after_counts: usize,
    only_after_thirty: bool,
) -> (Vec<Event>, Outcome) {
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    let handle = reader.handle();
    let kept = vec![env.profile("")];
    let mut events = Vec::new();
    let mut counts = 0;
    let mut thirty = false;
    let outcome = reader
        .run(&mut |e| {
            events.push(e.clone());
            match e {
                Event::ThirtyDays(_) => thirty = true,
                Event::Count(_) => {
                    counts += 1;
                    if counts >= after_counts && (thirty || !only_after_thirty) {
                        handle.confirm(kept.clone());
                    }
                }
                _ => {}
            }
        })
        .unwrap();
    (events, outcome)
}

fn thirty_results(events: &[Event]) -> Vec<&ThirtyDays> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::ThirtyDays(t) => Some(t),
            _ => None,
        })
        .collect()
}

#[test]
fn a_confirm_after_the_thirty_day_result_emits_a_new_result_without_the_excluded_agents() {
    let env = Env::new();
    confirm_history(&env);
    let (events, outcome) = run_confirming(&env, 1, true);
    assert!(matches!(outcome, Outcome::Complete { committed: Some(_) }));
    let results = thirty_results(&events);
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].corrections, 4);
    assert_eq!(results[0].top[0].count, 4);
    assert_eq!(results[1].corrections, 2);
    assert_eq!(results[1].top.len(), 1);
    assert_eq!(results[1].top[0].quote, PNPM);
    assert_eq!(results[1].top[0].count, 2);
    let confirmed = events
        .iter()
        .position(|e| matches!(e, Event::Confirmed(_)))
        .unwrap();
    let second = events
        .iter()
        .rposition(|e| matches!(e, Event::ThirtyDays(_)))
        .unwrap();
    assert!(confirmed < second);
    let Event::Confirmed(c) = &events[confirmed] else {
        unreachable!()
    };
    assert_eq!(c.excluded, [env.profile("-work")]);
    assert_eq!(c.sessions, 3);
    assert_eq!(c.corrections, 3);
    let Event::End(end) = events.last().unwrap() else {
        panic!("{events:?}");
    };
    assert_eq!((end.sessions, end.corrections), (3, 3));
    let value = serde_json::to_value(&events[confirmed]).unwrap();
    assert_eq!(value["event"], "confirmed");
    assert_eq!(value["sessions"], 3);
    assert_eq!(value["excluded"].as_array().unwrap().len(), 1);
}

#[test]
fn a_confirm_before_the_thirty_day_result_gives_one_result_that_never_counted_them() {
    let env = Env::new();
    confirm_history(&env);
    let (events, _) = run_confirming(&env, 2, false);
    let results = thirty_results(&events);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].corrections, 2);
    assert_eq!(results[0].top.len(), 1);
    assert_eq!(results[0].top[0].count, 2);
    let confirmed = events
        .iter()
        .position(|e| matches!(e, Event::Confirmed(_)))
        .unwrap();
    let Event::Confirmed(c) = &events[confirmed] else {
        unreachable!()
    };
    assert_eq!((c.sessions, c.corrections), (1, 1));
    let before: Vec<usize> = events[..confirmed]
        .iter()
        .filter_map(|e| match e {
            Event::Repeated(r) => Some(r.count),
            _ => None,
        })
        .collect();
    assert_eq!(before, [2]);
    let after: Vec<usize> = events[confirmed..]
        .iter()
        .filter_map(|e| match e {
            Event::Repeated(r) => Some(r.count),
            _ => None,
        })
        .collect();
    assert_eq!(after, [2]);
}

#[test]
fn the_running_count_after_a_confirm_leaves_out_the_excluded_agents() {
    let env = Env::new();
    confirm_history(&env);
    let (events, _) = run_confirming(&env, 2, false);
    let counts: Vec<&Count> = events
        .iter()
        .filter_map(|e| match e {
            Event::Count(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!((counts[1].sessions, counts[1].corrections), (2, 2));
    let last = counts.last().unwrap();
    assert_eq!((last.sessions, last.corrections), (3, 3));
    assert_eq!(last.files_done, 4);
    assert_eq!(last.files_total, 4);
}

#[test]
fn a_confirm_that_excludes_nothing_replays_nothing() {
    let env = Env::new();
    confirm_history(&env);
    let listing = env.listing();
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    reader.handle().confirm(listing.all());
    let mut events = Vec::new();
    reader.run(&mut |e| events.push(e.clone())).unwrap();
    let Event::Confirmed(c) = events
        .iter()
        .find(|e| matches!(e, Event::Confirmed(_)))
        .unwrap()
    else {
        unreachable!()
    };
    assert!(c.excluded.is_empty());
    assert_eq!(thirty_results(&events).len(), 1);
    assert_eq!(thirty_results(&events)[0].corrections, 4);
}

#[test]
fn which_folders_are_protected_is_a_function_of_the_path_and_the_home() {
    let home = Path::new("/Users/someone");
    let yes = [
        "/Users/someone/Desktop/agent/projects",
        "/Users/someone/Documents/notes/.claude/projects",
        "/Users/someone/Downloads",
        "/Users/someone/Library/Mobile Documents/com~apple~CloudDocs/x",
        "/Users/someone/documents/x",
        "/Volumes/Backup/.claude/projects",
    ];
    let no = [
        "/Users/someone/.claude/projects",
        "/Users/someone/.codex/sessions",
        "/Users/someone/Documentsx/y",
        "/Users/someone/work/Documents",
        "/Users/someone/Library/Application Support/x",
        "/Users/other/Documents/x",
        "/opt/Volumes/x",
    ];
    for path in yes {
        assert!(protected(Path::new(path), Some(home)), "{path}");
    }
    for path in no {
        assert!(!protected(Path::new(path), Some(home)), "{path}");
    }
    assert!(!protected(Path::new("/Users/someone/Desktop/x"), None));
    assert!(protected(Path::new("/Volumes/x"), None));
}

#[test]
fn detect_marks_a_protected_folder_on_the_listing() {
    let mut env = Env::new();
    env.cfg.transcript_roots.push(format!(
        "{}/Documents/.claude-docs/projects",
        env.user.display()
    ));
    env.corrected("", "a1", 1, PNPM);
    env.corrected_at(&env.docs(), "d1", 2, PNPM);
    let listing = super::listing::build(&env.cfg, Some(&env.user), true);
    let marks: Vec<(PathBuf, bool)> = listing
        .dirs()
        .map(|d| (d.path.clone(), d.protected))
        .collect();
    assert_eq!(marks.len(), 2);
    assert!(marks.contains(&(env.profile(""), false)));
    assert!(marks.contains(&(env.docs(), true)));
    let value = serde_json::to_value(&listing).unwrap();
    let dirs = value["agents"][0]["dirs"].as_array().unwrap();
    assert!(dirs.iter().all(|d| d["protected"].is_boolean()));
    assert!(dirs.iter().any(|d| d["protected"] == true));
    assert!(dirs.iter().all(|d| d["files"].is_number()));
    let plain = super::listing::build(&env.cfg, Some(&env.user), false);
    assert!(plain.dirs().all(|d| !d.protected));
}

fn protected_env() -> Env {
    let mut env = Env::new();
    env.cfg.transcript_roots.push(format!(
        "{}/Documents/.claude-docs/projects",
        env.user.display()
    ));
    env.corrected("", "a1", 1, PNPM);
    env.corrected("", "a2", 4, PNPM);
    env.corrected("", "a3", 6, PNPM);
    env.corrected_at(&env.docs(), "d1", 2, PNPM);
    env
}

fn protected_listing(env: &Env) -> Listing {
    super::listing::build(&env.cfg, Some(&env.user), true)
}

#[test]
fn a_protected_folder_is_not_read_before_the_confirm() {
    let env = protected_env();
    let listing = protected_listing(&env);
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    assert_eq!(reader.total(), 3);
    let mut events = Vec::new();
    let outcome = reader.run(&mut |e| events.push(e.clone())).unwrap();
    assert_eq!(outcome, Outcome::Complete { committed: None });
    assert_eq!(files(&env.scratch()).len(), 1);
    let Event::End(end) = events.last().unwrap() else {
        panic!("{events:?}");
    };
    assert_eq!(end.sessions, 3);
    assert!(!env.home.join("index.sqlite").exists());
}

#[test]
fn a_protected_folder_the_person_keeps_is_read_straight_into_the_index_after_the_confirm() {
    let env = protected_env();
    let listing = protected_listing(&env);
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    let handle = reader.handle();
    let all = listing.all();
    let docs = env.docs();
    let mut events = Vec::new();
    let mut seen = 0;
    let outcome = reader
        .run(&mut |e| {
            events.push(e.clone());
            if let Event::Count(_) = e {
                seen += 1;
                if seen == 1 {
                    handle.confirm(all.clone());
                    env.corrected_at(&docs, "d2", 3, PNPM);
                }
            }
        })
        .unwrap();
    assert!(matches!(outcome, Outcome::Complete { committed: Some(_) }));
    assert_eq!(
        env.sessions(),
        ["a1", "a2", "a3", "d1", "d2"].map(str::to_owned).into()
    );
    assert!(!env.scratch().exists());
    let Event::End(end) = events.last().unwrap() else {
        panic!("{events:?}");
    };
    assert_eq!((end.sessions, end.files_done), (5, 5));
    let counts: Vec<&Count> = events
        .iter()
        .filter_map(|e| match e {
            Event::Count(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(counts.last().unwrap().files_total, 5);
    let config = fs::read_to_string(env.home.join("config.toml")).unwrap_or_default();
    assert!(!config.contains("Documents"));
}

#[test]
fn a_protected_folder_the_person_unticks_is_never_opened() {
    let env = protected_env();
    let listing = protected_listing(&env);
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    let handle = reader.handle();
    let kept = vec![env.profile("")];
    let docs = env.docs();
    let mut events = Vec::new();
    let mut seen = 0;
    let outcome = reader
        .run(&mut |e| {
            events.push(e.clone());
            if let Event::Count(_) = e {
                seen += 1;
                if seen == 1 {
                    handle.confirm(kept.clone());
                    env.corrected_at(&docs, "d2", 3, PNPM);
                }
            }
        })
        .unwrap();
    let Outcome::Complete {
        committed: Some(done),
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(done.excluded, [env.docs()]);
    assert_eq!(env.sessions(), ["a1", "a2", "a3"].map(str::to_owned).into());
    assert!(!env.scratch().exists());
    let Event::End(end) = events.last().unwrap() else {
        panic!("{events:?}");
    };
    assert_eq!(end.sessions, 3);
    let config = fs::read_to_string(env.home.join("config.toml")).unwrap();
    assert!(config.contains(&env.docs().display().to_string()));
}

#[test]
fn a_confirm_after_the_read_ended_still_reads_a_kept_protected_folder_and_skips_an_unticked_one() {
    let env = protected_env();
    let listing = protected_listing(&env);
    env.run(&listing);
    env.corrected_at(&env.docs(), "d2", 3, PNPM);
    let done = commit(&env.cfg, &listing, &listing.all()).unwrap();
    assert_eq!(done.sessions, 5);
    assert_eq!(
        env.sessions(),
        ["a1", "a2", "a3", "d1", "d2"].map(str::to_owned).into()
    );

    let other = protected_env();
    let listing = protected_listing(&other);
    other.run(&listing);
    other.corrected_at(&other.docs(), "d2", 3, PNPM);
    let done = commit(&other.cfg, &listing, &[other.profile("")]).unwrap();
    assert_eq!(done.sessions, 3);
    assert_eq!(
        other.sessions(),
        ["a1", "a2", "a3"].map(str::to_owned).into()
    );
}

#[test]
fn a_kept_protected_folder_with_recent_sessions_reopens_the_thirty_day_result() {
    let env = protected_env();
    env.corrected("", "a4", 40, PNPM);
    let listing = protected_listing(&env);
    let reader = Reader::start(&env.cfg, &listing).unwrap();
    let handle = reader.handle();
    let all = listing.all();
    let mut results = Vec::new();
    reader
        .run(&mut |e| {
            if let Event::ThirtyDays(t) = e {
                if results.is_empty() {
                    handle.confirm(all.clone());
                }
                results.push(t.corrections);
            }
        })
        .unwrap();
    assert_eq!(results, vec![3, 4]);
}
