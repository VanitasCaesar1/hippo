pub mod accept;
pub mod add;
pub mod ask;
pub mod brief;
pub mod chip;
pub mod context;
pub mod detect;
pub mod doctor;
pub mod dream;
pub mod eval;
pub mod fleet;
pub mod guard;
pub mod hook;
pub mod hooks;
pub mod incidents;
pub mod ingest;
pub mod init;
pub mod launch;
pub mod lessons;
pub mod loadout;
pub mod log;
pub mod mcp;
pub mod onboard;
pub mod packs;
pub mod recall;
pub mod revert;
pub mod review;
pub mod runners;
pub mod schedule;
pub mod session;
pub mod settings;
pub mod setup;
pub mod show;
pub mod skills;
pub mod start;
pub mod stats;
pub mod view;
pub mod xray;

use anyhow::{bail, Result};
use cyber_core::config::{self, Config, Workspace};
use cyber_core::packs::install;

pub fn load() -> Result<(Config, Workspace)> {
    let config = Config::load()?;
    let workspace = Workspace::load(&config)?;
    Ok((config, workspace))
}

pub const RECEIPTS_LISTED: &str =
    "cyber view morning lists the changes applied overnight with their receipts, and cyber show note <path> lists a note's";

pub fn parse_id(text: &str, kind: &str, lists: &str) -> Result<ulid::Ulid> {
    text.parse().map_err(|_| {
        anyhow::anyhow!(
            "not a {kind} id: {text}; a {kind} id is 26 letters and digits, such as 01M6X6VZNTGPYXYWFBCW5RQFXH, and {lists}"
        )
    })
}

pub fn one_line(text: &str) -> String {
    visible(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub use cyber_view::text::visible;

pub fn short_id(id: &str, ids: &[String]) -> String {
    let chars: Vec<(usize, char)> = id.char_indices().collect();
    for n in 8..chars.len() {
        let prefix = &id[..chars[n].0];
        let shared = ids
            .iter()
            .any(|o| o != id && !o.contains("-agent-") && o.starts_with(prefix));
        if !shared {
            return prefix.to_owned();
        }
    }
    id.to_owned()
}

pub fn resolve_session(index: &cyber_core::index::Index, id: &str) -> Result<String> {
    if index.source(id)?.is_some() {
        return Ok(id.to_owned());
    }
    let mut found: Vec<String> = index
        .sources()?
        .into_keys()
        .filter(|k| k.starts_with(id) && !k.contains("-agent-"))
        .collect();
    found.sort();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => bail!(
            "no indexed session {id} (cyber fleet lists today's sessions, cyber show day <date> a day's)"
        ),
        n => bail!("{n} sessions start with {id}; {}", more_of_the_id(&found)),
    }
}

const CANDIDATES_SHOWN: usize = 5;

fn more_of_the_id(found: &[String]) -> String {
    let shown: Vec<String> = found
        .iter()
        .take(CANDIDATES_SHOWN)
        .map(|id| one_line(&short_id(id, found)))
        .collect();
    let more = match found.len().saturating_sub(CANDIDATES_SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!("give more of the id, such as {}{more}", shown.join(", "))
}

pub fn load_history() -> Result<(Config, Option<Workspace>)> {
    let config = Config::load()?;
    let workspace = Workspace::load_optional(&config)?;
    Ok((config, workspace))
}

pub fn load_for_write() -> Result<(Config, Workspace)> {
    let (config, workspace) = load()?;
    workspace.check_can_write()?;
    Ok((config, workspace))
}

pub fn load_recovered_for_write() -> Result<(Config, Workspace)> {
    let (_, workspace) = load()?;
    workspace.check_can_write()?;
    load_recovered()
}

pub fn load_recovered() -> Result<(Config, Workspace)> {
    let (config, workspace) = load()?;
    for line in install::recover(&workspace)? {
        println!("{line}");
    }
    Ok((config, workspace))
}

pub fn print_schedule_warning() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let (Some(home), Ok(exe)) = (config::user_home(), std::env::current_exe()) else {
        return;
    };
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    let agents = home.join("Library").join("LaunchAgents");
    if let Some(text) = install::schedule_warning(&agents, &exe) {
        println!("warning: {text}");
    }
}

pub fn write_bin_path() {
    let home = cyber_core::config::home();
    match cyber_core::hooks::chosen_binary(&home) {
        Ok((bin, warning)) => {
            match cyber_core::hooks::write_bin_path(&home, &bin) {
                Ok(true) => println!(
                    "wrote {} ({})",
                    cyber_core::hooks::bin_path_file(&home).display(),
                    bin.display()
                ),
                Ok(false) => {}
                Err(e) => eprintln!("cyber: could not write bin-path: {e}"),
            }
            if let Some(cyber_core::hooks::Warning::UnlinkedBinary { path }) = warning {
                println!(
                    "warning: bin-path and the hooks cyber installs name {}, which may be a versioned folder an upgrade removes; link it into ~/.local/bin",
                    path.display()
                );
            }
        }
        Err(e) => eprintln!("cyber: could not find this binary's path: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{more_of_the_id, short_id};

    #[test]
    fn an_ambiguous_prefix_lists_a_few_candidates_and_counts_the_rest() {
        let few: Vec<String> = ["demo-aaaa1111", "demo-bbbb2222"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            more_of_the_id(&few),
            "give more of the id, such as demo-aaa, demo-bbb"
        );
        let many: Vec<String> = (0..8).map(|n| format!("demo-session-{n}")).collect();
        assert_eq!(
            more_of_the_id(&many),
            "give more of the id, such as demo-session-0, demo-session-1, demo-session-2, demo-session-3, demo-session-4 and 3 more"
        );
        let hostile = vec!["demo-\u{1b}[2Jx".to_owned(), "demo-y".to_owned()];
        assert!(!more_of_the_id(&hostile).contains('\u{1b}'));
    }

    #[test]
    fn a_short_id_is_the_shortest_unique_prefix_of_eight_or_more() {
        let ids: Vec<String> = [
            "demo-t3-parent",
            "demo-t3-child1",
            "abcdef12-3456",
            "abcdef12-3456-agent-x",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(short_id("abcdef12-3456", &ids), "abcdef12");
        assert_eq!(short_id("demo-t3-parent", &ids), "demo-t3-p");
        assert_eq!(short_id("short", &ids), "short");
    }
}
