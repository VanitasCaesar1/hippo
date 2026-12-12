mod face;
mod steps;
mod terminal;

use std::io::{self, BufReader, IsTerminal};
use std::process::ExitCode;

use anyhow::Result;
use cyber_core::onboard::{self, Status};

pub use terminal::Options;

#[derive(clap::Subcommand)]
pub enum Command {
    #[command(about = "Where the first run stands, as one JSON line; writes nothing")]
    Status,
    #[command(
        about = "The agents, sessions and date span on this machine, as one JSON line; writes nothing"
    )]
    Detect,
    #[command(
        about = "Read the history into a scratch index, one JSON line per event on stdout; stdin takes {\"confirm\": [folders]} or {\"abandon\": true}"
    )]
    Read,
    #[command(
        about = "Print the estimate for drafting rules, or draft with the calls you were told; stdin takes {\"stop\": true}"
    )]
    Draft(face::DraftArgs),
    #[command(about = "List the rules waiting, or keep, edit or dismiss one")]
    Keep(face::KeepArgs),
    #[command(
        about = "Print the hooks each agent would get, or install them for the agents named"
    )]
    Deliver(face::DeliverArgs),
    #[command(about = "Schedule the night pass at a time, or schedule nothing")]
    Schedule(face::ScheduleArgs),
    #[command(about = "The start block a new session would get now, as one JSON line")]
    Preview,
    #[command(
        about = "Leave the first run here and remember where; the next cyber offers to resume"
    )]
    Skip,
}

pub fn run(command: Command) -> Result<ExitCode> {
    let ctx = steps::Ctx::from_env();
    Ok(face::run(&ctx, command))
}

fn set_up(ctx: &steps::Ctx) -> Result<bool> {
    Ok(match onboard::status(&ctx.home)? {
        Status::Done => true,
        Status::NotStarted => ctx.home.join("config.toml").exists(),
        Status::InProgress(_) | Status::Skipped(_) => false,
    })
}

pub fn bare(opts: Options) -> Result<ExitCode> {
    let ctx = steps::Ctx::from_env();
    if set_up(&ctx)? {
        return super::start::bare();
    }
    let stdin = io::stdin();
    let tty = io::stdout().is_terminal();
    let echo = !stdin.is_terminal();
    let interactive = !echo || opts.yes;
    let mut input = BufReader::new(stdin);
    let mut out = io::stdout();
    let mut io = terminal::Io {
        input: &mut input,
        out: &mut out,
        tty,
        echo,
    };
    if interactive {
        terminal::run(&ctx, &mut io, &opts)
    } else {
        terminal::describe(&ctx, &mut io)
    }
}
