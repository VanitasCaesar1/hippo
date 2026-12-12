use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use cyber_core::index::Index;
use serde_json::{json, Value};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

const MARKERS: [&str; 12] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CODEX_SANDBOX",
    "CODEX_THREAD_ID",
    "OPENCODE",
    "OPENCODE_SESSION_ID",
    "AI_AGENT",
    "AGENT",
    "GEMINI_CLI",
    "CURSOR_AGENT",
    "COPILOT_CLI",
    "JUNIE_DATA",
];

const MODEL: &str = r###"#!/bin/sh
p=$(cat)
case "$p" in
*"## Proposed rule"*)
  printf '%s' '{"result":"{\"verdict\":\"confirm\",\"notes\":\"the same correction twice\",\"route_ok\":true}"}';;
*)
  printf '%s' '{"result":"[{\"n\":1,\"lesson\":true,\"title\":\"Use pnpm\",\"rule\":\"Use pnpm, never npm.\",\"scope\":\"machine\",\"note\":null,\"section\":null,\"route\":\"prose\",\"proposal\":null}]"}';;
esac
"###;

const LAUNCHCTL: &str = "#!/bin/sh\necho \"$@\" >> \"$HOME/launchctl.log\"\nexit 0\n";

const PNPM: &str = "no, use pnpm here, never npm";

struct Rig {
    _dir: tempfile::TempDir,
    base: PathBuf,
}

struct Run {
    code: Option<i32>,
    lines: Vec<Value>,
    stdout: String,
    stderr: String,
}

impl Run {
    fn last(&self) -> &Value {
        self.lines
            .last()
            .unwrap_or_else(|| panic!("no output: {}", self.stderr))
    }

    fn event(&self, name: &str) -> Option<&Value> {
        self.lines.iter().find(|l| l["event"] == name)
    }

    fn events(&self) -> Vec<&str> {
        self.lines
            .iter()
            .map(|l| l["event"].as_str().unwrap_or("?"))
            .collect()
    }
}

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Rig {
    fn new() -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(base.join("bin")).unwrap();
        executable(&base.join("bin/claude"), MODEL);
        executable(&base.join("bin/launchctl"), LAUNCHCTL);
        let rig = Rig { _dir: dir, base };
        rig.session(".claude", "r1", 1, PNPM);
        rig.session(".claude", "r2", 2, PNPM);
        rig.session(
            ".claude-work",
            "w1",
            3,
            "stop adding comments to the code please",
        );
        rig
    }

    fn home(&self) -> PathBuf {
        self.base.join("home")
    }

    fn cyber_home(&self) -> PathBuf {
        self.base.join("cyber")
    }

    fn profile(&self, name: &str) -> PathBuf {
        self.home().join(name).join("projects")
    }

    fn session(&self, profile: &str, id: &str, age_days: i64, said: &str) {
        let dir = self.profile(profile).join("-work-example");
        fs::create_dir_all(&dir).unwrap();
        let start = OffsetDateTime::now_utc() - Duration::days(age_days);
        let turns = [
            (
                "user",
                "Please set up the project dependencies for this repository",
            ),
            ("assistant", "Installing everything with npm install now"),
            ("user", said),
            ("assistant", "Understood, switching approach"),
        ];
        let mut text = String::new();
        let mut last = start;
        for (n, (role, body)) in turns.iter().enumerate() {
            last = start + Duration::seconds(n as i64 * 5);
            let content = if *role == "user" {
                json!(body)
            } else {
                json!([{"type": "text", "text": body}])
            };
            let line = json!({
                "type": role,
                "sessionId": id,
                "cwd": "/work/example",
                "timestamp": last.format(&Rfc3339).unwrap(),
                "message": {"role": role, "content": content},
            });
            text.push_str(&line.to_string());
            text.push('\n');
        }
        let path = dir.join(format!("{id}.jsonl"));
        fs::write(&path, text).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(last.into())
            .unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_cyber"));
        let path = format!("{}:/usr/bin:/bin", self.base.join("bin").display());
        cmd.args(args)
            .current_dir(&self.base)
            .env("HOME", self.home())
            .env("CYBER_HOME", self.cyber_home())
            .env("CODEX_HOME", self.base.join("codex"))
            .env("XDG_CONFIG_HOME", self.base.join("xdg/config"))
            .env("XDG_DATA_HOME", self.base.join("xdg/data"))
            .env("PATH", path)
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("RUST_LOG");
        for marker in MARKERS {
            cmd.env_remove(marker);
        }
        cmd
    }

    fn run(&self, args: &[&str], stdin: &str) -> Run {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let _ = input.write_all(stdin.as_bytes());
        drop(input);
        let out = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let lines = stdout
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        Run {
            code: out.status.code(),
            lines,
            stdout,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    fn json(&self, args: &[&str]) -> Run {
        let run = self.run(args, "");
        for line in run.stdout.lines() {
            assert!(
                serde_json::from_str::<Value>(line).is_ok(),
                "{args:?} printed a line that is not JSON: {line}"
            );
        }
        run
    }

    fn folders(&self) -> Vec<String> {
        let detect = self.json(&["onboard", "detect"]);
        detect.event("detect").unwrap()["agents"][0]["dirs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["path"].as_str().unwrap().to_owned())
            .collect()
    }

    fn read_all(&self) -> Run {
        let all = json!({ "confirm": self.folders() }).to_string();
        let run = self.run(&["onboard", "read"], &format!("{all}\n"));
        assert_eq!(run.code, Some(0), "{}", run.stdout);
        run
    }

    fn sessions(&self) -> BTreeSet<String> {
        match Index::open_read_only(&self.cyber_home()) {
            Ok(index) => index.session_hashes().unwrap().into_keys().collect(),
            Err(_) => BTreeSet::new(),
        }
    }

    fn drafted(&self) -> String {
        self.read_all();
        let run = self.json(&["onboard", "draft", "--calls", "2"]);
        assert_eq!(run.code, Some(0), "{}", run.stdout);
        let queue = self.json(&["onboard", "keep", "--list"]);
        queue.event("queue").unwrap()["waiting"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn state(&self) -> Value {
        self.json(&["onboard", "status"])
            .event("status")
            .unwrap()
            .clone()
    }

    fn settings(&self, profile: &str) -> bool {
        self.home().join(profile).join("settings.json").exists()
    }
}

#[test]
fn status_and_detect_print_json_and_write_nothing() {
    let rig = Rig::new();
    let status = rig.json(&["onboard", "status"]);
    assert_eq!(status.code, Some(0));
    assert_eq!(status.events(), ["status", "end"]);
    let line = status.event("status").unwrap();
    assert_eq!(line["state"], "not_started");
    assert_eq!(line["resume_at"], "install");
    assert_eq!(line["set_up"], false);
    assert_eq!(line["declined"], json!([]));

    let detect = rig.json(&["onboard", "detect"]);
    assert_eq!(detect.code, Some(0));
    assert_eq!(detect.events(), ["detect", "end"]);
    let line = detect.event("detect").unwrap();
    assert_eq!(line["sessions"], 3);
    assert_eq!(line["agents"][0]["tool"], "claude-code");
    assert_eq!(line["agents"][0]["dirs"].as_array().unwrap().len(), 2);
    assert!(line["oldest"].is_string() && line["newest"].is_string());
    assert!(line["index"]
        .as_str()
        .unwrap()
        .ends_with("cyber/index.sqlite"));
    assert_eq!(detect.last()["event"], "end");
    assert!(!rig.cyber_home().exists());
    assert!(!rig.home().join("launchctl.log").exists());
}

#[test]
fn a_confirm_on_stdin_leaves_out_the_unticked_folder() {
    let rig = Rig::new();
    let folders = rig.folders();
    let kept = rig.profile(".claude").display().to_string();
    let left = rig.profile(".claude-work").display().to_string();
    assert!(folders.contains(&kept) && folders.contains(&left));

    let run = rig.run(
        &["onboard", "read"],
        &format!("{}\n", json!({ "confirm": [kept] })),
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert!(run.event("count").is_some(), "{:?}", run.events());
    let confirmed = run.event("confirmed").unwrap();
    assert_eq!(confirmed["excluded"], json!([left]));
    assert!(run.event("thirty_days").is_some());
    let end = run.last();
    assert_eq!(end["event"], "end");
    assert_eq!(end["outcome"], "committed");
    assert_eq!(end["excluded"], json!([left]));
    assert_eq!(
        rig.sessions(),
        BTreeSet::from(["r1".to_owned(), "r2".to_owned()])
    );
    let config = fs::read_to_string(rig.cyber_home().join("config.toml")).unwrap();
    assert!(config.contains(&left), "{config}");
    assert!(!rig.cyber_home().join("onboard-scratch").exists());
    let state = rig.state();
    assert_eq!(state["state"], "in_progress");
    assert_eq!(state["step"], "index");
    let detect = rig.json(&["onboard", "detect"]);
    assert_eq!(detect.event("detect").unwrap()["sessions"], 2);
}

#[test]
fn an_abandon_leaves_no_scratch_index_or_config() {
    let rig = Rig::new();
    let run = rig.run(&["onboard", "read"], "{\"abandon\": true}\n");
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.last()["event"], "end");
    assert_eq!(run.last()["outcome"], "abandoned");
    assert!(run.event("confirmed").is_none());
    let home = rig.cyber_home();
    assert!(!home.join("onboard-scratch").exists());
    assert!(!home.join("index.sqlite").exists());
    assert!(!home.join("config.toml").exists());
    let state = rig.state();
    assert_eq!(state["state"], "skipped");
    assert_eq!(state["step"], "detect");
}

#[test]
fn closing_stdin_without_a_choice_abandons_the_read() {
    let rig = Rig::new();
    let run = rig.run(&["onboard", "read"], "");
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.last()["outcome"], "abandoned");
    assert!(!rig.cyber_home().join("onboard-scratch").exists());
    assert!(!rig.cyber_home().join("index.sqlite").exists());
}

#[test]
fn read_with_no_history_is_an_error_naming_the_folders_it_looked_in() {
    let rig = Rig::new();
    fs::remove_dir_all(rig.home().join(".claude")).unwrap();
    fs::remove_dir_all(rig.home().join(".claude-work")).unwrap();
    let detect = rig.json(&["onboard", "detect"]);
    assert_eq!(detect.event("detect").unwrap()["agents"], json!([]));
    assert!(!detect.event("detect").unwrap()["looked_in"]
        .as_array()
        .unwrap()
        .is_empty());
    let run = rig.json(&["onboard", "read"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.events(), ["error"]);
    assert!(run.last()["message"]
        .as_str()
        .unwrap()
        .contains("no agent history found"));
    assert!(!rig.cyber_home().exists());
}

#[test]
fn a_stdin_line_that_is_not_a_choice_is_ignored_and_said_so() {
    let rig = Rig::new();
    let mut stdin = String::from("not json\n");
    stdin.push_str(&json!({ "confirm": ["/nowhere"] }).to_string());
    stdin.push('\n');
    stdin.push_str(&json!({ "confirm": rig.folders() }).to_string());
    stdin.push('\n');
    let run = rig.run(&["onboard", "read"], &stdin);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let ignored: Vec<&Value> = run
        .lines
        .iter()
        .filter(|l| l["event"] == "ignored")
        .collect();
    assert_eq!(ignored.len(), 2, "{:?}", run.events());
    assert!(ignored[1]["reason"].as_str().unwrap().contains("/nowhere"));
    assert_eq!(run.last()["outcome"], "committed");
    assert_eq!(rig.sessions().len(), 3);
}

#[test]
fn draft_refuses_a_wrong_calls_and_streams_with_the_fake_model() {
    let rig = Rig::new();
    rig.read_all();

    let estimate = rig.json(&["onboard", "draft", "--estimate"]);
    assert_eq!(estimate.code, Some(0));
    assert_eq!(estimate.events(), ["estimate", "end"]);
    let line = estimate.event("estimate").unwrap();
    assert_eq!(line["calls"], 2);
    assert_eq!(line["groups"].as_array().unwrap().len(), 1);
    assert_eq!(line["groups"][0]["sessions"], 2);
    assert_eq!(line["model"]["found"], true);
    assert_eq!(line["command"][0], "claude");

    for wrong in ["1", "3", "0"] {
        let refused = rig.json(&["onboard", "draft", "--calls", wrong]);
        assert_eq!(refused.code, Some(1), "{wrong}");
        assert_eq!(refused.events(), ["error"], "{wrong}");
        assert!(
            refused.last()["message"]
                .as_str()
                .unwrap()
                .contains("the estimate is 2 model calls"),
            "{}",
            refused.stdout
        );
    }
    assert_eq!(rig.state()["step"], "index");
    assert!(rig
        .json(&["onboard", "keep", "--list"])
        .event("queue")
        .unwrap()["waiting"]
        .as_array()
        .unwrap()
        .is_empty());

    let run = rig.json(&["onboard", "draft", "--calls", "2"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.events(), ["drafted", "verdict", "end"]);
    let drafted = run.event("drafted").unwrap();
    assert_eq!(drafted["title"], "Use pnpm");
    assert_eq!(drafted["rule"], "Use pnpm, never npm.");
    let verdict = run.event("verdict").unwrap();
    assert_eq!(verdict["confirmed"], true);
    assert_eq!(verdict["reason"], "the same correction twice");
    let end = run.last();
    assert_eq!(end["confirmed"], 1);
    assert_eq!(end["rejected"], 0);
    assert_eq!(end["calls"], 2);
    assert_eq!(end["failed"], false);
    assert_eq!(end["stopped"], false);
    assert_eq!(rig.state()["step"], "keep");
}

#[test]
fn a_failing_model_ends_the_draft_with_an_end_line_and_a_non_zero_exit() {
    let rig = Rig::new();
    rig.read_all();
    executable(
        &rig.base.join("bin/claude"),
        "#!/bin/sh\ncat > /dev/null\necho model offline >&2\nexit 3\n",
    );
    let run = rig.json(&["onboard", "draft", "--calls", "2"]);
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert_eq!(run.events(), ["failed", "end"]);
    assert_eq!(run.last()["failed"], true);
    assert_eq!(rig.state()["step"], "draft");
}

#[test]
fn a_missing_model_is_reported_in_the_estimate_and_refuses_the_draft() {
    let rig = Rig::new();
    rig.read_all();
    fs::remove_file(rig.base.join("bin/claude")).unwrap();
    let estimate = rig.json(&["onboard", "draft", "--estimate"]);
    let model = &estimate.event("estimate").unwrap()["model"];
    assert_eq!(model["found"], false);
    assert_eq!(model["looked_for"], json!(["claude"]));
    let run = rig.json(&["onboard", "draft", "--calls", "2"]);
    assert_eq!(run.code, Some(1));
    assert!(run.last()["message"]
        .as_str()
        .unwrap()
        .contains("no model CLI found"));
}

#[test]
fn keep_edit_records_the_person_s_words_and_moves_on_to_deliver() {
    let rig = Rig::new();
    let id = rig.drafted();
    let queue = rig.json(&["onboard", "keep", "--list"]);
    let waiting = &queue.event("queue").unwrap()["waiting"];
    assert_eq!(waiting.as_array().unwrap().len(), 1);
    assert_eq!(waiting[0]["title"], "Use pnpm");
    assert_eq!(waiting[0]["sessions"], 2);
    assert!(!waiting[0]["evidence"].as_array().unwrap().is_empty());
    assert_eq!(queue.last()["waiting"], 1);

    let run = rig.json(&[
        "onboard",
        "keep",
        &id,
        "--edit",
        "Use pnpm always",
        "Always use pnpm.",
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.events(), ["decided", "end"]);
    let decided = run.event("decided").unwrap();
    assert_eq!(decided["kept"], true);
    assert_eq!(decided["edited"], true);
    assert_eq!(decided["waiting"], 0);
    assert_eq!(rig.state()["step"], "deliver");

    let preview = rig.json(&["onboard", "preview"]);
    assert_eq!(preview.code, Some(0));
    assert_eq!(preview.events(), ["preview", "end"]);
    let text = preview.event("preview").unwrap()["text"].as_str().unwrap();
    assert!(text.contains("Always use pnpm."), "{text}");
    assert_eq!(preview.last()["rules"], 1);
}

#[test]
fn keep_dismiss_and_keep_decide_one_rule_each() {
    let rig = Rig::new();
    let id = rig.drafted();
    let run = rig.json(&["onboard", "keep", &id, "--dismiss"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.event("decided").unwrap()["kept"], false);
    assert_eq!(run.last()["waiting"], 0);
    assert_eq!(rig.state()["step"], "deliver");
    let preview = rig.json(&["onboard", "preview"]);
    assert_eq!(preview.last()["rules"], 0);

    let rig = Rig::new();
    let id = rig.drafted();
    let run = rig.json(&["onboard", "keep", &id, "--keep"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let decided = run.event("decided").unwrap();
    assert_eq!(decided["kept"], true);
    assert_eq!(decided["edited"], false);
}

#[test]
fn keep_leave_goes_on_with_the_rules_still_waiting() {
    let rig = Rig::new();
    rig.drafted();
    let run = rig.json(&["onboard", "keep", "--leave"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.events(), ["end"]);
    assert_eq!(run.last()["waiting"], 1);
    assert_eq!(rig.state()["step"], "deliver");
    let queue = rig.json(&["onboard", "keep", "--list"]);
    assert_eq!(queue.last()["waiting"], 1);
}

#[test]
fn keep_with_a_bad_id_or_no_action_is_an_error() {
    let rig = Rig::new();
    let run = rig.json(&["onboard", "keep", "nope", "--keep"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.events(), ["error"]);
    assert!(run.last()["message"]
        .as_str()
        .unwrap()
        .contains("not a rule id"));
    let run = rig.json(&["onboard", "keep", "01JF0000000000000000000099", "--keep"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.events(), ["error"]);
    let run = rig.run(&["onboard", "keep", "01JF0000000000000000000099"], "");
    assert_eq!(run.code, Some(2));
    let run = rig.run(
        &[
            "onboard",
            "keep",
            "--list",
            "--keep",
            "01JF0000000000000000000099",
        ],
        "",
    );
    assert_eq!(run.code, Some(2));
}

#[test]
fn deliver_plan_writes_nothing_and_none_records_every_agent_as_declined() {
    let rig = Rig::new();
    rig.read_all();
    let plan = rig.json(&["onboard", "deliver", "--plan"]);
    assert_eq!(plan.code, Some(0), "{}", plan.stdout);
    assert_eq!(plan.events(), ["plan", "end"]);
    let agents = plan.event("plan").unwrap()["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 1);
    assert_eq!(agents[0]["agent"], "claude-code");
    assert_eq!(agents[0]["default"], true);
    assert_eq!(agents[0]["files"].as_array().unwrap().len(), 2);
    assert!(!rig.settings(".claude") && !rig.settings(".claude-work"));

    let none = rig.json(&["onboard", "deliver", "--none"]);
    assert_eq!(none.code, Some(0), "{}", none.stdout);
    assert_eq!(none.events(), ["delivered", "end"]);
    let delivered = none.event("delivered").unwrap();
    assert_eq!(delivered["chosen"], json!([]));
    assert_eq!(delivered["declined"], json!(["claude-code"]));
    assert!(!rig.settings(".claude") && !rig.settings(".claude-work"));
    let state = rig.state();
    assert_eq!(state["declined"], json!(["claude-code"]));
    assert_eq!(state["step"], "schedule");
}

#[test]
fn deliver_agent_installs_the_hooks_in_the_profiles_detect_kept_only() {
    let rig = Rig::new();
    let kept = rig.profile(".claude").display().to_string();
    let run = rig.run(
        &["onboard", "read"],
        &format!("{}\n", json!({ "confirm": [kept] })),
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let run = rig.json(&["onboard", "deliver", "--agent", "claude-code"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let delivered = run.event("delivered").unwrap();
    assert_eq!(delivered["chosen"], json!(["claude-code"]));
    assert_eq!(delivered["declined"], json!([]));
    assert!(rig.settings(".claude"));
    assert!(!rig.settings(".claude-work"));
    assert_eq!(rig.state()["step"], "schedule");
}

#[test]
fn deliver_refuses_an_agent_with_no_kept_sessions_and_an_unknown_name() {
    let rig = Rig::new();
    rig.read_all();
    let run = rig.json(&["onboard", "deliver", "--agent", "codex"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.events(), ["error"]);
    assert!(run.last()["message"].as_str().unwrap().contains("codex"));
    assert!(!rig.settings(".claude"));
    let run = rig.run(&["onboard", "deliver", "--agent", "emacs"], "");
    assert_eq!(run.code, Some(2));
    let run = rig.run(&["onboard", "deliver"], "");
    assert_eq!(run.code, Some(2));
}

#[test]
fn schedule_skip_finishes_without_installing_anything() {
    let rig = Rig::new();
    rig.read_all();
    let run = rig.json(&["onboard", "schedule", "--skip"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.events(), ["scheduled", "end"]);
    assert_eq!(run.event("scheduled").unwrap()["at"], Value::Null);
    assert_eq!(rig.state()["state"], "done");
    assert!(!rig.home().join("launchctl.log").exists());
    assert!(!rig.home().join("Library").exists());
}

#[test]
fn schedule_at_saves_the_time_and_installs_the_jobs_through_launchctl() {
    let rig = Rig::new();
    rig.read_all();
    let run = rig.json(&["onboard", "schedule", "--at", "04:15"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let scheduled = run.event("scheduled").unwrap();
    assert_eq!(scheduled["at"], "04:15");
    let config = fs::read_to_string(rig.cyber_home().join("config.toml")).unwrap();
    assert!(config.contains("dream_at = \"04:15\""), "{config}");
    assert_eq!(rig.state()["state"], "done");
    if cfg!(target_os = "macos") {
        let jobs = scheduled["jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 1, "{scheduled}");
        let plist = rig
            .home()
            .join("Library/LaunchAgents/dev.cyber.ingest.plist");
        assert!(plist.is_file());
        let log = fs::read_to_string(rig.home().join("launchctl.log")).unwrap();
        assert!(log.contains("bootstrap"), "{log}");
    } else {
        assert_eq!(scheduled["jobs"], json!([]));
    }
}

#[test]
fn schedule_refuses_a_time_that_is_not_hh_mm_and_needs_one_choice() {
    let rig = Rig::new();
    rig.read_all();
    for bad in ["25:00", "3:30", "noon"] {
        let run = rig.json(&["onboard", "schedule", "--at", bad]);
        assert_eq!(run.code, Some(1), "{bad}");
        assert_eq!(run.events(), ["error"], "{bad}");
        assert!(run.last()["message"].as_str().unwrap().contains("HH:MM"));
    }
    assert_ne!(rig.state()["state"], "done");
    assert_eq!(rig.run(&["onboard", "schedule"], "").code, Some(2));
    assert_eq!(
        rig.run(&["onboard", "schedule", "--at", "04:15", "--skip"], "")
            .code,
        Some(2)
    );
}

#[test]
fn skip_records_the_step_and_a_finished_home_refuses_it() {
    let rig = Rig::new();
    let run = rig.json(&["onboard", "skip"]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.events(), ["skipped", "end"]);
    assert_eq!(run.event("skipped").unwrap()["step"], "install");
    let state = rig.state();
    assert_eq!(state["state"], "skipped");
    assert_eq!(state["resume_at"], "install");
    assert!(!rig.cyber_home().join("index.sqlite").exists());
    assert!(!rig.cyber_home().join("config.toml").exists());

    rig.read_all();
    assert_eq!(rig.json(&["onboard", "schedule", "--skip"]).code, Some(0));
    let run = rig.json(&["onboard", "skip"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.events(), ["error"]);
    assert_eq!(rig.state()["state"], "done");
}

#[test]
fn an_error_is_one_json_error_line_and_a_non_zero_exit() {
    let rig = Rig::new();
    let run = rig.json(&["onboard", "draft", "--estimate"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.events(), ["error"]);
    assert!(!run.last()["message"].as_str().unwrap().is_empty());
    assert!(run.stderr.is_empty(), "{}", run.stderr);
    fs::create_dir_all(rig.cyber_home()).unwrap();
    fs::write(rig.cyber_home().join("onboard-state.json"), "not json").unwrap();
    let run = rig.json(&["onboard", "status"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.events(), ["error"]);
}

#[test]
fn every_onboard_command_ends_with_an_end_or_error_line() {
    let rig = Rig::new();
    for args in [
        &["onboard", "status"][..],
        &["onboard", "detect"],
        &["onboard", "keep", "--list"],
        &["onboard", "draft", "--estimate"],
        &["onboard", "deliver", "--plan"],
        &["onboard", "preview"],
    ] {
        let run = rig.json(args);
        let last = run.last()["event"].as_str().unwrap();
        assert!(["end", "error"].contains(&last), "{args:?}: {}", run.stdout);
        assert_eq!(run.code, Some(i32::from(last == "error")), "{args:?}");
    }
}

#[test]
fn cyber_with_no_terminal_and_no_yes_lists_what_it_found_and_writes_nothing() {
    let rig = Rig::new();
    let run = rig.run(&[], "");
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        run.stdout.contains("cyber is not set up yet"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.contains("Claude Code  3 sessions"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("cyber --yes"), "{}", run.stdout);
    assert!(!rig.cyber_home().exists());
}

#[test]
fn cyber_with_no_history_says_where_it_looked() {
    let rig = Rig::new();
    fs::remove_dir_all(rig.home().join(".claude")).unwrap();
    fs::remove_dir_all(rig.home().join(".claude-work")).unwrap();
    let run = rig.run(&[], "");
    assert_eq!(run.code, Some(0));
    assert!(
        run.stdout.contains("No agent history found"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("--add-root"), "{}", run.stdout);
    assert!(!rig.cyber_home().exists());
}

#[test]
fn cyber_yes_reaches_the_end_on_a_synthetic_home_without_drafting() {
    let rig = Rig::new();
    let run = rig.run(&["--yes"], "");
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    for step in [
        "1. Install",
        "2. Detect",
        "3. Index",
        "4. Draft",
        "5. Keep",
        "6. Deliver",
        "7. Schedule",
    ] {
        assert!(run.stdout.contains(step), "{step}: {}", run.stdout);
    }
    assert!(run.stdout.contains("Skipping the draft"), "{}", run.stdout);
    assert!(run.stdout.contains("Ready."), "{}", run.stdout);
    assert_eq!(rig.state()["state"], "done");
    assert_eq!(rig.sessions().len(), 3);
    assert!(rig.settings(".claude") && rig.settings(".claude-work"));
    let config = fs::read_to_string(rig.cyber_home().join("config.toml")).unwrap();
    assert!(config.contains("dream_at = \"03:30\""), "{config}");
    if cfg!(target_os = "macos") {
        assert!(rig
            .home()
            .join("Library/LaunchAgents/dev.cyber.ingest.plist")
            .is_file());
    }
    let digest = rig.run(&[], "");
    assert_eq!(digest.code, Some(0), "{}", digest.stderr);
    assert!(
        digest.stdout.contains("Busiest sessions"),
        "{}",
        digest.stdout
    );
    assert!(!digest.stdout.contains("first run"), "{}", digest.stdout);
}

#[test]
fn cyber_yes_draft_drafts_with_the_fake_model_and_leaves_the_rule_to_the_person() {
    let rig = Rig::new();
    let run = rig.run(&["--yes", "--draft"], "");
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(run.stdout.contains("Reviewer: confirmed"), "{}", run.stdout);
    assert!(
        run.stdout.contains("1 rule waits for you"),
        "{}",
        run.stdout
    );
    assert_eq!(rig.state()["state"], "done");
    let queue = rig.json(&["onboard", "keep", "--list"]);
    assert_eq!(queue.last()["waiting"], 1);
}

#[test]
fn cyber_draft_without_yes_is_refused_by_the_parser() {
    let rig = Rig::new();
    let run = rig.run(&["--draft"], "");
    assert_eq!(run.code, Some(2));
    assert!(!rig.cyber_home().exists());
    let run = rig.run(&["--yes", "status"], "");
    assert_eq!(run.code, Some(2));
}

#[test]
fn cyber_resumes_at_the_saved_step() {
    let rig = Rig::new();
    rig.read_all();
    assert_eq!(rig.state()["step"], "index");
    let run = rig.run(&["--yes"], "");
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(!run.stdout.contains("2. Detect"), "{}", run.stdout);
    assert!(run.stdout.contains("Finishing the read"), "{}", run.stdout);
    assert!(run.stdout.contains("4. Draft"), "{}", run.stdout);
    assert!(run.stdout.contains("Ready."), "{}", run.stdout);
    assert_eq!(rig.state()["state"], "done");
}

#[test]
fn a_skipped_home_is_resumed_by_yes_and_not_treated_as_set_up() {
    let rig = Rig::new();
    assert_eq!(rig.json(&["onboard", "skip"]).code, Some(0));
    let plain = rig.run(&[], "");
    assert!(plain.stdout.contains("not set up yet"), "{}", plain.stdout);
    let run = rig.run(&["--yes"], "");
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        run.stdout.contains("You left setup at the install step"),
        "{}",
        run.stdout
    );
    assert_eq!(rig.state()["state"], "done");
}

#[test]
fn a_home_set_up_by_cyber_start_keeps_showing_the_digest() {
    let rig = Rig::new();
    let start = rig.run(&["start", "--yes"], "");
    assert_eq!(start.code, Some(0), "{}{}", start.stdout, start.stderr);
    let run = rig.run(&[], "");
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(run.stdout.contains("Busiest sessions"), "{}", run.stdout);
    assert!(!run.stdout.contains("first run"), "{}", run.stdout);
}

#[test]
fn the_help_lists_the_onboard_commands_and_the_yes_flag() {
    let rig = Rig::new();
    let help = rig.run(&["--help"], "");
    assert!(help.stdout.contains("onboard"), "{}", help.stdout);
    assert!(help.stdout.contains("--yes"), "{}", help.stdout);
    let help = rig.run(&["onboard", "--help"], "");
    for sub in [
        "status", "detect", "read", "draft", "keep", "deliver", "schedule", "preview", "skip",
    ] {
        assert!(help.stdout.contains(sub), "{sub}: {}", help.stdout);
    }
}
