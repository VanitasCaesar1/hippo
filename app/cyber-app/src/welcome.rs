use std::path::PathBuf;
use std::time::{Duration, Instant};

use rune::{Key, KeyEvent, LiveRegion, Tx};

use crate::State;
use crate::onboard::{self, Change, Detected, Estimate, Phase, Reading, Status};
use crate::run::{Ask, Item, Message};
use crate::tokens::motion;
use crate::ui::error::{AppError, ErrorCode};
use crate::ui::toast::Toast;

pub const CAPSULE: [&str; 7] = [
    "Install", "Detect", "Index", "Draft", "Keep", "Deliver", "Schedule",
];

pub const RESTORE_EVERY: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Hello,
    Install,
    Detect,
    Index,
}

impl Step {
    pub fn capsule(self) -> Option<usize> {
        match self {
            Step::Hello => None,
            Step::Install => Some(0),
            Step::Detect => Some(1),
            Step::Index => Some(2),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Step::Hello => "Hello",
            Step::Install => "Install",
            Step::Detect => "Detect",
            Step::Index => "Index",
        }
    }

    pub fn back(self) -> Option<Step> {
        match self {
            Step::Hello | Step::Index => None,
            Step::Install => Some(Step::Hello),
            Step::Detect => Some(Step::Install),
        }
    }

    pub fn forward(self) -> Option<Step> {
        match self {
            Step::Hello => Some(Step::Install),
            Step::Install => Some(Step::Detect),
            Step::Detect => Some(Step::Index),
            Step::Index => None,
        }
    }

    pub fn return_presses(self) -> bool {
        matches!(self, Step::Hello | Step::Install | Step::Detect)
    }

    pub fn leaves_by_skip(self) -> bool {
        matches!(self, Step::Hello | Step::Install | Step::Detect)
    }

    pub fn from_status(status: &Status) -> Option<Step> {
        match status.phase {
            Phase::Done => None,
            Phase::NotStarted => Some(Step::Hello),
            Phase::InProgress | Phase::Skipped => match status.resume_at.as_deref() {
                Some("install") | None => Some(Step::Hello),
                Some("detect") => Some(Step::Detect),
                Some("index") => Some(Step::Index),
                Some(_) => None,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine {
    pub path: PathBuf,
    pub version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    Idle,
    Pending(Instant),
    Ready(Detected),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadState {
    Idle,
    Running,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moving {
    pub to: Step,
    pub back: bool,
    since: Instant,
    swapped: Option<Instant>,
}

impl Moving {
    pub fn leaving(&self) -> bool {
        self.swapped.is_none()
    }
}

#[derive(Clone, Debug)]
pub struct Welcome {
    pub step: Step,
    pub engine: Option<Engine>,
    pub detect: Probe,
    pub ticks: Vec<bool>,
    pub read: ReadState,
    pub read_run: Option<u64>,
    pub reading: Reading,
    pub moving: Option<Moving>,
    pub arrived: bool,
    pub frozen: Option<f32>,
    pub resumed: bool,
    pub confirmed: bool,
    pub restore_open: bool,
    pub restore_asked: Option<Instant>,
    pub announce: Option<String>,
    pub focus: Option<&'static str>,
    pub path_on_shell: bool,
    pub appeared: bool,
    pub estimate: Option<Estimate>,
    pub estimate_asked: bool,
}

impl Welcome {
    pub fn at(step: Step) -> Welcome {
        Welcome {
            step,
            engine: None,
            detect: Probe::Idle,
            ticks: Vec::new(),
            read: ReadState::Idle,
            read_run: None,
            reading: Reading::default(),
            moving: None,
            arrived: false,
            frozen: None,
            resumed: step == Step::Index,
            confirmed: false,
            restore_open: false,
            restore_asked: None,
            announce: None,
            focus: None,
            path_on_shell: true,
            appeared: false,
            estimate: None,
            estimate_asked: false,
        }
    }

    pub fn ready(&self) -> bool {
        self.moving.is_none()
    }

    pub fn detected(&self) -> Option<&Detected> {
        match &self.detect {
            Probe::Ready(d) => Some(d),
            _ => None,
        }
    }

    pub fn nothing_found(&self) -> bool {
        self.detected().is_some_and(|d| d.agents.is_empty())
    }

    pub fn primary_enabled(&self) -> bool {
        match self.step {
            Step::Hello => true,
            Step::Install => self.engine.is_some(),
            Step::Detect => {
                self.detected()
                    .is_some_and(|d| !d.agents.is_empty() && self.ticks.iter().any(|t| *t))
                    && matches!(self.read, ReadState::Running)
            }
            Step::Index => {
                self.reading.ended
                    && self.reading.failed.is_none()
                    && self
                        .estimate
                        .as_ref()
                        .is_some_and(|e| e.model_found && e.calls > 0)
            }
        }
    }

    pub fn announcement(&self) -> String {
        match self.step.capsule() {
            Some(n) => format!("Step {} of {}, {}", n + 1, CAPSULE.len(), self.step.name()),
            None => "Welcome".to_owned(),
        }
    }

    fn focus_key(step: Step) -> &'static str {
        match step {
            Step::Index => "welcome/evidence",
            _ => "welcome/primary",
        }
    }

    fn enter(&mut self, step: Step) {
        self.step = step;
        self.focus = Some(Welcome::focus_key(step));
        self.announce = Some(self.announcement());
    }

    fn begin(&mut self, to: Step, back: bool, reduced: bool) {
        if reduced {
            self.enter(to);
            return;
        }
        self.moving = Some(Moving {
            to,
            back,
            since: Instant::now(),
            swapped: None,
        });
    }

    fn advance_motion(&mut self) -> Option<bool> {
        let m = self.moving?;
        let now = Instant::now();
        match m.swapped {
            None if now.duration_since(m.since).as_secs_f32() >= motion::STEP.exit => {
                self.enter(m.to);
                self.moving = Some(Moving {
                    swapped: Some(now),
                    ..m
                });
                Some(true)
            }
            Some(at) if now.duration_since(at).as_secs_f32() >= motion::STEP.enter => {
                self.moving = None;
                Some(false)
            }
            _ => None,
        }
    }

    fn motion_wait(&self) -> Option<Duration> {
        let m = self.moving?;
        let now = Instant::now();
        let (from, len) = match m.swapped {
            None => (m.since, motion::STEP.exit),
            Some(at) => (at, motion::STEP.enter),
        };
        let left = len - now.duration_since(from).as_secs_f32();
        Some(Duration::from_secs_f32(left.max(0.0)))
    }

    pub fn tick_box(&mut self, i: usize) {
        if let Some(t) = self.ticks.get_mut(i) {
            *t = !*t;
        }
    }
}

#[derive(Default)]
pub enum Slot {
    #[default]
    None,
    Unasked,
    Asking {
        reopen: bool,
        status: Option<Status>,
    },
    Open(Box<Welcome>),
}

fn run_error(ask: Ask, code: Option<i32>, details: String) -> Toast {
    Toast::failure(
        AppError::new(
            ErrorCode::CommandFailed {
                args: ask.words(),
                code,
            },
            details,
        ),
        None,
    )
}

fn message_of(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    (v["event"] == "error")
        .then(|| v["message"].as_str().map(str::to_owned))
        .flatten()
}

impl State {
    pub fn welcome_open(&self) -> bool {
        matches!(self.welcome, Slot::Open(_))
    }

    pub fn welcome_asking(&self) -> bool {
        matches!(self.welcome, Slot::Asking { .. })
    }

    pub fn welcome_shown(&self) -> Option<&Welcome> {
        match &self.welcome {
            Slot::Open(w) => Some(w),
            _ => None,
        }
    }

    fn welcome_mut(&mut self) -> Option<&mut Welcome> {
        match &mut self.welcome {
            Slot::Open(w) => Some(w),
            _ => None,
        }
    }

    fn reduced(&self) -> bool {
        self.home_view.reduce_motion.get()
    }

    fn engine_path(&self) -> Option<PathBuf> {
        crate::run::resolve(&self.home, self.dirs.user_home.as_deref())
    }

    fn spawn(&mut self, ask: Ask) -> Option<u64> {
        let bin = self.engine_path()?;
        Some(self.feed.start(ask, bin, self.home.clone()))
    }

    pub fn ask_welcome(&mut self, reopen: bool) {
        if self.spawn(Ask::Status).is_some() {
            self.welcome = Slot::Asking {
                reopen,
                status: None,
            };
        } else {
            self.welcome = Slot::None;
        }
    }

    pub fn open_welcome(&mut self, step: Step) {
        let engine = self.engine_path().map(|path| Engine {
            path,
            version: None,
        });
        let mut w = Welcome::at(step);
        w.engine = engine;
        w.path_on_shell = self.path_has_local_bin();
        w.focus = Some(Welcome::focus_key(step));
        w.announce = Some(w.announcement());
        self.welcome = Slot::Open(Box::new(w));
        self.spawn(Ask::Version);
        match step {
            Step::Detect => self.begin_detect(),
            Step::Index => self.begin_resume(),
            Step::Hello | Step::Install => {}
        }
    }

    fn path_has_local_bin(&self) -> bool {
        let Some(user) = self.dirs.user_home.as_deref() else {
            return true;
        };
        let local = user.join(".local/bin");
        std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d == local))
    }

    fn begin_detect(&mut self) {
        if let Some(w) = self.welcome_mut() {
            w.detect = Probe::Pending(Instant::now());
            w.read = ReadState::Idle;
            w.read_run = None;
            w.reading = Reading::default();
            w.confirmed = false;
        }
        if self.spawn(Ask::Detect).is_none() {
            self.welcome_failed("Cyber isn't installed where the app looks.");
        }
    }

    fn begin_resume(&mut self) {
        if let Some(w) = self.welcome_mut() {
            w.detect = Probe::Pending(Instant::now());
            w.reading = Reading::default();
        }
        if self.spawn(Ask::Detect).is_none() {
            self.welcome_failed("Cyber isn't installed where the app looks.");
        }
    }

    fn welcome_failed(&mut self, why: &str) {
        if let Some(w) = self.welcome_mut() {
            w.detect = Probe::Failed(why.to_owned());
        }
    }

    fn start_read(&mut self) {
        let run = self.spawn(Ask::Read);
        if let Some(w) = self.welcome_mut() {
            w.read_run = run;
            w.read = if run.is_some() {
                ReadState::Running
            } else {
                ReadState::Failed("Cyber isn't installed where the app looks.".to_owned())
            };
        }
    }

    fn abandon_read(&mut self) -> bool {
        let Some(run) = self.welcome_shown().and_then(|w| w.read_run) else {
            return false;
        };
        if self.welcome_shown().is_some_and(|w| w.confirmed) {
            return false;
        }
        let sent = self.feed.send(run, "{\"abandon\":true}");
        if let Some(w) = self.welcome_mut() {
            w.read = ReadState::Idle;
            w.read_run = None;
        }
        sent
    }

    pub fn welcome_primary(&mut self) -> bool {
        let reduced = self.reduced();
        let Some(w) = self.welcome_shown() else {
            return false;
        };
        if !w.ready() || !w.primary_enabled() {
            return false;
        }
        match w.step {
            Step::Hello => self.move_to(Step::Install, false, reduced),
            Step::Install => {
                self.move_to(Step::Detect, false, reduced);
                self.begin_detect();
            }
            Step::Detect => self.confirm_read(reduced),
            Step::Index => self.close_for_drafting(),
        }
        true
    }

    fn move_to(&mut self, to: Step, back: bool, reduced: bool) {
        if let Some(w) = self.welcome_mut() {
            w.begin(to, back, reduced);
        }
    }

    fn confirm_read(&mut self, reduced: bool) {
        let Some(w) = self.welcome_shown() else {
            return;
        };
        let Some(d) = w.detected() else {
            return;
        };
        let folders = d.chosen(&w.ticks);
        let Some(run) = w.read_run else {
            return;
        };
        let line = serde_json::json!({ "confirm": folders }).to_string();
        if !self.feed.send(run, &line) {
            if let Some(w) = self.welcome_mut() {
                w.read = ReadState::Failed("The read isn't listening.".to_owned());
            }
            return;
        }
        if let Some(w) = self.welcome_mut() {
            w.confirmed = true;
        }
        self.move_to(Step::Index, false, reduced);
    }

    fn close_for_drafting(&mut self) {
        self.welcome = Slot::None;
        self.toast(Toast::info(
            "Drafting rules comes in the next version of Welcome",
        ));
        self.reload_after_write();
    }

    pub fn welcome_leave(&mut self) -> bool {
        let Some(w) = self.welcome_shown() else {
            return false;
        };
        if !w.ready() {
            return false;
        }
        if w.step.leaves_by_skip() {
            self.leave_by_skip();
        } else {
            self.leave_by_skipping_drafting();
        }
        true
    }

    fn leave_by_skip(&mut self) {
        let reading = self
            .welcome_shown()
            .and_then(|w| w.read_run)
            .filter(|_| self.feed.is_running(Ask::Read));
        self.welcome = Slot::None;
        match reading {
            Some(run) => {
                self.feed.send(run, "{\"abandon\":true}");
                self.skip_after_read = Some(run);
            }
            None => {
                self.spawn(Ask::Skip);
            }
        }
    }

    fn leave_by_skipping_drafting(&mut self) {
        self.welcome = Slot::None;
        self.spawn(Ask::Leave);
    }

    pub fn welcome_back(&mut self) -> bool {
        let reduced = self.reduced();
        let Some(w) = self.welcome_shown() else {
            return false;
        };
        if !w.ready() {
            return false;
        }
        let Some(to) = w.step.back() else {
            return false;
        };
        if w.step == Step::Detect {
            self.abandon_read();
        }
        self.move_to(to, true, reduced);
        true
    }

    pub fn welcome_toggle(&mut self, i: usize) -> bool {
        let Some(w) = self.welcome_mut() else {
            return false;
        };
        if !w.ready() || w.step != Step::Detect || w.confirmed {
            return false;
        }
        w.tick_box(i);
        true
    }

    pub fn welcome_look_again(&mut self) -> bool {
        let Some(w) = self.welcome_shown() else {
            return false;
        };
        if !w.ready() || w.step != Step::Detect {
            return false;
        }
        self.abandon_read();
        self.begin_detect();
        true
    }

    pub fn welcome_restore(&mut self) -> bool {
        let Some(w) = self.welcome_mut() else {
            return false;
        };
        if !w.ready() {
            return false;
        }
        w.restore_open = !w.restore_open;
        w.restore_asked = None;
        true
    }

    pub fn reopen_welcome(&mut self) {
        if self.welcome_open() || self.welcome_asking() {
            return;
        }
        self.ask_welcome(true);
        if !self.welcome_asking() {
            self.toast(Toast::failure(
                AppError::new(
                    ErrorCode::CliNotFound,
                    "Looked in the usual install folders.".to_owned(),
                ),
                None,
            ));
        }
    }

    pub fn welcome_key(&mut self, ev: &KeyEvent) -> bool {
        let Some(w) = self.welcome_shown() else {
            return false;
        };
        if ev.mods.cmd {
            return true;
        }
        match ev.key {
            Key::Enter => {
                if w.step.return_presses() && w.primary_enabled() {
                    self.welcome_primary();
                    true
                } else {
                    false
                }
            }
            Key::Escape => {
                self.welcome_back();
                true
            }
            _ => false,
        }
    }

    pub fn tick_welcome(&mut self, tx: &mut Tx) -> (bool, bool) {
        let mut changed = self.land_welcome();
        let mut animated = false;
        let reduced = self.reduced();
        if let Some(w) = self.welcome_mut() {
            animated |= std::mem::take(&mut w.appeared);
            if !w.arrived {
                w.arrived = true;
                animated = true;
                changed = true;
            }
            if let Some(swapped) = w.advance_motion() {
                animated |= swapped;
                changed = true;
            }
            if let Some(text) = w.announce.take() {
                tx.announce(text, LiveRegion::Polite);
            }
            if let Some(key) = w.focus.take() {
                tx.focus_when_shown(key, false);
            }
        }
        changed |= self.poll_restore();
        if let Some(wait) = self.welcome_wait(reduced) {
            tx.wake_after_key(crate::WAKE_WELCOME, wait);
        }
        (changed, animated)
    }

    fn welcome_wait(&self, reduced: bool) -> Option<Duration> {
        let w = self.welcome_shown()?;
        let mut waits = Vec::new();
        waits.extend(w.motion_wait());
        if let Probe::Pending(since) = w.detect {
            let skeleton = Duration::from_secs_f32(motion::SKELETON_AFTER);
            if since.elapsed() < skeleton {
                waits.push(skeleton - since.elapsed());
            }
        }
        if w.restore_open {
            waits.push(RESTORE_EVERY);
        }
        if !w.arrived && !reduced {
            waits.push(Duration::from_millis(16));
        }
        waits.into_iter().min()
    }

    fn poll_restore(&mut self) -> bool {
        let due = self.welcome_shown().is_some_and(|w| {
            w.restore_open
                && w.restore_asked
                    .is_none_or(|at| at.elapsed() >= RESTORE_EVERY)
        });
        if !due || self.feed.is_running(Ask::Status) {
            return false;
        }
        if let Some(w) = self.welcome_mut() {
            w.restore_asked = Some(Instant::now());
        }
        self.spawn(Ask::Status);
        false
    }

    pub fn land_welcome(&mut self) -> bool {
        let messages = self.feed.drain();
        let mut changed = false;
        for m in messages {
            changed |= self.land_message(m);
        }
        changed
    }

    fn land_message(&mut self, m: Message) -> bool {
        match (m.ask, m.item) {
            (Ask::Version, Item::Line(line)) => {
                if let Some(w) = self.welcome_mut()
                    && let Some(e) = w.engine.as_mut()
                {
                    e.version = Some(line.trim().to_owned());
                    return true;
                }
                false
            }
            (Ask::Status, Item::Line(line)) => {
                if let Some(status) = Status::parse(&line) {
                    if let Slot::Asking { status: slot, .. } = &mut self.welcome {
                        *slot = Some(status);
                    } else {
                        self.restore_seen(&status);
                    }
                }
                false
            }
            (Ask::Status, Item::Ended { code, stderr }) => self.status_ended(code, stderr),
            (Ask::Status, Item::Failed(_)) => {
                self.welcome = Slot::None;
                true
            }
            (Ask::Detect, Item::Line(line)) => self.detect_line(&line),
            (Ask::Detect, Item::Ended { code, stderr }) => {
                let ready = self
                    .welcome_shown()
                    .is_some_and(|w| matches!(w.detect, Probe::Ready(_)));
                if code != Some(0) && !ready {
                    let why = if stderr.trim().is_empty() {
                        "Cyber couldn't list the agents on this Mac.".to_owned()
                    } else {
                        stderr.trim().to_owned()
                    };
                    self.welcome_failed(&why);
                    return true;
                }
                false
            }
            (Ask::Read, Item::Line(line)) => {
                let changed = self.read_line(m.run, &line);
                self.maybe_estimate();
                changed
            }
            (Ask::Estimate, Item::Line(line)) => {
                if let Some(e) = Estimate::parse(&line)
                    && let Some(w) = self.welcome_mut()
                {
                    w.estimate = Some(e);
                    return true;
                }
                false
            }
            (Ask::Read, Item::Ended { code, stderr }) => self.read_ended(m.run, code, stderr),
            (Ask::Skip | Ask::Leave, Item::Ended { code, stderr }) => {
                if code == Some(0) {
                    self.reload_after_write();
                } else {
                    self.toast(run_error(m.ask, code, stderr));
                    self.ask_welcome(true);
                }
                true
            }
            (ask, Item::Failed(why)) => {
                self.toast(run_error(ask, None, why));
                true
            }
            _ => false,
        }
    }

    fn maybe_estimate(&mut self) {
        let due = self
            .welcome_shown()
            .is_some_and(|w| w.reading.ended && !w.estimate_asked && w.reading.failed.is_none());
        if !due {
            return;
        }
        if let Some(w) = self.welcome_mut() {
            w.estimate_asked = true;
        }
        self.spawn(Ask::Estimate);
    }

    fn restore_seen(&mut self, status: &Status) {
        let restored =
            self.welcome_shown().is_some_and(|w| w.restore_open) && !status.opens_on_launch();
        if restored {
            self.welcome = Slot::None;
            self.reload_after_write();
        }
    }

    fn status_ended(&mut self, code: Option<i32>, stderr: String) -> bool {
        let Slot::Asking { reopen, status } = std::mem::take(&mut self.welcome) else {
            return false;
        };
        let reopened = |reopen: bool, why: String, s: &mut State| {
            if reopen {
                s.toast(run_error(Ask::Status, code, why));
            }
        };
        let Some(status) = status.filter(|_| code == Some(0)) else {
            reopened(reopen, stderr, self);
            return true;
        };
        let step = if reopen {
            Step::from_status(&status)
        } else {
            status
                .opens_on_launch()
                .then(|| Step::from_status(&status))
                .flatten()
        };
        if let Some(step) = step {
            self.open_welcome(step);
        }
        true
    }

    fn detect_line(&mut self, line: &str) -> bool {
        if let Some(d) = Detected::parse(line) {
            let starts = !d.agents.is_empty();
            let resumed = self.welcome_shown().is_some_and(|w| w.resumed);
            let Some(w) = self.welcome_mut() else {
                return false;
            };
            w.ticks = vec![true; d.folders().len()];
            w.detect = Probe::Ready(d);
            if starts {
                self.start_read();
                if resumed {
                    self.auto_confirm();
                }
            }
            return true;
        }
        if let Some(why) = message_of(line) {
            self.welcome_failed(&why);
            return true;
        }
        false
    }

    fn auto_confirm(&mut self) {
        let Some(w) = self.welcome_shown() else {
            return;
        };
        let (Some(run), Some(d)) = (w.read_run, w.detected()) else {
            return;
        };
        let line = serde_json::json!({ "confirm": d.chosen(&w.ticks) }).to_string();
        if self.feed.send(run, &line)
            && let Some(w) = self.welcome_mut()
        {
            w.confirmed = true;
        }
    }

    fn read_line(&mut self, run: u64, line: &str) -> bool {
        let Some(w) = self.welcome_mut() else {
            return false;
        };
        if w.read_run != Some(run) {
            return false;
        }
        match w.reading.apply(line) {
            Change::None => false,
            Change::Counted => true,
            Change::Quote | Change::Ranked => {
                w.appeared = true;
                true
            }
        }
    }

    fn read_ended(&mut self, run: u64, code: Option<i32>, stderr: String) -> bool {
        if self.skip_after_read == Some(run) {
            self.skip_after_read = None;
            self.spawn(Ask::Skip);
            return false;
        }
        let Some(w) = self.welcome_mut() else {
            self.reload_after_write();
            return false;
        };
        if w.read_run != Some(run) {
            return false;
        }
        w.read_run = None;
        if code != Some(0) && !w.reading.ended && w.reading.failed.is_none() {
            let why = if stderr.trim().is_empty() {
                "The read stopped before it finished.".to_owned()
            } else {
                stderr.trim().to_owned()
            };
            if w.confirmed {
                w.reading.failed = Some(why);
            } else {
                w.read = ReadState::Failed(why);
            }
        } else if let Some(why) = w.reading.failed.clone().filter(|_| !w.confirmed) {
            w.read = ReadState::Failed(why);
        } else {
            w.read = ReadState::Idle;
        }
        self.reload_after_write();
        true
    }

    pub fn welcome_retry_index(&mut self) -> bool {
        let Some(w) = self.welcome_mut() else {
            return false;
        };
        if w.step != Step::Index || w.reading.failed.is_none() || !w.ready() {
            return false;
        }
        w.resumed = true;
        self.begin_resume();
        true
    }
}

pub fn counting_sentence(r: &Reading) -> String {
    if r.files_total == 0 {
        return "Starting to read.".to_owned();
    }
    format!(
        "Read {} of {} sessions.",
        onboard::number(r.files_done),
        onboard::number(r.files_total)
    )
}
