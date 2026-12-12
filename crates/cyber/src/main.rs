mod cmd;

use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "cyber",
    version,
    about = "One brain, many agents. cyber reads everything they did, keeps your notes true, and briefs every new session.",
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[arg(
        help = "With no command, on a machine not set up: take every default (every agent's history and hooks, the night pass at 03:30) without asking"
    )]
    #[arg(long)]
    yes: bool,
    #[arg(help = "With --yes: also draft rules, sending the redacted turns to your own model")]
    #[arg(long, requires = "yes")]
    draft: bool,
}

const GROUPS: [(&str, &[&str]); 6] = [
    ("Start here", &["start", "setup", "detect"]),
    (
        "Every day",
        &[
            "ask",
            "recall",
            "fleet",
            "incidents",
            "xray",
            "show",
            "view",
            "resume",
            "brief",
            "chip",
            "skills",
            "loadout",
            "claude",
            "codex",
        ],
    ),
    (
        "Notes and dreaming",
        &[
            "context", "dream", "lessons", "stats", "review", "revert", "eval",
        ],
    ),
    ("Packs", &["add", "packs"]),
    (
        "Setup and checks",
        &[
            "init", "ingest", "config", "accept", "runners", "doctor", "schedule", "hooks",
            "guard", "mcp",
        ],
    ),
    (
        "Run by cyber itself (hooks, jobs and the desktop app call these)",
        &["hook", "session", "log", "onboard"],
    ),
];

fn grouped_help(cmd: &clap::Command) -> String {
    let about = |name: &str| {
        cmd.find_subcommand(name)
            .and_then(|c| c.get_about())
            .map(|a| a.to_string())
            .unwrap_or_default()
    };
    let width = GROUPS
        .iter()
        .flat_map(|(_, names)| names.iter())
        .map(|n| n.len())
        .max()
        .unwrap_or(0)
        .max(6);
    let mut out = String::new();
    for (title, names) in GROUPS {
        out.push_str(&format!("\n{title}:\n"));
        if title == "Start here" {
            out.push_str(&format!(
                "  {:<width$}  On its own: set up in seven steps (history, first rules, hooks, nightly job); once set up, show the last active day\n",
                cyber_core::names::PROGRAM
            ));
        }
        for name in names {
            out.push_str(&format!("  {name:<width$}  {}\n", about(name)));
        }
    }
    out.replace('{', "{{").replace('}', "}}")
}

#[derive(Subcommand)]
enum Command {
    #[command(
        about = "Find your agents' history and index it (history only); --yes skips the question"
    )]
    Start(cmd::start::Args),
    #[command(
        about = "Set cyber up: notes folder, every agent's hooks (or one with --agent), the first index; prints the steps, runs them with --yes"
    )]
    Setup(cmd::setup::Args),
    #[command(about = "Write $CYBER_HOME/config.toml and the workspace's .cyber/")]
    Init(cmd::init::Args),
    #[command(about = "Copy a pack into the workspace from git or a path, after a review")]
    Add(cmd::add::Args),
    #[command(about = "List the agent history on this machine, before anything is indexed")]
    Detect(cmd::detect::Args),
    #[command(about = "Index the transcripts under the transcript roots")]
    Ingest(cmd::ingest::Args),
    #[command(about = "Search every indexed transcript turn")]
    Recall(cmd::recall::Args),
    #[command(
        about = "Has any agent already solved this? Ranked sources, and an answer that cites them"
    )]
    Ask(cmd::ask::Args),
    #[command(
        about = "Today's sessions (live, stopped at a usage limit, finished) and headroom per profile"
    )]
    Fleet(cmd::fleet::Args),
    #[command(about = "Print the command that resumes a session, with a short handoff")]
    Resume(cmd::fleet::ResumeArgs),
    #[command(
        about = "What context a session was given and used, what it searched for, and its claims' evidence"
    )]
    Xray(cmd::xray::Args),
    #[command(
        about = "What went wrong, which agent did it, at which step, and why when a rule says so"
    )]
    Incidents(cmd::incidents::Args),
    #[command(about = "Print the context block an agent sees at session start")]
    Context(cmd::context::Args),
    #[command(
        about = "The start block for a new agent on a task: required and relevant notes, past sessions, kept rules"
    )]
    Brief(cmd::brief::Args),
    #[command(
        about = "Your instructions for a kind of work, from $CYBER_HOME/chips/: list them, show one, or write or undo one (write and undo are for you, at a terminal)"
    )]
    #[command(subcommand)]
    Chip(cmd::chip::Command),
    #[command(
        about = "The skills your agents have installed, and a switch for Claude Code's personal ones: list them, or turn one on or off, or undo it (set and undo are for you, at a terminal)"
    )]
    Skills(cmd::skills::Args),
    #[command(
        about = "Your groups of skills for a kind of work, from $CYBER_HOME/loadouts/ and instincts/: list them, or show what a loadout keeps and hides"
    )]
    #[command(subcommand)]
    Loadout(cmd::loadout::Command),
    #[command(
        about = "Start Claude Code with a loadout's personal skills on and the rest hidden for this run; every other argument goes to claude unchanged (cyber help claude shows this help)"
    )]
    Claude(cmd::launch::Args),
    #[command(
        about = "Start Codex with a loadout's user skills on and the rest hidden for this run; every other argument goes to codex unchanged (cyber help codex shows this help)"
    )]
    Codex(cmd::launch::Args),
    #[command(about = "Start or end a declared session record")]
    #[command(subcommand)]
    Session(cmd::session::Command),
    #[command(about = "Run as a Claude Code hook, reading the hook's JSON on stdin")]
    #[command(subcommand)]
    Hook(cmd::hook::Command),
    #[command(
        about = "Install, remove or check cyber's hooks in every agent's user-level settings (--workspace: a project copy)"
    )]
    #[command(subcommand)]
    Hooks(cmd::hooks::Command),
    #[command(
        about = "Show or change one setting in config.toml or cyber.toml; prints the change, writes it with --yes"
    )]
    #[command(subcommand)]
    Config(cmd::settings::Command),
    #[command(
        about = "The guard in each agent's pre-tool hook: check, test, install, allow, status"
    )]
    #[command(subcommand)]
    Guard(cmd::guard::Command),
    #[command(
        about = "Accept, on this machine, a loosened security setting that waits (needs you at a terminal)"
    )]
    Accept(cmd::accept::Args),
    #[command(about = "List the runners cyber's own model calls use; add, remove or migrate them")]
    Runners(cmd::runners::Args),
    #[command(
        about = "Print a session's turns, a proposal with its evidence, or a note's lint and receipts"
    )]
    #[command(subcommand)]
    Show(cmd::show::Command),
    #[command(
        about = "What the night's Morning, Brain and Guard show, as text or JSON (read-only)"
    )]
    #[command(subcommand)]
    View(cmd::view::Command),
    #[command(about = "Write the session log")]
    Log(cmd::log::Args),
    #[command(
        about = "The first run one step at a time as JSON lines, the face the desktop app drives: status, detect, read, draft, keep, deliver, schedule, preview, skip"
    )]
    #[command(subcommand)]
    Onboard(cmd::onboard::Command),
    #[command(about = "Check the setup and the last runs; exits 1 on any problem")]
    Doctor(cmd::doctor::Args),
    #[command(about = "Run the dreaming passes over the window once; exits 2 on failure")]
    Dream(cmd::dream::Args),
    #[command(
        about = "Corrections and repeated failures proposed as rules: list, scan, keep, dismiss"
    )]
    Lessons(cmd::lessons::Args),
    #[command(
        about = "Numbers to check cyber by on your own history: repeats of rules you already gave"
    )]
    #[command(subcommand)]
    Stats(cmd::stats::Command),
    #[command(about = "Mark applied dreaming changes as read and right (--ok)")]
    Review(cmd::review::Args),
    #[command(about = "Undo an applied dreaming change from its snapshot")]
    Revert(cmd::revert::Args),
    #[command(about = "Measure context, recall and dreaming on an eval set")]
    Eval(cmd::eval::Args),
    #[command(about = "Work with packs")]
    #[command(subcommand)]
    Packs(cmd::packs::Command),
    #[command(
        about = "Schedule ingest and dreaming: launchd jobs on macOS, cron or systemd lines to copy elsewhere"
    )]
    #[command(subcommand)]
    Schedule(cmd::schedule::Command),
    #[command(
        about = "Serve cyber's tools to any MCP client over stdio; `cyber mcp install` configures a client"
    )]
    Mcp(cmd::mcp::Args),
}

fn main() -> ExitCode {
    cyber_core::default_sigpipe();
    let person_umask = cyber_core::perms::private_umask();
    let mut command = Cli::command();
    let groups = grouped_help(&command);
    command = command.help_template(format!(
        "{{before-help}}{{about-with-newline}}\n{{usage-heading}} {{usage}}\n{groups}\nOptions:\n{{options}}{{after-help}}"
    ));
    let cli = Cli::from_arg_matches(&command.get_matches()).unwrap_or_else(|e| e.exit());
    let filter = if matches!(cli.command, Some(Command::Hook(_))) {
        EnvFilter::new("off")
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"))
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    let Some(command) = cli.command else {
        return finish(cmd::onboard::bare(cmd::onboard::Options {
            yes: cli.yes,
            draft: cli.draft,
        }));
    };
    let result = match command {
        Command::Start(args) => cmd::start::run(args),
        Command::Setup(args) => cmd::setup::run(args),
        Command::Init(args) => cmd::init::run(args),
        Command::Add(args) => cmd::add::run(args),
        Command::Detect(args) => cmd::detect::run(args),
        Command::Ingest(args) => cmd::ingest::run(args),
        Command::Recall(args) => cmd::recall::run(args),
        Command::Ask(args) => cmd::ask::run(args),
        Command::Fleet(args) => cmd::fleet::run(args),
        Command::Resume(args) => cmd::fleet::resume(args),
        Command::Xray(args) => cmd::xray::run(args),
        Command::Incidents(args) => cmd::incidents::run(args),
        Command::Context(args) => cmd::context::run(args),
        Command::Brief(args) => cmd::brief::run(args),
        Command::Chip(command) => cmd::chip::run(command),
        Command::Skills(args) => cmd::skills::run(args),
        Command::Loadout(command) => cmd::loadout::run(command),
        Command::Claude(args) => cmd::launch::run(cmd::launch::Which::Claude, args, person_umask),
        Command::Codex(args) => cmd::launch::run(cmd::launch::Which::Codex, args, person_umask),
        Command::Session(command) => cmd::session::run(command),
        Command::Hook(command) => return cmd::hook::run(command),
        Command::Hooks(command) => cmd::hooks::run(command),
        Command::Config(command) => cmd::settings::run(command),
        Command::Accept(args) => cmd::accept::run(args),
        Command::Guard(command) => cmd::guard::run(command),
        Command::Runners(args) => cmd::runners::run(args),
        Command::Show(command) => cmd::show::run(command),
        Command::View(command) => cmd::view::run(command),
        Command::Log(args) => cmd::log::run(args),
        Command::Onboard(command) => cmd::onboard::run(command),
        Command::Doctor(args) => cmd::doctor::run(args),
        Command::Dream(args) => return cmd::dream::run(args),
        Command::Lessons(args) => cmd::lessons::run(args),
        Command::Stats(command) => cmd::stats::run(command),
        Command::Review(args) => cmd::review::run(args),
        Command::Revert(args) => cmd::revert::run(args),
        Command::Eval(args) => cmd::eval::run(args),
        Command::Packs(command) => cmd::packs::run(command),
        Command::Schedule(command) => cmd::schedule::run(command),
        Command::Mcp(args) => cmd::mcp::run(args),
    };
    finish(result)
}

fn finish(result: anyhow::Result<ExitCode>) -> ExitCode {
    match result {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{}", error_text(&err));
            ExitCode::FAILURE
        }
    }
}

fn error_text(err: &anyhow::Error) -> String {
    cyber_core::packs::escape_block(&format!("{err:#}"))
}

#[cfg(test)]
mod tests {
    use super::{error_text, Cli, GROUPS};
    use clap::CommandFactory;

    #[test]
    fn help_groups_hold_every_command_once() {
        let cmd = Cli::command();
        let mut grouped: Vec<&str> = GROUPS.iter().flat_map(|(_, n)| n.iter().copied()).collect();
        grouped.sort_unstable();
        let before = grouped.len();
        grouped.dedup();
        assert_eq!(before, grouped.len(), "a command is in two groups");
        let mut all: Vec<&str> = cmd.get_subcommands().map(|c| c.get_name()).collect();
        all.sort_unstable();
        assert_eq!(grouped, all);
    }

    #[test]
    fn an_error_prints_without_terminal_control_sequences() {
        let err = anyhow::anyhow!("a\u{1b}]0;pwned\u{7}b\u{1b}[2J\u{202e}c\nnext\tline");
        let text = error_text(&err);
        assert_eq!(
            text,
            "a\\u{1b}]0;pwned\\u{7}b\\u{1b}[2J\\u{202e}c\nnext\tline"
        );
    }
}
