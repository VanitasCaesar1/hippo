use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, Sender};
use std::thread;

use anyhow::{anyhow, Result};
use cyber_core::hooks::RowAgent;
use cyber_core::ingest;
use cyber_core::onboard::{
    self, Consent, Decision, DraftEvent, End, Event, Handle, Listing, Nightly, Plan, Reader,
    Status, Step, ThirtyDays,
};
use time::macros::format_description;
use time::OffsetDateTime;

use super::steps::{self, Choice, Ctx, Resolved};

const DAY: &[time::format_description::FormatItem<'static>] =
    format_description!("[month repr:short] [day padding:none]");

#[derive(Default, Clone, Copy)]
pub struct Options {
    pub yes: bool,
    pub draft: bool,
}

pub struct Io<'a> {
    pub input: &'a mut (dyn BufRead + Send),
    pub out: &'a mut (dyn Write + Send),
    pub tty: bool,
    pub echo: bool,
}

impl Io<'_> {
    fn say(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
        let _ = self.out.flush();
    }

    fn ask(&mut self, question: &str) -> Option<String> {
        let _ = write!(self.out, "{question} ");
        let _ = self.out.flush();
        let mut line = String::new();
        match self.input.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                let answer = line.trim().to_owned();
                if self.echo {
                    let _ = writeln!(self.out, "{answer}");
                }
                Some(answer)
            }
        }
    }

    fn confirm(&mut self, question: &str, default: bool) -> Option<bool> {
        let hint = if default { "[Y/n]" } else { "[y/N]" };
        loop {
            let answer = self.ask(&format!("{question} {hint}"))?.to_lowercase();
            match answer.as_str() {
                "" => return Some(default),
                "y" | "yes" => return Some(true),
                "n" | "no" => return Some(false),
                _ => self.say("Answer y or n."),
            }
        }
    }

    fn step(&mut self, number: usize, name: &str) {
        self.say(&format!("\n{number}. {name}"));
    }
}

enum Flow {
    Go,
    Stop,
}

pub enum Answer {
    Confirm,
    Leave,
    Changed,
    Unclear,
}

pub fn answer(line: &str, ticked: &mut [bool]) -> Answer {
    let text = line.trim().to_lowercase();
    match text.as_str() {
        "" | "y" | "yes" => Answer::Confirm,
        "q" | "quit" | "n" | "no" | "leave" => Answer::Leave,
        "a" | "all" => {
            ticked.fill(true);
            Answer::Changed
        }
        "none" => {
            ticked.fill(false);
            Answer::Changed
        }
        _ => {
            let numbers: Option<Vec<usize>> = text
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|s| !s.is_empty())
                .map(|s| s.parse().ok().filter(|n| (1..=ticked.len()).contains(n)))
                .collect();
            match numbers {
                Some(numbers) if !numbers.is_empty() => {
                    for n in numbers {
                        ticked[n - 1] = !ticked[n - 1];
                    }
                    Answer::Changed
                }
                _ => Answer::Unclear,
            }
        }
    }
}

fn when(t: OffsetDateTime) -> String {
    t.format(&DAY).unwrap_or_else(|_| t.date().to_string())
}

fn clip(text: &str, max: usize) -> String {
    let text = crate::cmd::one_line(text);
    if text.chars().count() <= max {
        return text;
    }
    let mut cut: String = text.chars().take(max - 1).collect();
    cut.push('…');
    cut
}

fn plural(n: impl Into<u64>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{n} {}", if n == 1 { one } else { many })
}

fn checklist(io: &mut Io, labels: &[String], ticked: &[bool]) {
    for (i, label) in labels.iter().enumerate() {
        let mark = if ticked[i] { "x" } else { " " };
        io.say(&format!("  [{mark}] {}. {label}", i + 1));
    }
}

pub fn run(ctx: &Ctx, io: &mut Io, opts: &Options) -> Result<ExitCode> {
    let status = onboard::status(&ctx.home)?;
    let at = status.resume_at().unwrap_or(Step::Install);
    io.say(&format!(
        "cyber {} · first run, 7 steps; everything stays on this machine until step 4, and step 4 asks first.",
        env!("CARGO_PKG_VERSION")
    ));
    if let Status::Skipped(step) = status {
        io.say(&format!("\nYou left setup at the {} step.", step.name()));
        if !opts.yes && io.confirm("Pick up there?", true) != Some(true) {
            io.say("Nothing changed. Run cyber again to continue.");
            return Ok(ExitCode::SUCCESS);
        }
    }
    if at.number() <= Step::Detect.number() {
        if let Flow::Stop = detect_and_read(ctx, io, opts)? {
            return Ok(ExitCode::SUCCESS);
        }
    } else if at == Step::Index {
        finish_index(ctx, io)?;
    }
    if at.number() <= Step::Draft.number() {
        if let Flow::Stop = draft_step(ctx, io, opts)? {
            return Ok(ExitCode::SUCCESS);
        }
    }
    if at.number() <= Step::Keep.number() {
        if let Flow::Stop = keep_step(ctx, io, opts)? {
            return Ok(ExitCode::SUCCESS);
        }
    }
    if at.number() <= Step::Deliver.number() {
        if let Flow::Stop = deliver_step(ctx, io, opts)? {
            return Ok(ExitCode::SUCCESS);
        }
    }
    schedule_step(ctx, io, opts)
}

fn listing_labels(listing: &Listing) -> Vec<String> {
    let mut labels = Vec::new();
    for agent in &listing.agents {
        let span = match (agent.oldest, agent.newest) {
            (Some(a), Some(b)) => format!(", {} to {}", a.date(), b.date()),
            _ => String::new(),
        };
        let folders: Vec<String> = agent
            .dirs
            .iter()
            .map(|f| {
                let note = if f.protected {
                    " (macOS asks first)"
                } else {
                    ""
                };
                format!("{}{note}", crate::cmd::visible(&f.display))
            })
            .collect();
        labels.push(format!(
            "{}  {}{span}  {}",
            steps::agent_label(agent.tool),
            plural(agent.sessions, "session", "sessions"),
            folders.join(", ")
        ));
    }
    labels
}

fn none_found(io: &mut Io, listing: &Listing) {
    io.say("  No agent history found, so there is nothing to read yet.");
    io.say(&format!(
        "  cyber looked in: {}",
        listing
            .looked_in
            .iter()
            .map(|p| crate::cmd::visible(p))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    io.say("  If yours is somewhere else:  cyber start --add-root <folder>");
}

pub fn describe(ctx: &Ctx, io: &mut Io) -> Result<ExitCode> {
    let cfg = ctx.config()?;
    let listing = onboard::detect(&cfg, ctx.user_home.as_deref());
    io.say("cyber is not set up yet. It reads the history your coding agents keep on this machine, drafts rules from what you corrected, and installs hooks.\n");
    if listing.agents.is_empty() {
        none_found(io, &listing);
        return Ok(ExitCode::SUCCESS);
    }
    io.say("Found on this machine:");
    for label in listing_labels(&listing) {
        io.say(&format!("  {label}"));
    }
    io.say("\nRun cyber in a terminal to answer its questions, or  cyber --yes  to take every default:");
    io.say("every agent's history, every agent's hooks, the night pass at 03:30. Drafting rules sends redacted turns to your own model, so it needs  cyber --yes --draft.");
    Ok(ExitCode::SUCCESS)
}

fn detect_and_read(ctx: &Ctx, io: &mut Io, opts: &Options) -> Result<Flow> {
    let cfg = ctx.config()?;
    io.step(1, "Install");
    match ctx.bin() {
        Some(bin) => io.say(&format!(
            "  cyber {} at {}",
            env!("CARGO_PKG_VERSION"),
            bin.display()
        )),
        None => io.say(&format!("  cyber {}", env!("CARGO_PKG_VERSION"))),
    }
    io.step(2, "Detect");
    let listing = onboard::detect(&cfg, ctx.user_home.as_deref());
    if listing.agents.is_empty() {
        none_found(io, &listing);
        return Ok(Flow::Stop);
    }
    let reader = Reader::start(&cfg, &listing)?;
    ctx.note_binary();
    onboard::reach(&ctx.home, Step::Detect)?;
    let labels = listing_labels(&listing);
    let handle = reader.handle();
    let (tx, rx) = mpsc::channel();
    let tty = io.tty;
    let mut ended: Option<End> = None;
    let mut thirty: Option<ThirtyDays> = None;
    let mut failure: Option<anyhow::Error> = None;
    let mut decided: Option<Choice> = None;
    let mut shown = false;
    let (outcome, picked) = thread::scope(|scope| {
        let chooser = scope.spawn(|| choose(io, &listing, &labels, opts.yes, &handle, &tx));
        let outcome = reader.run(&mut |event| match event {
            Event::End(end) => ended = Some(end.clone()),
            Event::ThirtyDays(t) => thirty = Some(t.clone()),
            Event::Confirmed(_) => {
                if let Err(e) = steps::settled(ctx) {
                    failure.get_or_insert(e);
                }
            }
            Event::Count(count) => {
                if decided.is_none() {
                    decided = rx.try_recv().ok();
                }
                if decided.is_none() && count.files_done >= count.files_total {
                    decided = rx.recv().ok();
                }
                if decided.is_some() && tty {
                    shown = true;
                    eprint!(
                        "\r{} of {} files · {} · {}",
                        count.files_done,
                        count.files_total,
                        plural(count.sessions, "session", "sessions"),
                        plural(count.corrections, "correction", "corrections")
                    );
                }
            }
            Event::Repeated(_) => {}
        });
        (outcome, chooser.join())
    });
    if shown {
        eprint!("\r\x1b[2K");
    }
    let picked = picked.map_err(|_| anyhow!("the question could not be asked"))??;
    if let Some(err) = failure {
        return Err(err);
    }
    let outcome = outcome?;
    let resolved = steps::resolve(ctx, &cfg, &listing, outcome, decided, &rx)?;
    let Resolved::Committed { committed, .. } = resolved else {
        match picked {
            Picked::Left => {
                onboard::skip(&ctx.home, Step::Detect)?;
                io.say(
                    "\nNothing was read and nothing was written. Run cyber to pick it up again.",
                );
            }
            _ => io.say("\nNo answer, so nothing was read. Run cyber to start again."),
        }
        return Ok(Flow::Stop);
    };
    io.step(3, "Index");
    let end = ended.unwrap_or(End {
        files_done: 0,
        sessions: 0,
        corrections: 0,
        committed: true,
    });
    io.say(&format!(
        "  Read {} and found {} that look like corrections.",
        plural(end.sessions, "session", "sessions"),
        plural(end.corrections, "message", "messages")
    ));
    if !committed.excluded.is_empty() {
        io.say(&format!(
            "  Left out, and left out of the nightly read: {}",
            committed
                .excluded
                .iter()
                .map(|p| crate::cmd::visible(&p.display().to_string()))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    print_thirty(io, thirty.as_ref());
    Ok(Flow::Go)
}

fn print_thirty(io: &mut Io, thirty: Option<&ThirtyDays>) {
    match thirty {
        Some(t) if t.corrections > 0 && !t.top.is_empty() => {
            io.say(&format!(
                "\n  You corrected your agents {} in 30 days. The {} you repeated most:",
                plural(t.corrections as u64, "time", "times"),
                if t.top.len() == 1 {
                    "one".to_owned()
                } else {
                    t.top.len().to_string()
                }
            ));
            for r in &t.top {
                io.say(&format!(
                    "    \"{}\"  {} times, last {}",
                    clip(&r.quote, 90),
                    r.count,
                    when(r.last)
                ));
            }
        }
        Some(t) if t.corrections > 0 => io.say(&format!(
            "\n  You corrected your agents {} in 30 days; none of them twice yet.",
            plural(t.corrections as u64, "time", "times")
        )),
        _ => io.say("\n  No corrections in the last 30 days."),
    }
}

enum Picked {
    Confirmed,
    Left,
    Eof,
}

fn choose(
    io: &mut Io,
    listing: &Listing,
    labels: &[String],
    yes: bool,
    handle: &Handle,
    tx: &Sender<Choice>,
) -> Result<Picked> {
    let mut ticked = vec![true; listing.agents.len()];
    let confirm = |ticked: &[bool]| -> Vec<std::path::PathBuf> {
        listing
            .agents
            .iter()
            .zip(ticked)
            .filter(|(_, on)| **on)
            .flat_map(|(a, _)| a.dirs.iter().map(|f| f.path.clone()))
            .collect()
    };
    if yes {
        for label in labels {
            io.say(&format!("  {label}"));
        }
        let folders = confirm(&ticked);
        handle.confirm(folders.clone());
        let _ = tx.send(Choice::Confirm(folders));
        return Ok(Picked::Confirmed);
    }
    io.say("\n  cyber reads these folders on this machine and indexes them here; nothing is sent anywhere.");
    loop {
        checklist(io, labels, &ticked);
        let Some(line) =
            io.ask("  Enter reads the ticked ones; a number ticks or unticks one; q leaves:")
        else {
            handle.abandon();
            let _ = tx.send(Choice::Abandon);
            return Ok(Picked::Eof);
        };
        match answer(&line, &mut ticked) {
            Answer::Confirm if ticked.iter().any(|t| *t) => {
                let folders = confirm(&ticked);
                handle.confirm(folders.clone());
                let _ = tx.send(Choice::Confirm(folders));
                return Ok(Picked::Confirmed);
            }
            Answer::Confirm => io.say("  Tick at least one, or q to leave."),
            Answer::Leave => {
                handle.abandon();
                let _ = tx.send(Choice::Abandon);
                return Ok(Picked::Left);
            }
            Answer::Changed => {}
            Answer::Unclear => io.say(&format!(
                "  Type a number from 1 to {}, Enter or q.",
                ticked.len()
            )),
        }
    }
}

fn finish_index(ctx: &Ctx, io: &mut Io) -> Result<()> {
    let cfg = ctx.config()?;
    let ws = ctx.workspace(&cfg)?;
    io.step(3, "Index");
    io.say("  Finishing the read you started.");
    let tty = io.tty;
    let mut last = 0u64;
    let summary = ingest::ingest_with_progress(&cfg, ws.as_ref(), false, &mut |p| {
        if tty && (p.files_done == p.files_total || p.files_done >= last + 5) {
            last = p.files_done;
            eprint!("\r{} of {} files", p.files_done, p.files_total);
        }
    })?;
    if tty && last > 0 {
        eprint!("\r\x1b[2K");
    }
    if let ingest::IngestSummary::AlreadyRunning = summary {
        return Err(anyhow!("another read is running; wait for it to finish"));
    }
    Ok(())
}

fn draft_step(ctx: &Ctx, io: &mut Io, opts: &Options) -> Result<Flow> {
    let cfg = ctx.config()?;
    let ws = ctx.workspace(&cfg)?;
    io.step(4, "Draft");
    let model = steps::model_check(&cfg);
    if !model.found {
        io.say(&format!("  {}", steps::no_model_message(&model)));
        io.say("  Your history is indexed. Run cyber again once a model is there to draft rules from it.");
        return Ok(Flow::Stop);
    }
    let plan = Plan::prepare(&cfg, ws.as_ref())?;
    let estimate = plan.estimate().clone();
    if estimate.calls == 0 {
        io.say(
            "  Nothing repeated enough to draft a rule from yet. The nightly read keeps looking.",
        );
        onboard::leave(&ctx.home)?;
        return Ok(Flow::Go);
    }
    io.say("  Repeated corrections cyber can turn into rules:");
    for group in &estimate.groups {
        io.say(&format!(
            "    {}. \"{}\"  in {}, last {}",
            group.id + 1,
            clip(&group.quote, 80),
            plural(group.sessions as u64, "session", "sessions"),
            when(group.last)
        ));
    }
    let program = match estimate.command.first().map(String::as_str) {
        Some("claude") => "claude -p".to_owned(),
        Some(other) => other.to_owned(),
        None => "model".to_owned(),
    };
    let wanted = if opts.yes {
        if !opts.draft {
            io.say("  Skipping the draft: --yes does not send your history to a model; add --draft to allow it.");
        }
        opts.draft
    } else {
        let question = format!(
            "  Draft rules from these with your own `{program}`? About {} calls; the redacted turns go to your model provider and nowhere else.",
            estimate.calls
        );
        match io.confirm(&question, true) {
            Some(answer) => answer,
            None => {
                io.say("  No answer; nothing was sent. Run cyber again to continue.");
                return Ok(Flow::Stop);
            }
        }
    };
    if !wanted {
        io.say("  No rules drafted. Run cyber lessons scan later to draft them.");
        onboard::leave(&ctx.home)?;
        return Ok(Flow::Go);
    }
    let consent = Consent::to(&estimate);
    let mut drafting = plan.start(consent)?;
    let mut failed: Option<String> = None;
    let end = drafting.run(&mut |event| match event {
        DraftEvent::Drafted(d) => {
            io.say(&format!("\n  Draft {}: {}", d.group + 1, d.title));
            io.say(&format!("    {}", clip(&d.rule, 200)));
        }
        DraftEvent::Verdict(v) => io.say(&format!(
            "    Reviewer: {}{}",
            if v.confirmed { "confirmed" } else { "rejected" },
            if v.reason.is_empty() {
                String::new()
            } else {
                format!(" — {}", clip(&v.reason, 160))
            }
        )),
        DraftEvent::NoRule(n) => io.say(&format!(
            "\n  Draft {}: no lasting rule in that one.",
            n.group + 1
        )),
        DraftEvent::Failed(f) => failed = Some(f.error.clone()),
        DraftEvent::End(_) => {}
    })?;
    if end.failed {
        return Err(anyhow!(
            "drafting stopped: {}. Run cyber again to retry.",
            failed.unwrap_or_else(|| "the model call failed".to_owned())
        ));
    }
    io.say(&format!(
        "\n  {} passed the reviewer, {} did not.",
        end.confirmed, end.rejected
    ));
    Ok(Flow::Go)
}

fn keep_step(ctx: &Ctx, io: &mut Io, opts: &Options) -> Result<Flow> {
    let cfg = ctx.config()?;
    let queue = onboard::queue(&ctx.home)?;
    io.step(5, "Keep");
    if queue.is_empty() {
        io.say("  No rule waits for you.");
        onboard::leave(&ctx.home)?;
        return Ok(Flow::Go);
    }
    if opts.yes {
        io.say(&format!(
            "  {} for you. In the first run you decide each one yourself: run cyber lessons to see them, or cyber without --yes.",
            if queue.len() == 1 {
                "1 rule waits".to_owned()
            } else {
                format!("{} rules wait", queue.len())
            }
        ));
        onboard::leave(&ctx.home)?;
        return Ok(Flow::Go);
    }
    let total = queue.len();
    for (i, rule) in queue.iter().enumerate() {
        io.say(&format!("\n  Rule {} of {total}: {}", i + 1, rule.title));
        io.say(&format!("    {}", rule.rule));
        io.say(&format!(
            "    Seen in {}:",
            plural(rule.sessions as u64, "session", "sessions")
        ));
        for e in rule.evidence.iter().take(3) {
            io.say(&format!("      {}: \"{}\"", when(e.at), clip(&e.quote, 90)));
        }
        if let Some(note) = &rule.reviewer {
            io.say(&format!("    Reviewer: {}", clip(note, 160)));
        }
        loop {
            let Some(line) = io.ask("  [k]eep  [e]dit  [d]ismiss  [l]eave the rest for later:")
            else {
                io.say("  No answer. Run cyber again to carry on from here.");
                return Ok(Flow::Stop);
            };
            let decision = match line.to_lowercase().as_str() {
                "k" | "keep" | "" => Decision::Keep,
                "d" | "dismiss" => Decision::Dismiss,
                "l" | "leave" => {
                    onboard::leave(&ctx.home)?;
                    io.say("  Left for later: cyber lessons lists them.");
                    return Ok(Flow::Go);
                }
                "e" | "edit" => {
                    let Some(title) = io.ask(&format!("  Title [{}]:", rule.title)) else {
                        return Ok(Flow::Stop);
                    };
                    let Some(text) = io.ask("  Rule (Enter keeps it as drafted):") else {
                        return Ok(Flow::Stop);
                    };
                    Decision::Edit {
                        title: if title.is_empty() {
                            rule.title.clone()
                        } else {
                            title
                        },
                        rule: if text.is_empty() {
                            rule.rule.clone()
                        } else {
                            text
                        },
                    }
                }
                _ => {
                    io.say("  Type k, e, d or l.");
                    continue;
                }
            };
            let ws = ctx.workspace_for_write(&cfg)?;
            let verb = match &decision {
                Decision::Dismiss => "Dismissed",
                _ => "Kept",
            };
            let decided = onboard::decide(
                &cfg,
                ws.as_ref(),
                rule.id,
                decision,
                OffsetDateTime::now_utc(),
            )?;
            io.say(&format!("  {verb}."));
            if decided.waiting == 0 {
                return Ok(Flow::Go);
            }
            break;
        }
    }
    onboard::leave(&ctx.home)?;
    Ok(Flow::Go)
}

fn deliver_step(ctx: &Ctx, io: &mut Io, opts: &Options) -> Result<Flow> {
    let cfg = ctx.config()?;
    let ws = ctx.workspace(&cfg)?;
    let listing = onboard::detect(&cfg, ctx.user_home.as_deref());
    let plan = onboard::hook_plan(&cfg, &ctx.dirs, &listing)?;
    io.step(6, "Deliver");
    let agents: Vec<RowAgent> = plan.agents.iter().map(|a| a.agent).collect();
    if agents.is_empty() {
        io.say("  None of the agents cyber found has hooks cyber installs.");
        onboard::deliver(&cfg, &ctx.dirs, &listing, &[])?;
    } else {
        let mut labels = Vec::new();
        for a in &plan.agents {
            io.say(&format!(
                "  {} ({}):",
                steps::agent_label(a.agent.as_str()),
                plural(a.sessions, "session", "sessions")
            ));
            for f in &a.files {
                let verb = match f.change {
                    onboard::Change::Write => "writes",
                    onboard::Change::Replace => "replaces",
                    onboard::Change::Unchanged => "keeps",
                };
                io.say(&format!(
                    "    {verb} {}",
                    crate::cmd::visible(&f.file.display().to_string())
                ));
            }
            for removed in &a.removes {
                io.say(&format!(
                    "    removes cyber's project copy {}",
                    crate::cmd::visible(&removed.display().to_string())
                ));
            }
            labels.push(format!(
                "{} ({})",
                steps::agent_label(a.agent.as_str()),
                plural(a.files.len() as u64, "file", "files")
            ));
        }
        let mut ticked = vec![true; agents.len()];
        if !opts.yes {
            loop {
                checklist(io, &labels, &ticked);
                let Some(line) = io.ask(
                    "  Enter installs the hooks for the ticked ones; a number ticks or unticks one; n installs none:",
                ) else {
                    io.say("  No answer; nothing was written. Run cyber again to continue.");
                    return Ok(Flow::Stop);
                };
                match answer(&line, &mut ticked) {
                    Answer::Confirm => break,
                    Answer::Leave => {
                        ticked.fill(false);
                        break;
                    }
                    Answer::Changed => {}
                    Answer::Unclear => io.say(&format!(
                        "  Type a number from 1 to {}, Enter or n.",
                        ticked.len()
                    )),
                }
            }
        }
        let chosen: Vec<RowAgent> = agents
            .iter()
            .zip(&ticked)
            .filter(|(_, on)| **on)
            .map(|(a, _)| *a)
            .collect();
        let delivered = onboard::deliver(&cfg, &ctx.dirs, &listing, &chosen)?;
        if delivered.chosen.is_empty() {
            io.say("  No hooks installed. cyber hooks install --all adds them later.");
        } else {
            io.say(&format!(
                "  Hooks installed for {}. New sessions in those agents start with cyber's start block.",
                delivered
                    .chosen
                    .iter()
                    .map(|a| steps::agent_label(a.as_str()))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ));
        }
    }
    let block = onboard::preview(&cfg, ws.as_ref())?;
    if block.text.trim().is_empty() {
        io.say("\n  The next session's start block holds no kept rule yet.");
    } else {
        io.say("\n  The next session will start with:");
        for line in block.text.lines() {
            io.say(&format!("    {}", crate::cmd::visible(line)));
        }
    }
    Ok(Flow::Go)
}

fn schedule_step(ctx: &Ctx, io: &mut Io, opts: &Options) -> Result<ExitCode> {
    let cfg = ctx.config()?;
    io.step(7, "Schedule");
    let default = cyber_core::config::DREAM_AT;
    let choice = if opts.yes {
        Nightly::default_time()
    } else {
        loop {
            let Some(line) = io.ask(&format!(
                "  Run every night at {default}? cyber then indexes new sessions and runs the night pass. [Y/n, or a time such as 04:15]"
            )) else {
                io.say("  No answer; nothing was scheduled. Run cyber again to continue.");
                return Ok(ExitCode::SUCCESS);
            };
            match line.to_lowercase().as_str() {
                "" | "y" | "yes" => break Nightly::default_time(),
                "n" | "no" => break Nightly::Skip,
                time => match steps::parse_time(time) {
                    Ok(time) => break Nightly::At(time),
                    Err(_) => io.say("  Answer y, n or a time like 04:15."),
                },
            }
        }
    };
    let (scheduled, jobs) = steps::schedule(ctx, choice)?;
    match &scheduled.at {
        None => io.say("  Nothing scheduled. cyber schedule install sets it up later."),
        Some(time) if jobs.is_empty() => io.say(&format!(
            "  Saved {time} as the night pass time. This system has no launchd, so cyber schedule install prints cron and systemd lines to copy."
        )),
        Some(time) => {
            io.say(&format!(
                "  Indexing every {} minutes, and the night pass at {time}.",
                cfg.ingest_interval_minutes
            ));
            if cfg.workspace.is_none() {
                io.say("  The night pass needs a notes folder (cyber init); until then only the indexing runs.");
            }
        }
    }
    io.say("\nReady. Start a new session in one of your agents.");
    io.say("  Take a rule back:  cyber lessons undo <id>");
    io.say("  Remove cyber's hooks and jobs:  cyber hooks uninstall, cyber schedule uninstall");
    io.say("  What cyber saw:  cyber");
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::io::Cursor;
    use std::path::PathBuf;
    use std::rc::Rc;

    use cyber_core::hooks::AgentDirs;
    use cyber_core::lessons;
    use time::format_description::well_known::Rfc3339;
    use time::Duration;

    use super::*;

    const MODEL: &str = r###"p=$(cat)
case "$p" in
*"## Proposed rule"*)
  printf '%s' '{"result":"{\"verdict\":\"confirm\",\"notes\":\"the same correction twice\",\"route_ok\":true}"}';;
*)
  printf '%s' '{"result":"[{\"n\":1,\"lesson\":true,\"title\":\"Use pnpm\",\"rule\":\"Use pnpm, never npm.\",\"scope\":\"machine\",\"note\":null,\"section\":null,\"route\":\"prose\",\"proposal\":null}]"}';;
esac"###;

    struct Rig {
        _dir: tempfile::TempDir,
        home: PathBuf,
        user: PathBuf,
        installs: Rc<Cell<usize>>,
    }

    impl Rig {
        fn new() -> Rig {
            let dir = tempfile::tempdir().unwrap();
            let base = fs::canonicalize(dir.path()).unwrap();
            let rig = Rig {
                home: base.join("cyber"),
                user: base.join("user"),
                _dir: dir,
                installs: Rc::new(Cell::new(0)),
            };
            for (id, age) in [("r1", 1), ("r2", 2)] {
                rig.session(id, age, "no, use pnpm here, never npm");
            }
            rig
        }

        fn session(&self, id: &str, age_days: i64, said: &str) {
            let dir = self.user.join(".claude/projects/-work-example");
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
                    serde_json::json!(body)
                } else {
                    serde_json::json!([{"type": "text", "text": body}])
                };
                text.push_str(
                    &serde_json::json!({
                        "type": role,
                        "sessionId": id,
                        "cwd": "/work/example",
                        "timestamp": last.format(&Rfc3339).unwrap(),
                        "message": {"role": role, "content": content},
                    })
                    .to_string(),
                );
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

        fn model(&self, command: &str) {
            fs::create_dir_all(&self.home).unwrap();
            let script = self.home.join("model.sh");
            fs::write(&script, MODEL).unwrap();
            let command = match command {
                "" => format!("[\"sh\", {:?}, \"{{system_prompt}}\"]", script),
                other => format!("[{other:?}]"),
            };
            let roots = self.user.join(".claude*/projects");
            fs::write(
                self.home.join("config.toml"),
                format!(
                    "transcript_roots = [{:?}]\nmodel_command = {command}\n",
                    roots.display().to_string()
                ),
            )
            .unwrap();
        }

        fn ctx(&self) -> Ctx {
            let installs = Rc::clone(&self.installs);
            Ctx {
                home: self.home.clone(),
                user_home: Some(self.user.clone()),
                dirs: AgentDirs {
                    user_home: Some(self.user.clone()),
                    claude_config_dir: None,
                    codex_home: Some(self.user.join(".codex")),
                },
                jobs: Box::new(move || {
                    installs.set(installs.get() + 1);
                    Ok(vec![PathBuf::from("/jobs/dev.cyber.ingest.plist")])
                }),
            }
        }

        fn run(&self, script: &str, opts: Options) -> (Result<ExitCode>, String) {
            let mut input = Cursor::new(script.as_bytes().to_vec());
            let mut out: Vec<u8> = Vec::new();
            let result = {
                let mut io = Io {
                    input: &mut input,
                    out: &mut out,
                    tty: false,
                    echo: true,
                };
                run(&self.ctx(), &mut io, &opts)
            };
            (result, String::from_utf8(out).unwrap())
        }

        fn status(&self) -> Status {
            onboard::status(&self.home).unwrap()
        }

        fn config(&self) -> String {
            fs::read_to_string(self.home.join("config.toml")).unwrap_or_default()
        }

        fn settings(&self) -> bool {
            self.user.join(".claude/settings.json").exists()
        }
    }

    fn ok(result: Result<ExitCode>) {
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn numbers_tick_and_untick_and_words_confirm_or_leave() {
        let mut ticked = vec![true, true, true];
        assert!(matches!(answer("2", &mut ticked), Answer::Changed));
        assert_eq!(ticked, [true, false, true]);
        assert!(matches!(answer("1, 2", &mut ticked), Answer::Changed));
        assert_eq!(ticked, [false, true, true]);
        assert!(matches!(answer("none", &mut ticked), Answer::Changed));
        assert_eq!(ticked, [false, false, false]);
        assert!(matches!(answer("all", &mut ticked), Answer::Changed));
        assert_eq!(ticked, [true, true, true]);
        assert!(matches!(answer("", &mut ticked), Answer::Confirm));
        assert!(matches!(answer("Y", &mut ticked), Answer::Confirm));
        assert!(matches!(answer("q", &mut ticked), Answer::Leave));
        assert!(matches!(answer("n", &mut ticked), Answer::Leave));
        for unclear in ["0", "4", "x", "1 x"] {
            assert!(
                matches!(answer(unclear, &mut ticked), Answer::Unclear),
                "{unclear}"
            );
        }
        assert_eq!(ticked, [true, true, true]);
    }

    #[test]
    fn long_quotes_are_cut_on_one_line() {
        assert_eq!(clip("a\nb", 10), "a b");
        assert_eq!(clip("abcdefghij", 5), "abcd…");
    }

    #[test]
    fn an_interactive_run_asks_each_step_and_records_the_answers() {
        let rig = Rig::new();
        rig.model("");
        let script = "\ny\ne\nUse pnpm always\nAlways use pnpm.\n\n04:15\n";
        let (result, said) = rig.run(script, Options::default());
        ok(result);
        assert!(said.contains("[x] 1. Claude Code"), "{said}");
        assert!(
            said.contains("You corrected your agents 2 times in 30 days"),
            "{said}"
        );
        assert!(said.contains("\"no, use pnpm here, never npm\""), "{said}");
        assert!(said.contains("About 2 calls"), "{said}");
        assert!(said.contains("Reviewer: confirmed"), "{said}");
        assert!(said.contains("Kept."), "{said}");
        assert!(said.contains("Hooks installed for Claude Code"), "{said}");
        assert!(said.contains("Use pnpm always"), "{said}");
        assert!(said.contains("the night pass at 04:15"), "{said}");
        assert_eq!(rig.status(), Status::Done);
        assert!(
            rig.config().contains("dream_at = \"04:15\""),
            "{}",
            rig.config()
        );
        assert_eq!(rig.installs.get(), 1);
        assert!(rig.settings());
        let kept: Vec<String> = lessons::list(&rig.home)
            .unwrap()
            .into_iter()
            .filter(|l| l.status == lessons::Status::Kept)
            .map(|l| l.title)
            .collect();
        assert_eq!(kept, ["Use pnpm always"]);
    }

    #[test]
    fn yes_takes_the_defaults_but_never_drafts_unasked() {
        let rig = Rig::new();
        rig.model("");
        let (result, said) = rig.run(
            "",
            Options {
                yes: true,
                draft: false,
            },
        );
        ok(result);
        assert!(said.contains("Skipping the draft"), "{said}");
        assert!(!said.contains("Reviewer"), "{said}");
        assert!(said.contains("Hooks installed for Claude Code"), "{said}");
        assert!(said.contains("the night pass at 03:30"), "{said}");
        assert_eq!(rig.status(), Status::Done);
        assert_eq!(rig.installs.get(), 1);
        assert!(lessons::list(&rig.home).unwrap().is_empty());
    }

    #[test]
    fn yes_with_draft_drafts_and_leaves_the_decisions_to_the_person() {
        let rig = Rig::new();
        rig.model("");
        let (result, said) = rig.run(
            "",
            Options {
                yes: true,
                draft: true,
            },
        );
        ok(result);
        assert!(said.contains("Reviewer: confirmed"), "{said}");
        assert!(said.contains("1 rule waits for you"), "{said}");
        assert_eq!(rig.status(), Status::Done);
        assert_eq!(onboard::queue(&rig.home).unwrap().len(), 1);
        assert!(lessons::list(&rig.home)
            .unwrap()
            .iter()
            .all(|l| l.status != lessons::Status::Kept));
    }

    #[test]
    fn declining_the_draft_still_installs_the_hooks() {
        let rig = Rig::new();
        rig.model("");
        let (result, said) = rig.run("\nn\n\nn\n", Options::default());
        ok(result);
        assert!(said.contains("No rules drafted"), "{said}");
        assert!(said.contains("Nothing scheduled"), "{said}");
        assert_eq!(rig.status(), Status::Done);
        assert_eq!(rig.installs.get(), 0);
        assert!(rig.settings());
    }

    #[test]
    fn leaving_at_the_checklist_records_a_skip_and_keeps_the_machine_clean() {
        let rig = Rig::new();
        let (result, said) = rig.run("q\n", Options::default());
        ok(result);
        assert!(said.contains("Nothing was read"), "{said}");
        assert_eq!(rig.status(), Status::Skipped(Step::Detect));
        assert!(!rig.home.join("onboard-scratch").exists());
        assert!(!rig.home.join("index.sqlite").exists());
        assert!(!rig.home.join("config.toml").exists());
    }

    #[test]
    fn no_answer_at_the_checklist_writes_no_skip() {
        let rig = Rig::new();
        let (result, said) = rig.run("", Options::default());
        ok(result);
        assert!(said.contains("No answer"), "{said}");
        assert_eq!(rig.status(), Status::InProgress(Step::Detect));
        assert!(!rig.home.join("onboard-scratch").exists());
        assert!(!rig.home.join("index.sqlite").exists());
    }

    #[test]
    fn a_skipped_home_offers_to_resume_and_a_no_changes_nothing() {
        let rig = Rig::new();
        ok(rig.run("q\n", Options::default()).0);
        let (result, said) = rig.run("n\n", Options::default());
        ok(result);
        assert!(said.contains("You left setup at the detect step"), "{said}");
        assert!(said.contains("Nothing changed"), "{said}");
        assert_eq!(rig.status(), Status::Skipped(Step::Detect));
    }

    #[test]
    fn with_no_model_the_flow_stops_after_the_index_and_says_what_it_looked_for() {
        let rig = Rig::new();
        rig.model("no-such-model-cli-for-cyber");
        let (result, said) = rig.run("\n", Options::default());
        ok(result);
        assert!(said.contains("3. Index"), "{said}");
        assert!(said.contains("no model CLI found"), "{said}");
        assert!(said.contains("`no-such-model-cli-for-cyber`"), "{said}");
        assert!(said.contains("cyber runners add"), "{said}");
        assert!(!said.contains("5. Keep"), "{said}");
        assert_eq!(rig.status(), Status::InProgress(Step::Index));
        assert!(!rig.settings());
        assert_eq!(rig.installs.get(), 0);
    }

    #[test]
    fn a_home_with_no_history_says_where_it_looked_and_writes_nothing() {
        let rig = Rig::new();
        fs::remove_dir_all(rig.user.join(".claude")).unwrap();
        let (result, said) = rig.run(
            "",
            Options {
                yes: true,
                draft: false,
            },
        );
        ok(result);
        assert!(said.contains("No agent history found"), "{said}");
        assert!(said.contains("--add-root"), "{said}");
        assert_eq!(rig.status(), Status::NotStarted);
        assert!(!rig.home.exists());
    }

    #[test]
    fn describe_lists_what_it_found_and_names_the_two_ways_to_go_on() {
        let rig = Rig::new();
        let mut out: Vec<u8> = Vec::new();
        let mut input = Cursor::new(Vec::new());
        {
            let mut io = Io {
                input: &mut input,
                out: &mut out,
                tty: false,
                echo: true,
            };
            ok(describe(&rig.ctx(), &mut io));
        }
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("Claude Code  2 sessions"), "{said}");
        assert!(said.contains("cyber --yes"), "{said}");
        assert!(said.contains("cyber --yes --draft"), "{said}");
        assert!(!rig.home.exists());
    }
}
