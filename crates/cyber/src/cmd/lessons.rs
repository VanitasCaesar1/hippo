use std::io::{self, Write};
use std::process::ExitCode;

use anyhow::{Context as _, Result};
use cyber_core::index::Index;
use cyber_core::lessons::{self, detect, draft, Lesson, State, Status};
use cyber_core::rollup::Rollup;
use serde_json::json;
use time::OffsetDateTime;
use ulid::Ulid;

use super::{load, load_for_write, visible};

#[derive(clap::Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct Args {
    #[command(subcommand)]
    command: Option<Command>,
    #[arg(help = "Print one JSON object")]
    #[arg(long)]
    json: bool,
    #[arg(help = "Every lesson, not only those waiting in the Inbox")]
    #[arg(long)]
    all: bool,
}

#[derive(clap::Subcommand)]
pub enum Command {
    #[command(about = "Run the lessons pass: find candidates, draft rules, review them")]
    Scan {
        #[arg(help = "Days to look back (1 to 30)")]
        #[arg(long, default_value_t = 7, value_parser = clap::value_parser!(u32).range(1..=30))]
        days: u32,
        #[arg(help = "Draft and review, but write no record")]
        #[arg(long)]
        dry_run: bool,
        #[arg(help = "Only list what the pass would draft: no model call, no write")]
        #[arg(long)]
        candidates: bool,
        #[arg(
            help = "Draft a route (guard, check or prose) for each kept lesson that has none: prints the estimate, runs with --yes"
        )]
        #[arg(long, conflicts_with_all = ["candidates", "dry_run"])]
        routes: bool,
        #[arg(help = "With --routes: the most model calls this run makes; run it again to go on")]
        #[arg(long, default_value_t = 200, requires = "routes")]
        max_calls: usize,
        #[arg(help = "With --routes: run it (without, only the estimate is printed)")]
        #[arg(long, requires = "routes")]
        yes: bool,
        #[arg(help = "Print one JSON object")]
        #[arg(long)]
        json: bool,
    },
    #[command(
        about = "Place every correction in your history into groups once: prints the estimate, runs with --yes"
    )]
    Backfill {
        #[arg(help = "The most match calls this run makes; run it again to go on")]
        #[arg(long, default_value_t = 200)]
        max_calls: usize,
        #[arg(help = "Run it (without, only the estimate is printed)")]
        #[arg(long)]
        yes: bool,
        #[arg(help = "Print one JSON object")]
        #[arg(long)]
        json: bool,
    },
    #[command(
        about = "Keep a pending rule: a workspace rule goes into its note (a receipt; cyber revert undoes it), a machine rule stays in cyber's home"
    )]
    Keep {
        #[arg(help = "The pending lesson to keep, as `cyber lessons` lists it")]
        id: String,
        #[arg(help = "The rule's text, edited")]
        #[arg(long)]
        text: Option<String>,
        #[arg(help = "The rule's title, edited")]
        #[arg(long)]
        title: Option<String>,
        #[arg(help = "Write a machine rule into its target note too, as a workspace rule")]
        #[arg(long)]
        note: bool,
    },
    #[command(
        about = "Take back a kept rule: a rule in a note is reverted out of it, a machine rule stops being given; a guard rule added from it leaves machine.toml (once accepted, removing it waits for cyber accept)"
    )]
    Undo {
        #[arg(help = "The kept lesson to take back, as `cyber lessons --all` lists it")]
        id: String,
    },
    #[command(about = "The agent memories cyber can read rules from, and whether each is on")]
    Sources {
        #[arg(
            help = "Turn a source on: cyber reads its rule lines at each scan and sends them to your lessons runner"
        )]
        #[arg(long, value_name = "ID")]
        on: Option<String>,
        #[arg(help = "Turn a source off")]
        #[arg(long, value_name = "ID", conflicts_with = "on")]
        off: Option<String>,
        #[arg(help = "Print one JSON object")]
        #[arg(long)]
        json: bool,
    },
    #[command(
        about = "Dismiss a pending lesson; it comes back only if it recurs in 2 more sessions, at least 14 days later"
    )]
    Dismiss {
        #[arg(help = "The lesson to dismiss, as `cyber lessons` lists it")]
        id: String,
        #[arg(help = "For a shared lesson: wrong, duplicate (with --of) or not-for-us")]
        #[arg(long)]
        reason: Option<String>,
        #[arg(help = "With --reason duplicate: the shared lesson this one repeats (L-…)")]
        #[arg(long)]
        of: Option<String>,
    },
    #[command(about = "Put a dismissed lesson back to waiting, as Undo in the app does")]
    Restore {
        #[arg(help = "The dismissed lesson to put back, as `cyber lessons --all` lists it")]
        id: String,
    },
    #[command(
        about = "Share your lessons with the team's Inbox: shows each file first and asks (you, at a terminal)"
    )]
    Share,
    #[command(
        about = "Retire the pending lessons read from agents' memory files: lists them, retires them with --yes (you, at a terminal)"
    )]
    RetireSources {
        #[arg(help = "Retire them (without, only lists them)")]
        #[arg(long)]
        yes: bool,
    },
    #[command(
        about = "Add the lesson marker to bullets kept before 0.6.0; prints each, writes with --yes (cyber revert undoes it)"
    )]
    Markers {
        #[arg(help = "Write the markers (without, only prints each bullet)")]
        #[arg(long)]
        yes: bool,
    },
    #[command(about = "Propose a rule (or with --note, a new note) from an Ask answer")]
    Propose {
        #[arg(long, required_unless_present = "miss")]
        question: Option<String>,
        #[arg(long, required_unless_present = "miss")]
        answer: Option<String>,
        #[arg(
            help = "A search of the notes that found nothing, as `<session>:<turn>` (from `cyber xray`): a rule saying where it is found"
        )]
        #[arg(long, conflicts_with_all = ["question", "answer", "note"])]
        miss: Option<String>,
        #[arg(help = "A new note instead of a rule")]
        #[arg(long)]
        note: bool,
        #[arg(help = "Print one JSON object")]
        #[arg(long)]
        json: bool,
    },
}

const WHEN: &[time::format_description::FormatItem<'static>] =
    time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]");

fn local_time(t: OffsetDateTime) -> String {
    t.to_offset(cyber_core::usage::local_offset_at(t))
        .format(WHEN)
        .unwrap_or_default()
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(crate) fn agent_may_decide(cfg: &cyber_core::config::Config, id: &str) -> Result<()> {
    if lessons::keeper() != lessons::Keeper::Agent {
        return Ok(());
    }
    let id = parse_id(id)?;
    if lessons::was_asked(&cfg.home, id, OffsetDateTime::now_utc()) {
        return Ok(());
    }
    anyhow::bail!(
        "{id}: cyber did not ask the person about this rule in the last 24 hours, and an agent may only record their answer. Keep or dismiss it yourself in a terminal."
    )
}

fn parse_id(text: &str) -> Result<Ulid> {
    super::parse_id(
        text,
        "lesson",
        "cyber lessons --all lists the lessons (a shared one is L- and its id)",
    )
}

pub fn run(args: Args) -> Result<ExitCode> {
    match args.command {
        None => list(args.json, args.all),
        Some(Command::Scan {
            days,
            dry_run,
            candidates,
            routes,
            max_calls,
            yes,
            json,
        }) => {
            if routes {
                return scan_routes(max_calls, yes, json);
            }
            if candidates {
                return list_candidates(days, json);
            }
            scan(days, dry_run, json)
        }
        Some(Command::Backfill {
            max_calls,
            yes,
            json,
        }) => backfill(max_calls, yes, json),
        Some(Command::Keep {
            id,
            text,
            title,
            note,
        }) => {
            if id.starts_with("L-") {
                let (cfg, ws) = load_for_write()?;
                let kept = lessons::keep_shared(
                    &cfg,
                    &ws,
                    &id,
                    title.as_deref(),
                    text.as_deref(),
                    OffsetDateTime::now_utc(),
                )?;
                println!(
                    "{}",
                    &format!(
                        "{id}: kept in {} (receipt {}; cyber revert {} undoes it)",
                        visible(&kept.proposal.note.display().to_string()),
                        kept.receipt.id,
                        kept.receipt.id
                    )
                );
                return Ok(ExitCode::SUCCESS);
            }
            let cfg = cyber_core::config::Config::load()?;
            let ws = match cfg.workspace {
                Some(_) => Some(load_for_write()?.1),
                None => None,
            };
            agent_may_decide(&cfg, &id)?;
            let kept = lessons::keep_rule(
                &cfg,
                ws.as_ref(),
                parse_id(&id)?,
                title.as_deref(),
                text.as_deref(),
                note,
                OffsetDateTime::now_utc(),
            )?;
            match &kept.note {
                Some(path) => println!("{}", &format!("{id}: kept in {} (receipt {}; cyber revert {} undoes it)",
                    visible(&path.display().to_string()),
                    kept.receipt,
                    kept.receipt)),
                None => println!(
                    "{id}: kept as a machine rule: every agent session on this machine gets it (receipt {})",
                    kept.receipt
                ),
            }
            for line in &kept.replaced {
                println!("  {}", visible(line));
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Sources { on, off, json }) => sources(on, off, json),
        Some(Command::Undo { id }) => {
            let cfg = cyber_core::config::Config::load()?;
            let applied = lessons::get(&cfg.home, parse_id(&id)?)
                .is_ok_and(|l| l.applied.is_some() || l.other.contains_key("applied"));
            if applied {
                if let Some(why) = cyber_core::accept::person_refusal(
                    "cyber lessons undo of a lesson whose guard rule was added",
                ) {
                    anyhow::bail!(why);
                }
            }
            let ws = match cfg.workspace {
                Some(_) => Some(load_for_write()?.1),
                None => None,
            };
            let line = lessons::undo(&cfg, ws.as_ref(), parse_id(&id)?, OffsetDateTime::now_utc())?;
            println!("{}", visible(&line));
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Dismiss { id, reason, of }) if id.starts_with("L-") => {
            let (cfg, ws) = load_for_write()?;
            lessons::dismiss_shared(
                &cfg,
                &ws,
                &id,
                reason.as_deref(),
                of.as_deref(),
                OffsetDateTime::now_utc(),
            )?;
            println!(
                "{id}: dismissed{}; your decision is in .cyber/inbox/{id}/ for the team to pull",
                reason
                    .map(|r| format!(" as {}", visible(&r)))
                    .unwrap_or_default()
            );
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Share) => share(),
        Some(Command::RetireSources { yes }) => retire_sources(yes),
        Some(Command::Markers { yes }) => markers(yes),
        Some(Command::Dismiss { id, reason, of }) => {
            if reason.is_some() || of.is_some() {
                anyhow::bail!(
                    "--reason and --of apply only to a shared lesson (L-…); a lesson of yours is dismissed without them"
                );
            }
            let (cfg, _) = load_for_write()?;
            agent_may_decide(&cfg, &id)?;
            let id = parse_id(&id)?;
            lessons::dismiss(&cfg, id, OffsetDateTime::now_utc())?;
            println!(
                "{id}: dismissed; proposed again only if it comes back in {} more sessions, after {} days",
                lessons::DISMISSED_SESSIONS,
                lessons::DISMISSED_DAYS
            );
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Restore { id }) => {
            let (cfg, _) = load_for_write()?;
            agent_may_decide(&cfg, &id)?;
            let id = parse_id(&id)?;
            lessons::restore(&cfg, id, OffsetDateTime::now_utc())?;
            println!("{id}: waiting again");
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Propose {
            question,
            answer,
            miss,
            note,
            json,
        }) => {
            let (cfg, ws) = load()?;
            let lesson = match miss {
                Some(m) => {
                    let (session, turn) = m
                        .rsplit_once(':')
                        .and_then(|(s, t)| Some((s.to_owned(), t.parse::<u32>().ok()?)))
                        .ok_or_else(|| anyhow::anyhow!("--miss takes <session>:<turn>"))?;
                    draft::propose_miss(&cfg, &ws, &session, turn)?
                }
                None => draft::propose(
                    &cfg,
                    &ws,
                    question.as_deref().unwrap_or_default(),
                    answer.as_deref().unwrap_or_default(),
                    note,
                )?,
            };
            if json {
                println!("{}", serde_json::to_string(&lesson)?);
            } else if lesson.status == Status::Pending {
                println!(
                    "Sent to the Inbox for you to keep: {} ({})",
                    visible(&lesson.title),
                    lesson.id
                );
            } else {
                println!(
                    "The reviewer rejected it ({}): {}",
                    lesson.id,
                    lesson
                        .review
                        .as_ref()
                        .map(|r| visible(&r.notes))
                        .unwrap_or_default()
                );
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn scan_routes(max_calls: usize, yes: bool, as_json: bool) -> Result<ExitCode> {
    let (cfg, ws) = if yes { load_for_write()? } else { load()? };
    let estimate = lessons::routes_estimate(&cfg)?;
    if !yes {
        if as_json {
            println!(
                "{}",
                serde_json::to_string(&json!({ "estimate": estimate }))?
            );
        } else if estimate.lessons == 0 {
            println!("every kept lesson has a route");
        } else {
            println!(
                "{} no route yet. That is at most {} and {} (at most {} this run).",
                if estimate.lessons == 1 {
                    "1 kept lesson has".to_owned()
                } else {
                    format!("{} kept lessons have", estimate.lessons)
                },
                count(estimate.draft_calls_max, "drafting call", "drafting calls"),
                count(estimate.reviews_max, "review", "reviews"),
                count(max_calls, "model call", "model calls")
            );
            println!("Run `cyber lessons scan --routes --yes` to draft them. Nothing about what sessions are given changes.");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let run = lessons::scan_routes(&cfg, &ws, max_calls)?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string(&json!({
                "estimate": estimate,
                "routed": run.routed.iter().map(lesson_json).collect::<Vec<_>>(),
                "left": run.left,
                "model_calls": run.model_calls,
                "notes": run.notes,
            }))?
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "routed {} with {}",
        count(run.routed.len(), "lesson", "lessons"),
        count(run.model_calls, "model call", "model calls")
    );
    for l in &run.routed {
        println!("  {} {}", l.id, visible(&l.title));
        for line in route_lines(l) {
            println!("    {}", visible(&line));
        }
    }
    if run.left > 0 {
        println!(
            "{} left: run `cyber lessons scan --routes --yes` again to go on",
            count(run.left, "lesson is", "lessons are")
        );
    }
    for note in &run.notes {
        println!("  ! {}", visible(note));
    }
    Ok(ExitCode::SUCCESS)
}

fn guard_words(g: &lessons::GuardProposal) -> String {
    let mut parts = Vec::new();
    if let Some(c) = &g.command {
        parts.push(format!("command = {}", json!(c)));
    }
    for (key, value) in [
        ("args", &g.args),
        ("match", &g.r#match),
        ("unless", &g.unless),
        ("path", &g.path),
    ] {
        if let Some(v) = value {
            parts.push(format!("{key} = '{v}'"));
        }
    }
    if let Some(r) = &g.repo {
        parts.push(format!("repo = {}", json!(r)));
    }
    parts.push(format!("action = \"{}\"", g.action));
    parts.join(", ")
}

fn built_check(l: &Lesson) -> Option<(&'static str, String)> {
    let check = l.proposal.as_ref()?.check.as_ref()?;
    let (file, _) = lessons::checks::template(&check.kind, &check.ecosystem)?;
    let text = lessons::route::validate_check(check).ok()?;
    Some((file, text))
}

fn route_lines(l: &Lesson) -> Vec<String> {
    let mut out = Vec::new();
    let Some(route) = &l.route else {
        return out;
    };
    let proposal = l.proposal.as_ref();
    match route {
        lessons::Route::Guard => {
            let replay = proposal
                .and_then(|p| p.replay.as_ref())
                .map(|r| format!(" · {}", lessons::route::replay_line(r)))
                .unwrap_or_default();
            out.push(format!("route: guard{replay}"));
            if let Some(g) = proposal.and_then(|p| p.guard.as_ref()) {
                out.push(format!("guard rule: {}", guard_words(g)));
            }
        }
        lessons::Route::Check => {
            let check = proposal.and_then(|p| p.check.as_ref());
            match (check, built_check(l)) {
                (Some(c), Some((file, text))) => {
                    out.push(format!(
                        "route: check · {} ({}) → {file}; the line stays",
                        c.kind, c.ecosystem
                    ));
                    out.extend(text.lines().map(|t| format!("  {t}")));
                    if let Some(page) = lessons::checks::page(&c.kind) {
                        out.push(format!("see {page}"));
                    }
                }
                _ => out.push("route: check".to_owned()),
            }
        }
        lessons::Route::Prose => {
            out.push("route: prose".to_owned());
            if let Some(why) = &l.why {
                out.push(format!("why: {why}"));
            }
        }
        lessons::Route::Unknown(raw) => out.push(format!("route: {raw}")),
    }
    out
}

fn lesson_json(l: &Lesson) -> serde_json::Value {
    let mut value = serde_json::to_value(l).unwrap_or_default();
    if let Some((file, text)) = built_check(l) {
        let page = l
            .proposal
            .as_ref()
            .and_then(|p| p.check.as_ref())
            .and_then(|c| lessons::checks::page(&c.kind));
        value["built_check"] = json!({ "file": file, "text": text, "page": page });
    }
    if let Some(r) = l.proposal.as_ref().and_then(|p| p.replay.as_ref()) {
        value["replay_line"] = json!(lessons::route::replay_line(r));
    }
    value
}

fn retire_sources(yes: bool) -> Result<ExitCode> {
    let (cfg, _) = if yes { load_for_write()? } else { load()? };
    if yes {
        if let Some(why) = cyber_core::accept::person_refusal("cyber lessons retire-sources") {
            anyhow::bail!(why);
        }
    }
    let now = OffsetDateTime::now_utc();
    let found = lessons::retire_sources(&cfg.home, !yes, now)?;
    let mut out = io::stdout().lock();
    if found.is_empty() {
        writeln!(out, "no pending lessons came from agents' memory files")?;
        return Ok(ExitCode::SUCCESS);
    }
    for l in &found {
        writeln!(
            out,
            "{} {}: {}",
            l.id,
            visible(l.links.source.as_deref().unwrap_or_default()),
            visible(&l.title)
        )?;
    }
    if yes {
        writeln!(
            out,
            "retired {} {}; kept lessons are unchanged",
            found.len(),
            if found.len() == 1 {
                "lesson"
            } else {
                "lessons"
            }
        )?;
    } else {
        writeln!(out, "run cyber lessons retire-sources --yes to retire them")?;
    }
    Ok(ExitCode::SUCCESS)
}

fn share() -> Result<ExitCode> {
    use cyber_core::lessons::team;
    let (mut cfg, ws) = load_for_write()?;
    if !team::enabled(&ws) {
        anyhow::bail!(
            "the shared Inbox is not on for this workspace on this machine: [team] inbox = \"shared\" in .cyber/cyber.toml, accepted with cyber accept"
        );
    }
    if let Some(why) = cyber_core::accept::person_refusal("cyber lessons share") {
        anyhow::bail!(why);
    }
    let member = match cfg.member.clone() {
        Some(m) => m,
        None => {
            let suggested = team::suggested_handle(&ws.root);
            print!(
                "Your handle in the team's files (letters, digits, - and _){}: ",
                suggested
                    .as_deref()
                    .map(|s| format!(" [{s}]"))
                    .unwrap_or_default()
            );
            io::stdout().flush()?;
            let mut line = String::new();
            io::stdin().read_line(&mut line)?;
            let line = line.trim();
            let handle = if line.is_empty() {
                suggested.unwrap_or_default()
            } else {
                line.to_owned()
            };
            if !cyber_core::settings::valid_handle(&handle) {
                anyhow::bail!("{handle:?} is not a handle: letters, digits, - and _, at most 32");
            }
            handle
        }
    };
    let lessons = lessons::shareable(&cfg, &ws)?;
    println!("{}", team::consent(&member));
    if lessons.is_empty() {
        println!("No lesson of yours can be shared yet; later ones are shared by each scan once you say yes.");
    }
    for l in &lessons {
        for path in team::planned_files(&ws, &member, l) {
            println!(
                "  {}",
                visible(
                    &path
                        .strip_prefix(&ws.root)
                        .unwrap_or(&path)
                        .display()
                        .to_string()
                )
            );
        }
        println!("      {}: {}", visible(&l.title), visible(&l.rule));
    }
    print!("{} [y/N] ", team::CONSENT_QUESTION);
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if !matches!(answer.trim(), "y" | "Y" | "yes") {
        println!("nothing shared");
        return Ok(ExitCode::SUCCESS);
    }
    let dirs =
        lessons::share_with_consent(&mut cfg, &ws, &member, &lessons, OffsetDateTime::now_utc())?;
    println!(
        "shared {} lessons; share_lessons = \"rules\" and member = \"{member}\" are in config.toml. Read git status before you commit.",
        dirs.len()
    );
    Ok(ExitCode::SUCCESS)
}

fn markers(yes: bool) -> Result<ExitCode> {
    let (cfg, ws) = load_for_write()?;
    let plans = lessons::plan_markers(&cfg, &ws)?;
    if plans.is_empty() {
        println!("every kept lesson's bullet has its marker");
        return Ok(ExitCode::SUCCESS);
    }
    for p in &plans {
        println!("{}", visible(&p.note.display().to_string()));
        println!("- {}", visible(p.old.trim_end()));
        println!("+ {}", visible(p.new.trim_end()));
    }
    if !yes {
        println!("nothing written; add --yes to write these (each gets a receipt; cyber revert undoes it)");
        return Ok(ExitCode::SUCCESS);
    }
    let receipts = lessons::write_markers(&ws, &plans, OffsetDateTime::now_utc())?;
    println!("{} markers written", receipts.len());
    Ok(ExitCode::SUCCESS)
}

fn list_shared(out: &mut impl Write, ws: &cyber_core::config::Workspace) -> Result<()> {
    use cyber_core::lessons::team;
    for e in team::entries(ws) {
        let seen = e.seen_words();
        writeln!(
            out,
            "{} {:<10} seen by {:<20} {}",
            e.dirs[0],
            e.kind.as_str(),
            if seen.is_empty() {
                "-".to_owned()
            } else {
                seen
            },
            visible(&e.title)
        )?;
        writeln!(out, "    {}", visible(&e.rule))?;
        writeln!(
            out,
            "    reviewer: {} (as written in lesson-{}.json{})",
            visible(&e.verdict),
            visible(&e.worded_by),
            e.worded_committer
                .as_deref()
                .map(|c| format!(", pushed by {}", visible(c)))
                .unwrap_or_default()
        )?;
        for (member, title) in &e.also {
            writeln!(
                out,
                "    also worded by {}: {}",
                visible(member),
                visible(title)
            )?;
        }
        for d in &e.decisions {
            let verdict = match d.verdict {
                team::Verdict::Keep => "kept".to_owned(),
                team::Verdict::Dismiss => format!(
                    "dismissed{}",
                    d.reason
                        .as_deref()
                        .map(|r| format!(" as {}", visible(r)))
                        .unwrap_or_default()
                ),
            };
            let by = match &d.committer {
                Some(c) => format!("{} (pushed by {})", visible(&d.by), visible(c)),
                None => format!("{} (not committed yet)", visible(&d.by)),
            };
            writeln!(out, "    {verdict} by {by} {}", d.at.date())?;
        }
        if e.state == team::State::Crossed {
            writeln!(out, "    crossed: kept and dismissed; talk it over")?;
        }
    }
    Ok(())
}

fn list(as_json: bool, all: bool) -> Result<ExitCode> {
    if !as_json {
        if let Ok((_, ws)) = load() {
            if cyber_core::lessons::team::enabled(&ws) {
                let mut out = io::stdout().lock();
                writeln!(out, "Shared Inbox (.cyber/inbox/):")?;
                list_shared(&mut out, &ws)?;
                writeln!(out, "Yours:")?;
            }
        }
    }
    let (cfg, _) = load()?;
    let items: Vec<Lesson> = if all {
        lessons::list(&cfg.home)?
    } else {
        lessons::pending(&cfg.home)?
    };
    let state = State::load(&cfg.home);
    let store = lessons::groups::Store::load(&cfg.home).unwrap_or_default();
    let mut out = io::stdout().lock();
    if as_json {
        writeln!(
            out,
            "{}",
            serde_json::to_string(&json!({
                "lessons": items.iter().map(lesson_json).collect::<Vec<_>>(),
                "last_scan": state,
            }))?
        )?;
        return Ok(ExitCode::SUCCESS);
    }
    if items.is_empty() {
        writeln!(out, "no lessons waiting")?;
    }
    let from_memory = items
        .iter()
        .filter(|l| l.status == Status::Pending && l.links.source.is_some())
        .count();
    if from_memory > 0 {
        writeln!(out, "{}", lessons::retire_sources_hint(from_memory))?;
    }
    for l in &items {
        let target = l.target.as_ref().map_or(String::new(), |t| {
            let section = t
                .section
                .as_deref()
                .map(|s| format!(" › {}", visible(s)))
                .unwrap_or_default();
            format!(
                " → {}{}{section}",
                if t.new { "new note " } else { "" },
                visible(&t.note.display().to_string())
            )
        });
        writeln!(
            out,
            "{} {:<10} {:<9} seen in {} sessions: {}{target}",
            l.id,
            l.kind.as_str(),
            l.status.as_str(),
            l.seen.sessions,
            visible(&l.title)
        )?;
        writeln!(out, "    {}", visible(&l.rule))?;
        for line in route_lines(l) {
            writeln!(out, "    {}", visible(&line))?;
        }
        let support: std::collections::BTreeSet<&str> = l
            .links
            .group
            .and_then(|g| store.get(g))
            .into_iter()
            .flat_map(|g| &g.members)
            .filter_map(|m| m.memory.as_ref())
            .map(|m| m.source.as_str())
            .collect();
        if !support.is_empty() && l.links.source.is_none() {
            writeln!(
                out,
                "    also in agents' memory: {}",
                visible(&support.into_iter().collect::<Vec<_>>().join(", "))
            )?;
        }
    }
    if let Some(s) = state {
        writeln!(
            out,
            "last scan: {} · {} read · {}{}",
            s.at.map(local_time).unwrap_or_default(),
            count(s.sessions, "session", "sessions"),
            count(s.model_calls, "model call", "model calls"),
            s.error
                .map(|e| format!(" · failed: {}", visible(&e)))
                .unwrap_or_default()
        )?;
    }
    Ok(ExitCode::SUCCESS)
}

fn sources(on: Option<String>, off: Option<String>, as_json: bool) -> Result<ExitCode> {
    use cyber_core::lessons::memory;
    use cyber_core::settings::{self, Op};
    let mut cfg = cyber_core::config::Config::load()?;
    let found = memory::discover(&cyber_core::hooks::AgentDirs::from_env());
    for (id, turn_on) in on
        .iter()
        .map(|i| (i, true))
        .chain(off.iter().map(|i| (i, false)))
    {
        if !found.iter().any(|s| &s.id == id) {
            anyhow::bail!("no source {id} on this machine; `cyber lessons sources` lists them");
        }
        let (add, remove) = if turn_on {
            ("memory_sources", "memory_sources_off")
        } else {
            ("memory_sources_off", "memory_sources")
        };
        for (key, op) in [(remove, Op::Remove(id.clone())), (add, Op::Add(id.clone()))] {
            let listed = match key {
                "memory_sources" => cfg.remember.memory_sources.contains(id),
                _ => cfg.remember.memory_sources_off.contains(id),
            };
            let wanted = matches!(op, Op::Add(_));
            if listed != wanted {
                settings::apply(&settings::plan(&cfg.home, key, &op)?)?;
            }
        }
        cfg = cyber_core::config::Config::load()?;
        println!(
            "{id}: {}",
            if turn_on {
                "on; the next scan reads its rule lines"
            } else {
                "off"
            }
        );
    }
    if on.is_some() || off.is_some() {
        return Ok(ExitCode::SUCCESS);
    }
    let domain = cyber_core::runners::plan(&cfg).ok().and_then(|p| {
        p.runner(cyber_core::runners::Role::Lessons)
            .map(|r| r.data_domain.clone())
    });
    if as_json {
        let rows: Vec<serde_json::Value> = found
            .iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "tool": s.tool,
                    "account": s.account,
                    "files": s.files.len(),
                    "kind": s.kind,
                    "state": memory::state(&cfg, &s.id),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string(&json!({"sources": rows, "sent_to": domain}))?
        );
        return Ok(ExitCode::SUCCESS);
    }
    if found.is_empty() {
        println!("no agent memories found on this machine");
        return Ok(ExitCode::SUCCESS);
    }
    for s in &found {
        let what = match s.kind {
            memory::Kind::Rules => "rules file",
            memory::Kind::FeedbackMemory => "feedback memories, written by agents",
        };
        println!(
            "{:<10} {}  ({}, {} file{})",
            memory::state(&cfg, &s.id).as_str(),
            s.id,
            what,
            s.files.len(),
            if s.files.len() == 1 { "" } else { "s" }
        );
    }
    println!(
        "A source that is on is read at each scan, read-only; its rule lines go to your lessons runner{} to join groups, where they support a rule your own corrections start but never start one.",
        domain.map(|d| format!(" ({d})")).unwrap_or_default()
    );
    println!("Turn one on with `cyber lessons sources --on <id>`, in a terminal: an agent cannot.");
    Ok(ExitCode::SUCCESS)
}

fn backfill(max_calls: usize, yes: bool, as_json: bool) -> Result<ExitCode> {
    let (cfg, ws) = load_for_write()?;
    let estimate = lessons::backfill_estimate(&cfg)?;
    if !yes {
        if as_json {
            println!(
                "{}",
                serde_json::to_string(&json!({ "estimate": estimate }))?
            );
        } else {
            let e = &estimate;
            println!(
                "{} corrections in your history are not in a group yet: the pre-filter places {}, {} need the model.",
                e.corrections, e.local, e.need_model
            );
            println!(
                "That is {} match calls (at most {} this run), then at most {} drafting calls and {} reviews.",
                e.match_calls,
                max_calls.min(e.match_calls),
                e.draft_calls_max,
                e.reviews_max
            );
            println!("Run `cyber lessons backfill --yes` to place them.");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let scanned = lessons::scan_with(
        &cfg,
        &ws,
        &lessons::ScanOptions {
            days: 7,
            dry_run: false,
            backfill: true,
            max_calls,
            places: cyber_core::hooks::AgentDirs::from_env(),
        },
    )?;
    let s = &scanned.state;
    if as_json {
        println!(
            "{}",
            serde_json::to_string(&json!({
                "estimate": estimate,
                "state": s,
                "confirmed": scanned.confirmed,
                "notes": scanned.notes,
            }))?
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "placed {} corrections with {} match calls; {} drafted, {} confirmed into the Inbox; {} model calls in all",
        s.placed, s.match_calls, s.drafted, s.confirmed, s.model_calls
    );
    if s.left > 0 {
        println!(
            "{}",
            &format!(
                "{} corrections are left: run `cyber lessons backfill --yes` again to go on",
                s.left
            )
        );
    }
    for note in &scanned.notes {
        println!("  {}", visible(note));
    }
    Ok(ExitCode::SUCCESS)
}

fn scan(days: u32, dry_run: bool, as_json: bool) -> Result<ExitCode> {
    let (cfg, ws) = load_for_write()?;
    let result = lessons::scan(&cfg, &ws, days, dry_run);
    let scanned = match result {
        Ok(s) => s,
        Err(err) => {
            if !dry_run {
                let state = State {
                    at: Some(OffsetDateTime::now_utc()),
                    days,
                    error: Some(err.to_string()),
                    ..State::default()
                };
                let _ = state.save(&cfg.home);
            }
            return Err(err.into());
        }
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string(&json!({
                "state": scanned.state,
                "confirmed": scanned.confirmed,
                "notes": scanned.notes,
            }))?
        );
        return Ok(ExitCode::SUCCESS);
    }
    let s = &scanned.state;
    println!(
        "read {} sessions over {} days: {} candidates, {} drafted, {} confirmed into the Inbox, {} model calls{}",
        s.sessions,
        s.days,
        s.candidates,
        s.drafted,
        s.confirmed,
        s.model_calls,
        if dry_run { " (dry run: nothing written)" } else { "" }
    );
    for l in &scanned.confirmed {
        println!("  + {} {}", l.kind.as_str(), visible(&l.title));
    }
    for n in &scanned.notes {
        println!("  ! {}", visible(n));
    }
    let failed = scanned
        .notes
        .iter()
        .filter(|n| n.starts_with("drafting failed"))
        .count();
    if s.drafted == 0 && failed > 0 && failed == s.model_calls {
        eprintln!(
            "every drafting call failed ({failed}); the first: {}",
            scanned
                .notes
                .iter()
                .find(|n| n.starts_with("drafting failed"))
                .map_or("", String::as_str)
        );
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

fn list_candidates(days: u32, as_json: bool) -> Result<ExitCode> {
    let (cfg, _) = load()?;
    let index = Index::open(&cfg.home, false)?;
    let rollup = Rollup::open(&cfg.home)?.context("no rollup; run cyber ingest")?;
    let now = OffsetDateTime::now_utc();
    let since = now - time::Duration::days(i64::from(days.clamp(1, 30)));
    let found = detect::find(
        &index,
        &rollup,
        since,
        cyber_core::usage::local_offset_at(now),
    )?;
    let show = |c: &detect::Cluster| {
        json!({
            "kind": c.kind.as_str(),
            "key": c.key,
            "sessions": c.sessions.len(),
            "profiles": c.profiles,
            "most_in_a_day": c.most_in_a_day,
            "evidence": c.evidence.iter().map(|e| json!({"at": e.at.to_string(), "profile": e.profile, "quote": e.quote, "action": e.action})).collect::<Vec<_>>(),
        })
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string(&json!({
                "sessions": found.sessions,
                "corrections": found.corrections.iter().map(show).collect::<Vec<_>>(),
                "failures": found.failures.iter().map(show).collect::<Vec<_>>(),
            }))?
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "{} sessions: {} correction clusters, {} repeated failures (no model call made)",
        found.sessions,
        found.corrections.len(),
        found.failures.len()
    );
    for c in found.corrections.iter().chain(&found.failures) {
        println!(
            "{} ×{} [{}] {}",
            c.kind.as_str(),
            c.sessions.len(),
            visible(&c.key),
            visible(c.evidence.first().map(|e| e.quote.as_str()).unwrap_or(""))
        );
    }
    Ok(ExitCode::SUCCESS)
}
