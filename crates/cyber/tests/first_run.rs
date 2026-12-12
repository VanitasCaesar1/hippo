use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn cyber(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cyber"))
        .args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("CYBER_HOME", home.join(".cyber"))
        .env_remove("RUST_LOG")
        .env_remove("CLAUDE_CONFIG_DIR")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn home_with_history() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let project = home.path().join(".claude/projects/-work-example");
    fs::create_dir_all(&project).unwrap();
    fs::copy(
        format!("{FIXTURES}/claude-code/synthetic.jsonl"),
        project.join("synthetic.jsonl"),
    )
    .unwrap();
    home
}

#[test]
fn cyber_alone_before_setup_lists_what_it_found_and_writes_nothing() {
    let home = home_with_history();
    let out = cyber(home.path(), &[]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.contains("Claude Code  1 session"), "{said}");
    assert!(said.contains("~/.claude/projects"), "{said}");
    assert!(said.contains("cyber --yes"), "{said}");
    assert!(!home.path().join(".cyber").exists());
}

#[test]
fn with_no_history_it_says_where_it_looked() {
    let home = tempfile::tempdir().unwrap();
    let out = cyber(home.path(), &[]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.contains("No agent history found"), "{said}");
    assert!(said.contains("--add-root"), "{said}");
}

#[test]
fn every_command_before_setup_names_the_start() {
    let home = home_with_history();
    for args in [
        &["recall", "retry"][..],
        &["ingest"],
        &["fleet"],
        &["incidents"],
        &["show", "day"],
        &["config", "show"],
        &["dream"],
    ] {
        let out = cyber(home.path(), args);
        let said = text(&out);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {said}");
        assert!(
            said.contains("cyber is not set up yet") && said.contains("run cyber"),
            "{args:?}: {said}"
        );
    }
    let out = cyber(home.path(), &["doctor"]);
    assert!(text(&out).contains("config | problem | cyber is not set up yet"));
}

#[test]
fn start_yes_indexes_the_history_and_ends_on_the_overview() {
    let home = home_with_history();
    let out = cyber(home.path(), &["start", "--yes"]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(home.path().join(".cyber/config.toml").is_file());
    let config = fs::read_to_string(home.path().join(".cyber/config.toml")).unwrap();
    assert!(!config.contains("\nworkspace = "), "history only: {config}");
    assert!(said.contains("read 1 file in"), "{said}");
    assert!(said.contains("your last active day"), "{said}");
    assert!(said.contains("Try next"), "{said}");
    assert!(said.contains("cyber ask --sources-only"), "{said}");
    assert!(!said.to_lowercase().contains("unverified"), "{said}");

    let out = cyber(home.path(), &[]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.contains("Busiest sessions"), "{said}");
    let out = cyber(home.path(), &["start"]);
    assert!(text(&out).contains("cyber is already set up"));
}

#[test]
fn start_add_root_on_a_set_up_home_adds_the_root_only_with_yes() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let extra = home.path().join("elsewhere");
    fs::create_dir_all(&extra).unwrap();
    let root = extra.display().to_string();
    let config = || fs::read_to_string(home.path().join(".cyber/config.toml")).unwrap();

    let out = cyber(home.path(), &["start", "--add-root", &root]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(
        said.contains(&format!(
            "nothing added; run  cyber start --yes --add-root {root}"
        )),
        "{said}"
    );
    assert!(!config().contains(&root), "{}", config());

    let out = cyber(home.path(), &["start", "--yes", "--add-root", &root]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(
        said.contains(&format!("added {root} to transcript_roots")),
        "{said}"
    );
    assert!(config().contains(&root), "{}", config());

    let out = cyber(home.path(), &["start", "--yes", "--add-root", &root]);
    assert!(
        text(&out).contains(&format!("{root} is already in transcript_roots")),
        "{}",
        text(&out)
    );
}

#[test]
fn config_show_lists_every_setting_with_where_it_comes_from() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let set = cyber(
        home.path(),
        &["config", "set", "rules_budget_bytes", "1500", "--yes"],
    );
    assert!(set.status.success(), "{}", text(&set));

    let out = cyber(home.path(), &["config", "show"]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.contains("workspace: none"), "{said}");
    let line = |key: &str| {
        said.lines()
            .find(|l| l.split_whitespace().next() == Some(key))
            .unwrap_or_else(|| panic!("no {key} in {said}"))
            .to_owned()
    };
    assert!(line("rules_budget_bytes").ends_with("1500  (config.toml)"));
    assert!(line("dream_at").ends_with("03:30  (config.toml)"));
    assert!(line("reinject_every").ends_with("5  (default)"));
    assert!(line("model_command").contains("\"claude\""));
    for key in ["member", "share_lessons", "auto_keep", "scorecard_holdout"] {
        line(key);
    }
    assert!(!said.contains("guard.fail"), "history only: {said}");

    let out = cyber(home.path(), &["config", "show", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let budget = v["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "rules_budget_bytes")
        .unwrap();
    assert_eq!(budget["value"], "1500");
    assert_eq!(budget["from"], "config");
}

fn hook_state(home: &Path) -> Vec<Option<String>> {
    [".claude/settings.json", ".cyber/installed-hooks.json"]
        .iter()
        .map(|file| fs::read_to_string(home.join(file)).ok())
        .collect()
}

#[test]
fn start_on_a_set_up_home_writes_bin_path_and_changes_no_hook() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let out = cyber(home.path(), &["hooks", "install", "--agent", "claude-code"]);
    assert!(out.status.success(), "{}", text(&out));
    let bin_path = home.path().join(".cyber/bin-path");
    let settings = home.path().join(".claude/settings.json");
    let bin = fs::read_to_string(&bin_path).unwrap();
    let was = fs::read_to_string(&settings).unwrap();
    assert!(was.contains(bin.trim()), "{was}");
    fs::write(&settings, was.replace(bin.trim(), "/nowhere/cyber")).unwrap();
    let hooks = hook_state(home.path());
    assert!(hooks.iter().all(Option::is_some), "{hooks:?}");

    for stale in [None, Some("/nowhere/cyber\n")] {
        match stale {
            Some(text) => fs::write(&bin_path, text).unwrap(),
            None => {
                let _ = fs::remove_file(&bin_path);
            }
        }
        let out = cyber(home.path(), &["start"]);
        let said = text(&out);
        assert_eq!(out.status.code(), Some(0), "{said}");
        assert!(said.contains("cyber is already set up"), "{said}");
        let written = fs::read_to_string(&bin_path).unwrap();
        let named = Path::new(written.trim());
        assert!(named.is_absolute() && named.is_file(), "{written:?}");
        assert_eq!(hook_state(home.path()), hooks, "{said}");
    }
}

#[test]
fn help_lists_the_commands_in_groups() {
    let home = tempfile::tempdir().unwrap();
    let out = cyber(home.path(), &["--help"]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    let order = [
        "Start here:",
        "Every day:",
        "Notes and dreaming:",
        "Packs:",
        "Setup and checks:",
        "Run by cyber itself",
    ];
    let at: Vec<usize> = order.iter().map(|h| said.find(h).unwrap()).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{said}");
}

#[test]
fn doctor_passes_a_healthy_new_setup_and_sends_nothing() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let out = cyber(home.path(), &["doctor"]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(!said.contains("| problem |"), "{said}");
    if cfg!(target_os = "macos") {
        assert!(said.contains("launchd | ok | not set up yet"), "{said}");
    }
}

#[test]
fn init_creates_a_missing_notes_folder_with_a_starter_entry_note() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let ws = home.path().join("project");
    fs::create_dir(&ws).unwrap();
    let out = cyber(
        home.path(),
        &[
            "init",
            "--workspace",
            ws.to_str().unwrap(),
            "--notes-dir",
            "notes",
            "--entry-note",
            "notes/START HERE.md",
        ],
    );
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.contains("(it did not exist)"), "{said}");
    assert!(said.contains("a starter entry note"), "{said}");
    assert!(said.contains("run cyber ingest --full"), "{said}");
    let entry = fs::read_to_string(ws.join("notes/START HERE.md")).unwrap();
    assert!(entry.starts_with("---\ntype: policy\n"), "{entry}");
    let out = cyber(home.path(), &["context"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
}

#[test]
fn a_missing_model_cli_names_the_two_ways_out() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let out = cyber(
        home.path(),
        &[
            "config",
            "set",
            "model_command",
            "cyber-no-such-model-cli -p",
            "--yes",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let out = cyber(home.path(), &["ask", "retry backoff"]);
    let said = text(&out);
    assert!(
        said.contains("cyber-no-such-model-cli is not on PATH"),
        "{said}"
    );
    assert!(said.contains("install Claude Code"), "{said}");
}

#[test]
fn a_session_prefix_works_everywhere_and_any_indexed_session_resumes() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    for args in [&["show", "session", "stub"][..], &["xray", "stub"]] {
        let out = cyber(home.path(), args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", text(&out));
    }
    let out = cyber(home.path(), &["resume", "stub"]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.contains("claude --resume stub-1"), "{said}");
    assert!(said.contains("Picking up:"), "{said}");
    let out = cyber(home.path(), &["resume", "zzz"]);
    assert!(text(&out).contains("no indexed session zzz"));
}

#[test]
fn empty_results_name_the_next_step() {
    let home = home_with_history();
    let copy = home
        .path()
        .join(".claude/projects/-work-example/synthetic.jsonl");
    fs::File::options()
        .write(true)
        .open(copy)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_762_000_000))
        .unwrap();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let said = text(&cyber(home.path(), &["recall", "zebra quantum"]));
    assert!(said.contains("cyber ask --sources-only"), "{said}");
    let said = text(&cyber(home.path(), &["fleet"]));
    assert!(said.contains("No session today."), "{said}");
    assert!(said.contains("cyber show day 2026-"), "{said}");
}

#[test]
fn drop_missing_needs_full() {
    let home = home_with_history();
    let out = cyber(home.path(), &["ingest", "--drop-missing"]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
}

#[test]
fn a_full_ingest_refuses_to_drop_deleted_transcripts_and_changes_nothing() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    let index = home.path().join(".cyber/index.sqlite");
    assert!(index.is_file());
    fs::remove_file(
        home.path()
            .join(".claude/projects/-work-example/synthetic.jsonl"),
    )
    .unwrap();
    let before = fs::read(&index).unwrap();
    let out = cyber(home.path(), &["ingest", "--full"]);
    let said = text(&out);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("would drop 1 indexed session"), "{said}");
    assert!(said.contains("--drop-missing"), "{said}");
    assert_eq!(fs::read(&index).unwrap(), before);
}

#[test]
fn dream_without_a_notes_folder_exits_1_like_the_other_commands() {
    let home = home_with_history();
    assert!(cyber(home.path(), &["start", "--yes"]).status.success());
    for args in [
        &["dream"][..],
        &["dream", "--dry-run"],
        &["dream", "--pass", "verify"],
    ] {
        let out = cyber(home.path(), args);
        let said = text(&out);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {said}");
        assert!(said.contains("no notes folder yet"), "{args:?}: {said}");
    }
}
