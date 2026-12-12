use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use cyber_core::config::{Config, Workspace};
use cyber_core::onboard;
use serde_json::json;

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

const RULES: [(&str, &str); 2] = [
    ("01JF0000000000000000000051", "Use pnpm, never npm."),
    ("01JF0000000000000000000052", "Ask before pushing to main."),
];

struct Setup {
    _dir: tempfile::TempDir,
    base: PathBuf,
    ws: PathBuf,
}

impl Setup {
    fn new() -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(dir.path()).unwrap();
        let ws = base.join("ws");
        fs::create_dir_all(ws.join("notes")).unwrap();
        fs::write(ws.join("notes/START HERE.md"), "# Start here\n").unwrap();
        fs::create_dir_all(base.join("home/.claude/projects")).unwrap();
        fs::create_dir_all(base.join("elsewhere")).unwrap();
        let s = Setup {
            _dir: dir,
            base,
            ws,
        };
        let ws = s.ws.display().to_string();
        let out = s.run(
            &s.ws,
            &[
                "init",
                "--workspace",
                &ws,
                "--notes-dir",
                "notes",
                "--entry-note",
                "notes/START HERE.md",
            ],
            None,
        );
        assert!(out.status.success(), "{}", text(&out.stderr));
        s
    }

    fn cyber_home(&self) -> PathBuf {
        self.base.join("cyber")
    }

    fn run(&self, cwd: &Path, args: &[&str], stdin: Option<&str>) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_cyber"));
        cmd.args(args)
            .current_dir(cwd)
            .env("HOME", self.base.join("home"))
            .env("CYBER_HOME", self.cyber_home())
            .env("CODEX_HOME", self.base.join("codex"))
            .env("XDG_CONFIG_HOME", self.base.join("xdg/config"))
            .env("XDG_DATA_HOME", self.base.join("xdg/data"))
            .env("PATH", "/usr/bin:/bin")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("RUST_LOG");
        for m in MARKERS {
            cmd.env_remove(m);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        if let Some(t) = stdin {
            input.write_all(t.as_bytes()).unwrap();
        }
        drop(input);
        child.wait_with_output().unwrap()
    }

    fn keep(&self, id: &str, rule: &str, day: u32) {
        let record = json!({
            "protocol": "CYBER_V1",
            "id": id,
            "kind": "correction",
            "key": id,
            "terms": ["rule"],
            "title": rule,
            "rule": rule,
            "evidence": [],
            "seen": {"sessions": 3, "profiles": [], "first": "2026-11-01T00:00:00Z",
                "last": format!("2026-11-{day:02}T00:00:00Z")},
            "status": "kept",
            "created": "2026-11-01T00:00:00Z",
            "updated": "2026-11-02T00:00:00Z",
            "scope": "machine",
        });
        let dir = self.cyber_home().join("lessons");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{id}.json")), record.to_string()).unwrap();
    }

    fn start(&self, cwd: &Path, session: &str) -> String {
        let input = json!({"session_id": session, "cwd": cwd,
            "hook_event_name": "SessionStart", "source": "startup"});
        let out = self.run(cwd, &["hook", "session-start"], Some(&input.to_string()));
        assert!(out.status.success(), "{}", text(&out.stderr));
        text(&out.stdout)
    }

    fn config(&self) -> Config {
        Config::load_in(&self.cyber_home()).unwrap()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn unstamped(block: &str) -> String {
    block
        .trim_end_matches('\n')
        .split("\n\n")
        .filter(|part| !part.starts_with("session:"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[test]
fn the_preview_is_what_a_session_in_the_workspace_gets() {
    let s = Setup::new();
    for (n, (id, rule)) in RULES.iter().enumerate() {
        s.keep(id, rule, 5 + n as u32);
    }
    let cfg = s.config();
    let ws = Workspace::load(&cfg).unwrap();
    let preview = onboard::preview(&cfg, Some(&ws)).unwrap();
    let real = s.start(&s.ws, "w1");
    assert!(real.contains(RULES[0].1), "{real}");
    assert_eq!(unstamped(&real), unstamped(&preview.text));
    assert_eq!(preview.rules.len(), 2);
}

#[test]
fn the_preview_is_what_a_session_outside_the_workspace_gets() {
    let s = Setup::new();
    for (n, (id, rule)) in RULES.iter().enumerate() {
        s.keep(id, rule, 5 + n as u32);
    }
    let cfg = s.config();
    let preview = onboard::preview(&cfg, None).unwrap();
    let real = s.start(&s.base.join("elsewhere"), "e1");
    assert!(real.contains(RULES[1].1), "{real}");
    assert_eq!(real, preview.text);
}

#[test]
fn with_no_rule_kept_the_preview_adds_nothing_the_session_would_not() {
    let s = Setup::new();
    let cfg = s.config();
    let ws = Workspace::load(&cfg).unwrap();
    let preview = onboard::preview(&cfg, Some(&ws)).unwrap();
    assert!(!preview.text.contains("rules (kept"));
    let real = s.start(&s.ws, "w2");
    assert_eq!(unstamped(&real), unstamped(&preview.text));
}
