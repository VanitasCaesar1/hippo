use std::path::Path;

use serde::Serialize;

use super::{RowAgent, RowState, StatusRow};
use crate::config::Config;
use crate::hooks::{transcript_folder, AgentDirs};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapKind {
    HookMissing,
    FolderOnly,
    Broken,
    RulesOnly,
    NotRead,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HookGap {
    pub agent: RowAgent,
    pub dir: Option<std::path::PathBuf>,
    pub row: String,
    pub sentence: String,
    pub menu: String,
    pub fix: String,
    pub command: Option<Vec<String>>,
}

pub fn row_key(row: &StatusRow) -> String {
    match (row.agent, &row.dir) {
        (RowAgent::ClaudeCode | RowAgent::Codex, Some(dir)) => {
            format!("{}:{}", row.agent.as_str(), dir.display())
        }
        _ => row.agent.as_str().to_owned(),
    }
}

pub fn found_dir(row: &StatusRow) -> Option<&Path> {
    match row.agent {
        RowAgent::ClaudeCode | RowAgent::Codex => row
            .file
            .as_deref()
            .and_then(Path::parent)
            .or(row.dir.as_deref()),
        _ => row.dir.as_deref(),
    }
}

pub fn shorten(path: &Path, user_home: Option<&Path>) -> String {
    match user_home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

pub fn row_label(row: &StatusRow, rows: &[StatusRow], user_home: Option<&Path>) -> String {
    let name = |r: &StatusRow| match (r.agent, &r.profile) {
        (RowAgent::ClaudeCode, Some(p)) => format!("{p} profile"),
        (a, _) => a.as_str().to_owned(),
    };
    let label = name(row);
    let shared = rows.iter().filter(|r| name(r) == label).count() > 1;
    match (&row.dir, shared) {
        (Some(dir), true) => format!("{label} ({})", shorten(dir, user_home)),
        _ => label,
    }
}

pub fn gap_texts(
    kind: GapKind,
    row: &str,
    agent: RowAgent,
    folder: &str,
    n: usize,
) -> (String, String, String) {
    let sessions = if n == 1 { "session" } else { "sessions" };
    let after = |what: &str| {
        if n > 0 {
            format!(", {n} {sessions} {what}")
        } else {
            String::new()
        }
    };
    let install = format!("run cyber hooks install --agent {}", agent.as_str());
    match kind {
        GapKind::HookMissing => (
            format!("{row}: no hook{}", after("without memory")),
            format!("{row}: sessions start without memory"),
            install,
        ),
        GapKind::FolderOnly => (
            format!("{row}: no hook{}", after("without memory")),
            format!("{row}: sessions start without memory"),
            format!("{install} from a shell where CLAUDE_CONFIG_DIR is {folder}"),
        ),
        GapKind::Broken => (
            format!("{row}: the hook's cyber is gone{}", after("without memory")),
            format!("{row}: hook points at a missing cyber"),
            install,
        ),
        GapKind::RulesOnly => (
            format!(
                "{row}: rules only{}",
                after("without the workspace's memory")
            ),
            format!("{row}: sessions get rules only"),
            install,
        ),
        GapKind::NotRead => (
            format!("{row}: hooked, but its sessions aren't read"),
            format!("{row}: sessions aren't read"),
            format!("add {folder} to transcript_roots in config.toml"),
        ),
    }
}

pub fn declined_agents(home: &Path, rows: &[StatusRow]) -> Vec<RowAgent> {
    crate::onboard::declined(home)
        .into_iter()
        .filter(|agent| {
            !rows.iter().any(|r| {
                r.agent == *agent
                    && matches!(
                        r.state,
                        RowState::Installed | RowState::RulesOnly | RowState::Plugin
                    )
            })
        })
        .collect()
}

pub fn fallback_gaps(rows: &[StatusRow], cfg: &Config, dirs: &AgentDirs) -> Vec<HookGap> {
    let user_home = dirs.user_home.as_deref();
    let declined = declined_agents(&cfg.home, rows);
    let mut out = Vec::new();
    for row in rows {
        if !matches!(
            row.agent,
            RowAgent::ClaudeCode | RowAgent::Codex | RowAgent::Gemini
        ) || declined.contains(&row.agent)
        {
            continue;
        }
        let found = transcript_folder(row.agent, found_dir(row), dirs);
        let resolved = transcript_folder(row.agent, row.dir.as_deref(), dirs);
        let shown = found
            .as_deref()
            .or(resolved.as_deref())
            .map(|f| shorten(f, user_home))
            .unwrap_or_default();
        let covered = |f: &Option<std::path::PathBuf>| {
            f.as_deref()
                .is_some_and(|f| crate::adapters::root_covers(cfg, user_home, f))
        };
        let kind = match row.state {
            RowState::Broken => Some(GapKind::Broken),
            RowState::Missing if row.on_at.is_some() => Some(GapKind::HookMissing),
            RowState::Installed | RowState::RulesOnly | RowState::Plugin => {
                let named = found.is_some() || resolved.is_some();
                (named && !covered(&found) && !covered(&resolved)).then_some(GapKind::NotRead)
            }
            _ => None,
        };
        let Some(kind) = kind else {
            continue;
        };
        let label = row_label(row, rows, user_home);
        let (sentence, menu, fix) = gap_texts(kind, &label, row.agent, &shown, 0);
        let command = (kind != GapKind::NotRead).then(|| {
            ["hooks", "install", "--agent", row.agent.as_str()]
                .map(String::from)
                .to_vec()
        });
        out.push(HookGap {
            agent: row.agent,
            dir: row.dir.clone(),
            row: row_key(row),
            sentence,
            menu,
            fix,
            command,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use time::OffsetDateTime;

    fn dirs() -> AgentDirs {
        AgentDirs {
            user_home: Some(PathBuf::from("/u")),
            claude_config_dir: None,
            codex_home: Some(PathBuf::from("/u/.codex")),
        }
    }

    fn row(agent: RowAgent, dir: &str, state: RowState) -> StatusRow {
        let claude = agent == RowAgent::ClaudeCode;
        StatusRow {
            agent,
            profile: claude.then(|| crate::hooks::profile_name(Path::new(dir))),
            dir: (!dir.is_empty()).then(|| PathBuf::from(dir)),
            file: Some(PathBuf::from(dir).join("settings.json")),
            state,
            notes: Vec::new(),
            on_at: None,
        }
    }

    fn on(mut r: StatusRow) -> StatusRow {
        r.on_at = Some(OffsetDateTime::UNIX_EPOCH);
        r
    }

    fn cfg() -> Config {
        Config::defaults_in(Path::new("/u/.cyber"))
    }

    fn gaps(rows: &[StatusRow]) -> Vec<HookGap> {
        fallback_gaps(rows, &cfg(), &dirs())
    }

    #[test]
    fn a_broken_row_gives_only_hook_missing_even_in_an_uncovered_folder() {
        let r = row(RowAgent::ClaudeCode, "/x/.claude", RowState::Broken);
        let got = gaps(&[r]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].sentence, "default profile: the hook's cyber is gone");
        assert_eq!(
            got[0].menu,
            "default profile: hook points at a missing cyber"
        );
        assert_eq!(got[0].fix, "run cyber hooks install --agent claude-code");
        assert_eq!(
            got[0].command.as_deref(),
            Some(&["hooks", "install", "--agent", "claude-code"].map(String::from)[..])
        );
        assert_eq!(got[0].row, "claude-code:/x/.claude");
    }

    #[test]
    fn a_missing_row_recorded_on_gives_one() {
        let r = on(row(RowAgent::Codex, "/u/.codex", RowState::Missing));
        let got = gaps(&[r]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].sentence, "codex: no hook");
        assert_eq!(got[0].menu, "codex: sessions start without memory");
        assert_eq!(got[0].row, "codex:/u/.codex");
    }

    #[test]
    fn a_never_hooked_missing_row_and_a_rules_only_row_in_a_covered_folder_give_none() {
        let never = row(RowAgent::ClaudeCode, "/u/.claude", RowState::Missing);
        let rules = row(RowAgent::ClaudeCode, "/u/.claude-work", RowState::RulesOnly);
        assert!(gaps(&[never, rules]).is_empty());
    }

    #[test]
    fn a_hooked_row_in_a_folder_no_root_covers_gives_hooked_not_read() {
        for state in [RowState::Installed, RowState::RulesOnly, RowState::Plugin] {
            let r = row(RowAgent::ClaudeCode, "/x/.claude", state);
            let got = gaps(&[r]);
            assert_eq!(got.len(), 1, "{state:?}");
            assert_eq!(
                got[0].sentence,
                "default profile: hooked, but its sessions aren't read"
            );
            assert_eq!(got[0].menu, "default profile: sessions aren't read");
            assert_eq!(
                got[0].fix,
                "add /x/.claude/projects to transcript_roots in config.toml"
            );
            assert_eq!(got[0].command, None);
        }
        let codex = row(RowAgent::Codex, "/elsewhere/codex", RowState::Installed);
        assert_eq!(gaps(&[codex]).len(), 1);
        let mut none = cfg();
        none.transcript_roots.clear();
        let gemini = row(RowAgent::Gemini, "", RowState::Installed);
        let got = fallback_gaps(&[gemini], &none, &dirs());
        assert_eq!(got.len(), 1);
        assert_eq!(
            got[0].fix,
            "add ~/.gemini/tmp to transcript_roots in config.toml"
        );
    }

    #[test]
    fn a_hooked_row_in_a_covered_folder_gives_none() {
        let claude = row(RowAgent::ClaudeCode, "/u/.claude", RowState::Installed);
        let codex = row(RowAgent::Codex, "/u/.codex", RowState::Installed);
        let gemini = row(RowAgent::Gemini, "", RowState::Installed);
        assert!(gaps(&[claude, codex, gemini]).is_empty());
    }

    #[test]
    fn excluded_off_not_a_profile_and_cursor_rows_give_none_in_an_uncovered_folder() {
        let mut off = row(RowAgent::ClaudeCode, "/x/.claude", RowState::Off);
        off.notes.push(crate::hooks::RowNote::HookStillInstalled);
        let rows = [
            row(RowAgent::ClaudeCode, "/x/.claude-a", RowState::Excluded),
            off,
            row(RowAgent::ClaudeCode, "/x/.claude-b", RowState::NotAProfile),
            on(row(RowAgent::Cursor, "", RowState::Broken)),
            row(RowAgent::Cursor, "", RowState::Installed),
            row(RowAgent::Codex, "/x/codex", RowState::Off),
        ];
        assert!(gaps(&rows).is_empty());
    }

    fn declined(agents: &[&str]) -> (tempfile::TempDir, Config) {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("cyber");
        std::fs::create_dir_all(&home).unwrap();
        let list: Vec<String> = agents.iter().map(|a| format!("\"{a}\"")).collect();
        std::fs::write(
            home.join("onboard-state.json"),
            format!(
                "{{\"step\": \"schedule\", \"skipped\": false, \"done\": false, \"declined\": [{}]}}\n",
                list.join(", ")
            ),
        )
        .unwrap();
        let cfg = Config::defaults_in(&home);
        (tmp, cfg)
    }

    #[test]
    fn a_declined_agent_opens_no_fallback_gap_and_the_others_still_do() {
        let (_tmp, cfg) = declined(&["codex"]);
        let codex = on(row(RowAgent::Codex, "/u/.codex", RowState::Missing));
        let broken = row(RowAgent::ClaudeCode, "/x/.claude", RowState::Broken);
        let rows = [codex, broken];
        let got = fallback_gaps(&rows, &cfg, &dirs());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].agent, RowAgent::ClaudeCode);
        assert_eq!(gaps(&rows).len(), 2);
    }

    #[test]
    fn a_declined_agent_whose_hooks_are_installed_counts_as_hooked_again() {
        let (_tmp, cfg) = declined(&["claude-code", "codex"]);
        let hooked = row(RowAgent::ClaudeCode, "/x/.claude", RowState::Installed);
        let missing = on(row(RowAgent::Codex, "/u/.codex", RowState::Missing));
        let rows = [hooked, missing];
        assert_eq!(declined_agents(&cfg.home, &rows), [RowAgent::Codex]);
        let got = fallback_gaps(&rows, &cfg, &dirs());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].agent, RowAgent::ClaudeCode);
    }

    #[test]
    fn rows_of_one_name_are_told_apart_by_their_folders() {
        let a = row(RowAgent::ClaudeCode, "/u/a/.claude", RowState::Broken);
        let b = row(RowAgent::ClaudeCode, "/x/b/.claude", RowState::Broken);
        let rows = [a, b];
        let got = fallback_gaps(&rows, &cfg(), &dirs());
        assert_eq!(
            got[0].sentence,
            "default profile (~/a/.claude): the hook's cyber is gone"
        );
        assert_eq!(
            got[1].sentence,
            "default profile (/x/b/.claude): the hook's cyber is gone"
        );
    }

    #[test]
    fn the_texts_follow_the_table() {
        let t = |k, n| gap_texts(k, "work profile", RowAgent::ClaudeCode, "~/.claude-work", n);
        assert_eq!(
            t(GapKind::HookMissing, 3),
            (
                "work profile: no hook, 3 sessions without memory".to_owned(),
                "work profile: sessions start without memory".to_owned(),
                "run cyber hooks install --agent claude-code".to_owned()
            )
        );
        assert_eq!(
            t(GapKind::HookMissing, 1).0,
            "work profile: no hook, 1 session without memory"
        );
        assert_eq!(
            t(GapKind::FolderOnly, 0).2,
            "run cyber hooks install --agent claude-code from a shell where CLAUDE_CONFIG_DIR is ~/.claude-work"
        );
        assert_eq!(
            t(GapKind::Broken, 2).0,
            "work profile: the hook's cyber is gone, 2 sessions without memory"
        );
        assert_eq!(
            t(GapKind::RulesOnly, 2),
            (
                "work profile: rules only, 2 sessions without the workspace's memory".to_owned(),
                "work profile: sessions get rules only".to_owned(),
                "run cyber hooks install --agent claude-code".to_owned()
            )
        );
        assert_eq!(
            t(GapKind::NotRead, 4).0,
            "work profile: hooked, but its sessions aren't read"
        );
    }

    #[test]
    fn a_profile_found_through_a_link_is_read_when_its_found_folder_is() {
        let mut r = row(
            RowAgent::ClaudeCode,
            "/u/dotfiles/claude",
            RowState::Installed,
        );
        r.file = Some(PathBuf::from("/u/.claude/settings.json"));
        assert!(gaps(&[r.clone()]).is_empty());
        r.file = Some(PathBuf::from("/x/.claude/settings.json"));
        r.dir = Some(PathBuf::from("/x/dotfiles/claude"));
        let got = gaps(&[r]);
        assert_eq!(got.len(), 1);
        assert_eq!(
            got[0].fix,
            "add /x/.claude/projects to transcript_roots in config.toml"
        );
    }
}
