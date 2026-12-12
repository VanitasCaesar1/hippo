use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{self, Sender};
use std::thread;

use anyhow::{bail, Result};
use cyber_core::error::Error;
use cyber_core::hooks::RowAgent;
use cyber_core::onboard::{
    self, Confirmed, Consent, Decision, DraftEvent, Event, Handle, Nightly, Plan, Reader, Step,
    Stop,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

use super::steps::{self, Choice, Ctx, Resolved};
use super::Command;

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("what").required(true).args(["estimate", "calls"])))]
pub struct DraftArgs {
    #[arg(
        help = "Print the groups to draft from, the model calls it takes and the command; writes nothing"
    )]
    #[arg(long)]
    estimate: bool,
    #[arg(
        help = "Draft with this many model calls; refused unless it equals the current estimate"
    )]
    #[arg(long, value_name = "N")]
    calls: Option<usize>,
}

#[derive(clap::Args)]
#[command(group(
    clap::ArgGroup::new("action")
        .required(true)
        .args(["list", "keep", "edit", "dismiss", "leave"])
))]
pub struct KeepArgs {
    #[arg(help = "The rule's id, from --list")]
    #[arg(required_unless_present_any = ["list", "leave"], conflicts_with_all = ["list", "leave"])]
    id: Option<String>,
    #[arg(help = "Print the rules waiting for a decision")]
    #[arg(long)]
    list: bool,
    #[arg(help = "Keep the rule as drafted")]
    #[arg(long)]
    keep: bool,
    #[arg(help = "Keep the rule with this title and text")]
    #[arg(long, num_args = 2, value_names = ["TITLE", "RULE"])]
    edit: Option<Vec<String>>,
    #[arg(help = "Dismiss the rule")]
    #[arg(long)]
    dismiss: bool,
    #[arg(help = "Decide the rules still waiting later and go on to the hooks")]
    #[arg(long)]
    leave: bool,
}

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("what").required(true).args(["agent", "none", "plan"])))]
pub struct DeliverArgs {
    #[arg(help = "Install this agent's hooks (repeatable): claude-code, codex, cursor, gemini")]
    #[arg(long, value_name = "NAME", value_parser = steps::parse_agent)]
    agent: Vec<RowAgent>,
    #[arg(help = "Install no agent's hooks and record every agent as declined")]
    #[arg(long)]
    none: bool,
    #[arg(help = "Print the files each agent's hooks would write; writes nothing")]
    #[arg(long)]
    plan: bool,
}

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("when").required(true).args(["at", "skip"])))]
pub struct ScheduleArgs {
    #[arg(help = "Index every 10 minutes and run the night pass at this time, HH:MM")]
    #[arg(long, value_name = "HH:MM")]
    at: Option<String>,
    #[arg(help = "Schedule nothing and finish")]
    #[arg(long)]
    skip: bool,
}

pub struct Done {
    fields: Map<String, Value>,
    ok: bool,
}

impl Done {
    fn new() -> Done {
        Done {
            fields: Map::new(),
            ok: true,
        }
    }

    fn put(mut self, key: &str, value: impl Serialize) -> Done {
        self.fields.insert(
            key.to_owned(),
            serde_json::to_value(value).unwrap_or(Value::Null),
        );
        self
    }

    fn failed(mut self) -> Done {
        self.ok = false;
        self
    }
}

fn tagged(event: &str, fields: &Value) -> String {
    let name = Value::String(event.to_owned());
    let body = serde_json::to_string(fields).unwrap_or_else(|_| "{}".to_owned());
    match body.strip_prefix('{') {
        Some("}") | None => format!("{{\"event\":{name}}}"),
        Some(rest) => format!("{{\"event\":{name},{rest}"),
    }
}

fn print_line(line: &str) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn emit(event: &str, fields: Value) {
    print_line(&tagged(event, &fields));
}

fn emit_engine(event: &impl Serialize) {
    if let Ok(line) = serde_json::to_string(event) {
        print_line(&line);
    }
}

pub fn run(ctx: &Ctx, command: Command) -> ExitCode {
    let result = match command {
        Command::Status => status(ctx),
        Command::Detect => detect(ctx),
        Command::Read => read(ctx),
        Command::Draft(args) => draft(ctx, &args),
        Command::Keep(args) => keep(ctx, &args),
        Command::Deliver(args) => deliver(ctx, &args),
        Command::Schedule(args) => schedule(ctx, &args),
        Command::Preview => preview(ctx),
        Command::Skip => skip(ctx),
    };
    match result {
        Ok(done) => {
            emit("end", Value::Object(done.fields));
            if done.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            emit("error", json!({ "message": format!("{err:#}") }));
            ExitCode::FAILURE
        }
    }
}

fn status(ctx: &Ctx) -> Result<Done> {
    let status = onboard::status(&ctx.home)?;
    let mut fields = match serde_json::to_value(status)? {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    fields.insert(
        "resume_at".to_owned(),
        json!(status.resume_at().map(Step::name)),
    );
    fields.insert("declined".to_owned(), json!(onboard::declined(&ctx.home)));
    fields.insert(
        "set_up".to_owned(),
        json!(ctx.home.join("config.toml").exists()),
    );
    emit("status", Value::Object(fields));
    Ok(Done::new())
}

fn detect(ctx: &Ctx) -> Result<Done> {
    let cfg = ctx.config()?;
    let listing = onboard::detect(&cfg, ctx.user_home.as_deref());
    let mut fields = match serde_json::to_value(&listing)? {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    let stamp = |t: OffsetDateTime| t.format(&Rfc3339).ok();
    let span = listing.span();
    fields.insert("oldest".to_owned(), json!(span.and_then(|(a, _)| stamp(a))));
    fields.insert("newest".to_owned(), json!(span.and_then(|(_, b)| stamp(b))));
    fields.insert(
        "index".to_owned(),
        json!(ctx.home.join(cyber_core::index::FILE_NAME)),
    );
    emit("detect", Value::Object(fields));
    Ok(Done::new().put("agents", listing.agents.len()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadLine {
    confirm: Option<Vec<PathBuf>>,
    abandon: Option<bool>,
}

fn listen(input: impl BufRead, handle: &Handle, known: &[PathBuf], tx: &Sender<Choice>) {
    for line in input.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let ignored = |why: &str| emit("ignored", json!({ "line": line, "reason": why }));
        match serde_json::from_str::<ReadLine>(&line) {
            Ok(ReadLine {
                abandon: Some(true),
                ..
            }) => {
                handle.abandon();
                let _ = tx.send(Choice::Abandon);
                return;
            }
            Ok(ReadLine {
                confirm: Some(folders),
                ..
            }) => {
                if folders.is_empty() {
                    ignored("confirm names no folder; send {\"abandon\": true} to leave");
                } else if let Some(unknown) = folders.iter().find(|f| !known.contains(f)) {
                    ignored(&format!(
                        "{} is not a folder detect listed",
                        unknown.display()
                    ));
                } else {
                    handle.confirm(folders.clone());
                    let _ = tx.send(Choice::Confirm(folders));
                    return;
                }
            }
            _ => ignored("expected {\"confirm\": [folders]} or {\"abandon\": true}"),
        }
    }
    handle.abandon();
    let _ = tx.send(Choice::Abandon);
}

fn read(ctx: &Ctx) -> Result<Done> {
    let cfg = ctx.config()?;
    let listing = onboard::detect(&cfg, ctx.user_home.as_deref());
    if listing.agents.is_empty() {
        return Err(Error::Refused(format!(
            "no agent history found; cyber looked in {}",
            listing.looked_in.join(", ")
        ))
        .into());
    }
    let reader = Reader::start(&cfg, &listing)?;
    ctx.note_binary();
    onboard::reach(&ctx.home, Step::Detect)?;
    let (tx, rx) = mpsc::channel();
    let handle = reader.handle();
    let known = listing.all();
    thread::spawn(move || listen(io::stdin().lock(), &handle, &known, &tx));
    let mut ended = None;
    let mut failure: Option<anyhow::Error> = None;
    let mut decided: Option<Choice> = None;
    let outcome = reader.run(&mut |event| {
        match event {
            Event::End(end) => {
                ended = Some(end.clone());
                return;
            }
            Event::Confirmed(_) => {
                if let Err(e) = steps::settled(ctx) {
                    failure.get_or_insert(e);
                }
            }
            Event::Count(count) if count.files_done >= count.files_total && decided.is_none() => {
                emit_engine(event);
                decided = rx.recv().ok();
                return;
            }
            _ => {}
        }
        emit_engine(event);
    })?;
    if let Some(err) = failure {
        return Err(err);
    }
    let end = ended.unwrap_or(onboard::End {
        files_done: 0,
        sessions: 0,
        corrections: 0,
        committed: false,
    });
    match steps::resolve(ctx, &cfg, &listing, outcome, decided, &rx)? {
        Resolved::Abandoned => left(ctx),
        Resolved::Committed { committed, late } => {
            if late {
                emit_engine(&Event::Confirmed(Confirmed {
                    excluded: committed.excluded.clone(),
                    sessions: end.sessions,
                    corrections: end.corrections,
                }));
            }
            Ok(Done::new()
                .put("outcome", "committed")
                .put("files_done", end.files_done)
                .put("sessions", end.sessions)
                .put("corrections", end.corrections)
                .put("excluded", &committed.excluded))
        }
    }
}

fn left(ctx: &Ctx) -> Result<Done> {
    onboard::skip(&ctx.home, Step::Detect)?;
    Ok(Done::new().put("outcome", "abandoned"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopLine {
    stop: bool,
}

fn listen_for_stop(input: impl BufRead, stop: &Stop) {
    for line in input.lines() {
        let Ok(line) = line else { return };
        match serde_json::from_str::<StopLine>(&line) {
            Ok(StopLine { stop: true }) => {
                stop.stop();
                return;
            }
            _ if line.trim().is_empty() => {}
            _ => emit(
                "ignored",
                json!({ "line": line, "reason": "expected {\"stop\": true}" }),
            ),
        }
    }
}

fn draft(ctx: &Ctx, args: &DraftArgs) -> Result<Done> {
    let cfg = ctx.config()?;
    let ws = ctx.workspace(&cfg)?;
    let plan = Plan::prepare(&cfg, ws.as_ref())?;
    let model = steps::model_check(&cfg);
    let calls = plan.estimate().calls;
    if args.estimate {
        let mut fields = match serde_json::to_value(plan.estimate())? {
            Value::Object(fields) => fields,
            _ => Map::new(),
        };
        fields.insert(
            "model".to_owned(),
            json!({ "found": model.found, "looked_for": model.looked_for }),
        );
        emit("estimate", Value::Object(fields));
        return Ok(Done::new().put("calls", calls));
    }
    let asked = args.calls.unwrap_or_default();
    if asked != calls {
        return Err(Error::Refused(format!(
            "the estimate is {calls} model calls, not {asked}; run `cyber onboard draft --estimate` again"
        ))
        .into());
    }
    if calls > 0 && !model.found {
        bail!("{}", steps::no_model_message(&model));
    }
    let consent = Consent::to(plan.estimate());
    let mut drafting = plan.start(consent)?;
    let stop = drafting.stop_handle();
    thread::spawn(move || listen_for_stop(io::stdin().lock(), &stop));
    let end = drafting.run(&mut |event| {
        if !matches!(event, DraftEvent::End(_)) {
            emit_engine(event);
        }
    })?;
    let done = Done::new()
        .put("confirmed", end.confirmed)
        .put("rejected", end.rejected)
        .put("no_rule", end.no_rule)
        .put("waiting", end.waiting)
        .put("calls", end.calls)
        .put("failed", end.failed)
        .put("stopped", end.stopped);
    Ok(if end.failed { done.failed() } else { done })
}

fn keep(ctx: &Ctx, args: &KeepArgs) -> Result<Done> {
    let cfg = ctx.config()?;
    if args.list {
        let waiting = onboard::queue(&cfg.home)?;
        emit("queue", json!({ "waiting": waiting }));
        return Ok(Done::new().put("waiting", waiting.len()));
    }
    if args.leave {
        onboard::leave(&cfg.home)?;
        return Ok(Done::new().put("waiting", onboard::queue(&cfg.home)?.len()));
    }
    let Some(text) = &args.id else {
        bail!("name the rule: keep <id> --keep, --edit <title> <rule> or --dismiss");
    };
    let id = crate::cmd::parse_id(text, "rule", "keep --list lists the rules waiting")?;
    crate::cmd::lessons::agent_may_decide(&cfg, text)?;
    let decision = match (&args.edit, args.dismiss) {
        (Some(edit), _) if edit.len() == 2 => Decision::Edit {
            title: edit[0].clone(),
            rule: edit[1].clone(),
        },
        (_, true) => Decision::Dismiss,
        _ => Decision::Keep,
    };
    let ws = ctx.workspace_for_write(&cfg)?;
    let decided = onboard::decide(&cfg, ws.as_ref(), id, decision, OffsetDateTime::now_utc())?;
    emit("decided", serde_json::to_value(&decided)?);
    Ok(Done::new().put("waiting", decided.waiting))
}

fn deliver(ctx: &Ctx, args: &DeliverArgs) -> Result<Done> {
    let cfg = ctx.config()?;
    let listing = onboard::detect(&cfg, ctx.user_home.as_deref());
    if args.plan {
        let plan = onboard::hook_plan(&cfg, &ctx.dirs, &listing)?;
        emit("plan", serde_json::to_value(&plan)?);
        return Ok(Done::new().put("agents", plan.agents.len()));
    }
    let chosen: &[RowAgent] = if args.none { &[] } else { &args.agent };
    let delivered = onboard::deliver(&cfg, &ctx.dirs, &listing, chosen)?;
    emit("delivered", serde_json::to_value(&delivered)?);
    Ok(Done::new()
        .put("chosen", &delivered.chosen)
        .put("declined", &delivered.declined))
}

fn schedule(ctx: &Ctx, args: &ScheduleArgs) -> Result<Done> {
    let choice = match &args.at {
        Some(time) => Nightly::At(steps::parse_time(time)?),
        None => Nightly::Skip,
    };
    let (scheduled, jobs) = steps::schedule(ctx, choice)?;
    emit("scheduled", json!({ "at": scheduled.at, "jobs": jobs }));
    Ok(Done::new().put("at", scheduled.at))
}

fn preview(ctx: &Ctx) -> Result<Done> {
    let cfg = ctx.config()?;
    let ws = ctx.workspace(&cfg)?;
    let block = onboard::preview(&cfg, ws.as_ref())?;
    emit("preview", serde_json::to_value(&block)?);
    Ok(Done::new().put("rules", block.rules.len()))
}

fn skip(ctx: &Ctx) -> Result<Done> {
    let step = match onboard::status(&ctx.home)? {
        onboard::Status::Done => {
            return Err(Error::Refused(
                "cyber is already set up; there is nothing to skip".to_owned(),
            )
            .into())
        }
        status => status.resume_at().unwrap_or(Step::Install),
    };
    onboard::skip(&ctx.home, step)?;
    emit("skipped", json!({ "step": step.name() }));
    Ok(Done::new().put("step", step.name()))
}
