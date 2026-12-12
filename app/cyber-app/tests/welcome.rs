#![allow(clippy::disallowed_methods)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cyber_app::loadout_edit::Person;
use cyber_app::welcome::{Probe, ReadState, Slot, Step};
use cyber_app::{State, view};
use cyber_core::hooks::AgentDirs;
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::Value;

const FAKE: &str = r#"#!/bin/sh
dir="$CYBER_HOME/fake"
echo "$@" >> "$dir/args.log"
case "$1 $2" in
  "--version "*) echo "cyber 1.0.0" ;;
  "onboard status") cat "$dir/status.json"; echo '{"event":"end"}' ;;
  "onboard detect") cat "$dir/detect.json"; echo '{"event":"end"}' ;;
  "onboard read")
    echo '{"event":"count","files_done":3,"files_total":9,"sessions":3,"corrections":2,"reached":"2026-11-02T09:00:00Z"}'
    echo '{"event":"repeated","id":1,"quote":"use pnpm, not npm","count":3,"last":"2026-12-08T10:00:00Z","agents":["claude-code"]}'
    if read line; then
      echo "$line" >> "$dir/stdin.log"
      echo '{"event":"confirmed","excluded":0,"sessions":9,"corrections":4}'
      echo '{"event":"end","outcome":"committed","files_done":9,"sessions":9,"corrections":4,"excluded":0}'
    fi
    ;;
  "onboard skip") echo '{"event":"end"}' ;;
  "onboard keep") echo '{"event":"end"}' ;;
  "onboard draft") echo '{"event":"estimate","calls":2,"command":["claude","-p"],"model":{"found":true,"looked_for":["claude"]}}'; echo '{"event":"end"}' ;;
esac
"#;

struct World {
    _tmp: tempfile::TempDir,
    user: PathBuf,
    home: PathBuf,
}

impl World {
    fn fake(&self) -> PathBuf {
        self.home.join("fake")
    }

    fn status(&self, line: &str) {
        fs::write(self.fake().join("status.json"), format!("{line}\n")).unwrap();
    }

    fn args(&self) -> Vec<String> {
        fs::read_to_string(self.fake().join("args.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn stdin(&self) -> Vec<String> {
        fs::read_to_string(self.fake().join("stdin.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let user = tmp.path().join("user");
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("fake")).unwrap();
    let bin = user.join(".local/bin/cyber");
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    fs::write(&bin, FAKE).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let detect = serde_json::json!({
        "event": "detect",
        "agents": [
            {
                "tool": "claude-code",
                "sessions": 6,
                "oldest": "2026-06-14T09:00:00Z",
                "newest": "2026-12-09T08:40:00Z",
                "dirs": [
                    {"path": "/sample/claude-a", "display": "~/claude-a", "profile": "default", "files": 4, "protected": false},
                    {"path": "/sample/claude-b", "display": "~/claude-b", "profile": "work", "files": 2, "protected": true}
                ]
            },
            {
                "tool": "codex",
                "sessions": 3,
                "oldest": "2026-08-02T09:00:00Z",
                "newest": "2026-12-08T17:10:00Z",
                "dirs": [
                    {"path": "/sample/codex", "display": "~/codex", "profile": "default", "files": 3, "protected": false}
                ]
            }
        ],
        "looked_in": []
    });
    fs::write(home.join("fake/detect.json"), format!("{detect}\n")).unwrap();
    World {
        _tmp: tmp,
        user,
        home,
    }
}

fn runtime(w: &World) -> Runtime<State> {
    let state = State {
        home: w.home.clone(),
        dirs: AgentDirs {
            user_home: Some(w.user.clone()),
            claude_config_dir: None,
            codex_home: Some(w.user.join(".codex")),
        },
        person: Person::present(),
        ..State::default()
    };
    let mut rt = Runtime::new(
        state,
        view,
        (1100.0, 720.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    let spec = cyber_app::spec();
    rt.on_key = spec.on_key;
    rt.poll = spec.poll;
    rt.frame(0.0);
    rt
}

fn frame(rt: &mut Runtime<State>) {
    rt.invalidate();
    rt.frame(1.0 / 60.0);
}

fn wait_for(rt: &mut Runtime<State>, what: &str, mut ok: impl FnMut(&mut State) -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        frame(rt);
        if ok(&mut rt.state) {
            return;
        }
        assert!(Instant::now() < until, "{what} never happened");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn settle(rt: &mut Runtime<State>) {
    wait_for(rt, "the step to finish moving", |s| {
        s.welcome_shown().is_none_or(|w| w.ready())
    });
}

fn step(s: &State) -> Option<Step> {
    match &s.welcome {
        Slot::Open(w) => Some(w.step),
        _ => None,
    }
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    frame(rt);
}

fn names(rt: &Runtime<State>) -> String {
    rt.accessibility_json().to_string()
}

fn open_at(w: &World, rt: &mut Runtime<State>, status: &str) {
    w.status(status);
    rt.state.ask_welcome(false);
    wait_for(rt, "the status answer", |s| !s.welcome_asking());
}

const NOT_STARTED: &str = r#"{"event":"status","state":"not_started","resume_at":"install","set_up":false,"declined":[]}"#;
const IN_PROGRESS: &str = r#"{"event":"status","state":"in_progress","step":"detect","resume_at":"detect","set_up":false,"declined":[]}"#;
const SKIPPED: &str =
    r#"{"event":"status","state":"skipped","resume_at":"install","set_up":false,"declined":[]}"#;
const DONE: &str =
    r#"{"event":"status","state":"done","resume_at":"schedule","set_up":true,"declined":[]}"#;
const SET_UP_BY_CLI: &str =
    r#"{"event":"status","state":"not_started","resume_at":"install","set_up":true,"declined":[]}"#;

#[test]
fn the_window_opens_on_welcome_when_setup_is_not_started_or_in_progress() {
    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, NOT_STARTED);
    assert_eq!(step(&rt.state), Some(Step::Hello));
    assert!(names(&rt).contains("Setup steps"));
    assert!(!names(&rt).contains("Sections"));

    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, IN_PROGRESS);
    assert_eq!(step(&rt.state), Some(Step::Detect));
}

#[test]
fn the_window_opens_on_home_when_setup_was_skipped_done_or_made_by_the_cli() {
    for status in [SKIPPED, DONE, SET_UP_BY_CLI] {
        let w = world();
        let mut rt = runtime(&w);
        open_at(&w, &mut rt, status);
        assert!(!rt.state.welcome_open(), "{status}");
        frame(&mut rt);
        assert!(!names(&rt).contains("Setup steps"), "{status}");
        assert_eq!(w.args().first().map(String::as_str), Some("onboard status"));
    }
}

#[test]
fn the_confirm_on_stdin_carries_only_the_ticked_folders() {
    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, NOT_STARTED);
    rt.state.welcome_primary();
    settle(&mut rt);
    assert_eq!(step(&rt.state), Some(Step::Install));
    wait_for(
        &mut rt,
        "the engine's version",
        |s| matches!(&s.welcome, Slot::Open(w) if w.engine.as_ref().is_some_and(|e| e.version.is_some())),
    );
    rt.state.welcome_primary();
    settle(&mut rt);
    assert_eq!(step(&rt.state), Some(Step::Detect));
    wait_for(&mut rt, "the read to start", |s| {
        matches!(&s.welcome, Slot::Open(w)
            if matches!(w.detect, Probe::Ready(_)) && matches!(w.read, ReadState::Running))
    });
    rt.state.welcome_toggle(1);
    frame(&mut rt);
    assert!(rt.state.welcome_primary());
    wait_for(&mut rt, "the confirm", |_| !w.stdin().is_empty());
    let sent: Value = serde_json::from_str(&w.stdin()[0]).unwrap();
    assert_eq!(
        sent,
        serde_json::json!({"confirm": ["/sample/claude-a", "/sample/codex"]})
    );
    assert_eq!(w.stdin().len(), 1);
}

#[test]
fn skip_setup_runs_skip_and_opens_home() {
    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, NOT_STARTED);
    assert!(rt.state.welcome_leave());
    frame(&mut rt);
    wait_for(&mut rt, "skip to run", |_| {
        w.args().iter().any(|a| a == "onboard skip")
    });
    assert!(!rt.state.welcome_open());
    frame(&mut rt);
    assert!(!names(&rt).contains("Setup steps"));
}

#[test]
fn skip_setup_on_detect_abandons_the_running_read_first() {
    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, IN_PROGRESS);
    wait_for(
        &mut rt,
        "the read to start",
        |s| matches!(&s.welcome, Slot::Open(w) if matches!(w.read, ReadState::Running)),
    );
    assert!(rt.state.welcome_leave());
    wait_for(&mut rt, "skip to run", |_| {
        w.args().iter().any(|a| a == "onboard skip")
    });
    let sent: Vec<Value> = w
        .stdin()
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(sent, vec![serde_json::json!({"abandon": true})]);
}

#[test]
fn a_second_press_during_the_step_motion_is_ignored() {
    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, NOT_STARTED);
    assert!(rt.state.welcome_primary());
    assert!(!rt.state.welcome_primary());
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(step(&rt.state), Some(Step::Install));
    assert!(
        !w.args().iter().any(|a| a == "onboard detect"),
        "{:?}",
        w.args()
    );
}

#[test]
fn return_presses_the_primary_on_hello_but_not_on_index() {
    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, NOT_STARTED);
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert_eq!(step(&rt.state), Some(Step::Install));

    let w = world();
    let mut rt = runtime(&w);
    let index = r#"{"event":"status","state":"in_progress","step":"index","resume_at":"index","set_up":false,"declined":[]}"#;
    open_at(&w, &mut rt, index);
    assert_eq!(step(&rt.state), Some(Step::Index));
    wait_for(
        &mut rt,
        "the read to end",
        |s| matches!(&s.welcome, Slot::Open(w) if w.reading.ended),
    );
    wait_for(
        &mut rt,
        "the estimate",
        |s| matches!(&s.welcome, Slot::Open(w) if w.estimate.is_some()),
    );
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(rt.state.welcome_open());
    assert_eq!(step(&rt.state), Some(Step::Index));
}

#[test]
fn escape_goes_back_one_step_and_not_from_hello_or_index() {
    let w = world();
    let mut rt = runtime(&w);
    open_at(&w, &mut rt, NOT_STARTED);
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert_eq!(step(&rt.state), Some(Step::Hello));
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    key(&mut rt, Key::Escape);
    settle(&mut rt);
    assert_eq!(step(&rt.state), Some(Step::Hello));
}
