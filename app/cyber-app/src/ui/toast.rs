use std::sync::Arc;

use rune::{Curve, Easing, Edge, El, LiveRegion, Transition, Tx, col, row, text};
use rune_kit::headless::{Toast as HeadlessToast, ToastEntry, ToastEvent, ToastRegion, ToastStack};

use super::button::{Button, Tier};
use super::error::{self, AppError};
use super::icons::Icon;
use super::state::tone_color;
use super::ty;
use crate::State;
use crate::data::Tone;
use crate::tokens::{Tokens, motion, space};

pub const UNDO_SECS: f64 = 8.0;
pub const PLAIN_SECS: f64 = 4.0;
pub const MAX: usize = rune_kit::headless::toast::VISIBLE;

pub const WIDTH: f32 = 360.0;

pub type Run = Arc<dyn Fn(&mut State) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Info,
    Done,
    Undo,
    Warning,
    Failure,
}

#[derive(Clone)]
pub struct View {
    pub kind: Kind,
    pub title: String,
    pub detail: Option<String>,
    pub error: Option<AppError>,
    pub retry: Option<Run>,
    pub undo: Option<Undo>,
    pub details_open: bool,
}

pub struct Toast(View);

impl Toast {
    fn of(kind: Kind, title: impl Into<String>) -> Toast {
        Toast(View {
            kind,
            title: title.into(),
            detail: None,
            error: None,
            retry: None,
            undo: None,
            details_open: false,
        })
    }

    pub fn info(title: impl Into<String>) -> Toast {
        Toast::of(Kind::Info, title)
    }

    pub fn done(title: impl Into<String>) -> Toast {
        Toast::of(Kind::Done, title)
    }

    pub fn refused(headline: impl Into<String>) -> Toast {
        Toast::of(Kind::Warning, headline)
    }

    pub fn undo(title: impl Into<String>, entry: Undo) -> Toast {
        let mut t = Toast::of(Kind::Undo, title);
        t.0.undo = Some(entry);
        t
    }

    pub fn failure(error: AppError, retry: Option<Run>) -> Toast {
        let p = error::presentation(&error);
        Toast(View {
            kind: Kind::Failure,
            title: p.headline,
            detail: Some(p.sentence),
            error: Some(error),
            retry,
            undo: None,
            details_open: false,
        })
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Toast {
        self.0.detail = Some(detail.into());
        self
    }

    pub fn titled(mut self, title: impl Into<String>) -> Toast {
        self.0.title = title.into();
        self
    }

    fn secs(&self) -> Option<f64> {
        match self.0.kind {
            Kind::Info | Kind::Done => Some(PLAIN_SECS),
            Kind::Undo | Kind::Warning => Some(UNDO_SECS),
            Kind::Failure => None,
        }
    }
}

#[derive(Default)]
pub struct Toasts {
    stack: ToastStack<View>,
}

impl Toasts {
    pub fn push(&mut self, now: f64, toast: Toast) {
        let secs = toast.secs();
        let key = format!("{:?}/{}", toast.0.kind, toast.0.title);
        let _ = self.stack.step(ToastEvent::Shown {
            key,
            options: toast.0,
            secs,
            now,
        });
    }

    pub fn tick(&mut self, now: f64) -> bool {
        let before = self.stack.entries().len();
        let _ = self.stack.step(ToastEvent::Tick { now });
        self.stack.entries().len() != before
    }

    pub fn next_due(&self) -> Option<f64> {
        self.stack.next_due()
    }

    pub fn dismiss(&mut self, id: u64, now: f64) {
        let _ = self.stack.step(ToastEvent::Dismissed { id: Some(id), now });
    }

    pub fn toggle_details(&mut self, id: u64) {
        if let Some(e) = self.stack.entries_mut().iter_mut().find(|e| e.id == id) {
            e.options.details_open = !e.options.details_open;
        }
    }

    pub fn len(&self) -> usize {
        self.stack.entries().len()
    }

    pub fn is_empty(&self) -> bool {
        self.stack.entries().is_empty()
    }

    pub fn visible(&self) -> &[ToastEntry<View>] {
        let all = self.stack.entries();
        &all[all.len().saturating_sub(MAX)..]
    }

    pub fn hover(&mut self, over: bool, now: f64) {
        let _ = self.stack.step(if over {
            ToastEvent::PointerOver { now }
        } else {
            ToastEvent::PointerLeft { now }
        });
    }
}

pub type Apply = Arc<dyn Fn(&mut State, &str) + Send + Sync>;

pub type Open = Arc<dyn Fn(&mut State) + Send + Sync>;

#[derive(Clone)]
pub enum Undo {
    Revert(Revert),
    Sheet(Open),
    Now(Open),
}

impl Undo {
    pub fn sheet(open: impl Fn(&mut State) + Send + Sync + 'static) -> Undo {
        Undo::Sheet(Arc::new(open))
    }

    pub fn now(act: impl Fn(&mut State) + Send + Sync + 'static) -> Undo {
        Undo::Now(Arc::new(act))
    }
}

#[derive(Clone)]
pub struct Revert {
    pub label: String,
    pub before: String,
    pub after: String,
    pub read: Arc<dyn Fn(&State) -> String + Send + Sync>,
    pub apply: Apply,
}

impl Revert {
    pub fn applies(&self, now: &str) -> bool {
        now == self.after
    }
}

pub const UNDO_REFUSED: &str = "Changed since; nothing undone";

impl State {
    pub fn toast(&mut self, toast: Toast) {
        let now = self.clock;
        self.toasts.push(now, toast);
    }

    pub fn toast_undo(&mut self, title: impl Into<String>, entry: Undo) {
        self.toast(Toast::undo(title, entry));
    }

    pub fn run_undo(&mut self, id: u64, undo: &Undo) {
        self.toasts.dismiss(id, self.clock);
        let entry = match undo {
            Undo::Sheet(open) | Undo::Now(open) => {
                open(self);
                return;
            }
            Undo::Revert(entry) => entry,
        };
        let now = (entry.read)(self);
        if entry.applies(&now) {
            (entry.apply)(self, &entry.before);
            self.toast(Toast::done(format!("Undid {}", entry.label)));
        } else {
            self.toast(Toast::refused(UNDO_REFUSED));
        }
    }

    pub fn refuse(&mut self) -> bool {
        let Some((headline, sentence)) = self.person.refusal() else {
            return false;
        };
        self.toast(Toast::refused(headline).detail(sentence));
        true
    }

    pub fn sheet_open(&self) -> bool {
        self.search.open || self.modal_open()
    }

    pub fn modal_open(&self) -> bool {
        self.confirm.is_some() || self.acts.sheet.is_some() || self.welcome_open()
    }
}

pub fn bottom_inset(on_home: bool) -> f32 {
    if on_home {
        space::PAGE + HOME_STRIP + space::L
    } else {
        space::PAGE
    }
}

pub const HOME_STRIP: f32 = 30.0;

pub fn above_sheet(t: &Tokens, s: &State, sheet_height: f32) -> Option<El> {
    if s.toasts.is_empty() {
        return None;
    }
    let mut stack = col().items_center().justify_end().gap(space::S);
    for e in s.toasts.visible() {
        stack = stack.child(toast_view(t, e, s.home_view.reduce_motion.get(), true));
    }
    Some(
        ToastRegion::new()
            .key("toasts")
            .label("Notifications")
            .pin(Some(0.0), None, Some(0.0), Some(sheet_height + space::M))
            .toast(stack.w_full().h_full())
            .build()
            .h(space::TOAST_ROOM),
    )
}

pub fn layer(t: &Tokens, s: &State, bottom: f32) -> Option<El> {
    if s.toasts.is_empty() || s.rules_open() {
        return None;
    }
    let up = s.sheet_open();
    let mut stack = col().items_center().gap(space::S);
    stack = if up {
        stack.justify_start().pt(space::M)
    } else {
        stack.justify_end().pb(bottom)
    };
    for e in s.toasts.visible() {
        stack = stack.child(toast_view(t, e, s.home_view.reduce_motion.get(), up));
    }
    let region = ToastRegion::new()
        .key("toasts")
        .label("Notifications")
        .pin(
            Some(s.sidebar_width()),
            Some(crate::shell::TOP_BAR),
            Some(0.0),
            Some(0.0),
        )
        .toast(stack.w_full().h_full())
        .build();
    Some(region)
}

fn toast_transition(reduced: bool, up: bool) -> Transition {
    if reduced {
        Transition::opacity()
    } else {
        Transition::move_edge(if up { Edge::Top } else { Edge::Bottom })
    }
}

pub fn glyph_of(kind: Kind) -> Icon {
    match kind {
        Kind::Info => Icon::Info,
        Kind::Done | Kind::Undo => Icon::Done,
        Kind::Warning => Icon::Warning,
        Kind::Failure => Icon::Failed,
    }
}

fn kind_icon(t: &Tokens, kind: Kind) -> El {
    let ink = match kind {
        Kind::Info => t.muted,
        Kind::Done | Kind::Undo => tone_color(t, Tone::Ok),
        Kind::Warning => tone_color(t, Tone::Warn),
        Kind::Failure => tone_color(t, Tone::Bad),
    };
    super::icons::icon(glyph_of(kind), ink, space::LIST_ICON)
        .key("kind")
        .mt(space::HAIRLINE)
}

fn toast_view(t: &Tokens, e: &ToastEntry<View>, reduced: bool, up: bool) -> El {
    let (id, v) = (e.id, &e.options);
    let mut words = col().gap(space::XS).grow(1.0).min_w(0.0).child(
        text(v.title.clone())
            .font(ty::HEADING)
            .color(t.text)
            .truncate()
            .w_full()
            .help(v.title.clone()),
    );
    if let Some(d) = &v.detail {
        words = words.child(
            text(d.clone())
                .font(ty::BODY)
                .color(t.muted)
                .wrap()
                .w_full(),
        );
    }
    let mut actions = row().gap(space::S).center_y();
    if let (Kind::Undo, Some(entry)) = (v.kind, v.undo.clone()) {
        actions = actions.child(
            Button::new(t, format!("toast/{id}/undo"), "Undo", Tier::Secondary)
                .compact()
                .build()
                .on_press(move |s: &mut State| s.run_undo(id, &entry)),
        );
    }
    if let (Kind::Failure, Some(err), Some(run)) = (v.kind, &v.error, v.retry.clone())
        && let Some(action) = error::presentation(err).action
    {
        actions = actions.child(
            Button::new(
                t,
                format!("toast/{id}/retry"),
                action.label,
                Tier::Secondary,
            )
            .compact()
            .build()
            .on_press(move |s: &mut State| {
                s.toasts.dismiss(id, s.clock);
                run(s);
            }),
        );
    }
    actions = actions.child(
        Button::new(t, format!("toast/{id}/close"), "Close", Tier::Quiet)
            .compact()
            .build()
            .on_press(move |s: &mut State| s.toasts.dismiss(id, s.clock)),
    );
    if let (Some(err), true) = (&v.error, v.kind == Kind::Failure) {
        let copy = err.detail.clone();
        words = words.child(error::details(
            t,
            &format!("toast/{id}/details"),
            err,
            v.details_open,
            move |s: &mut State| s.toasts.toggle_details(id),
            move |_: &mut State, tx: &mut Tx| tx.copy(copy.clone()),
        ));
    }
    let card = super::console::elevate(t, col(), super::console::FLOATING)
        .key(format!("toast/{id}"))
        .w(WIDTH)
        .padding(space::M)
        .radius(space::CORNER_PANEL)
        .continuous_corners()
        .fill(t.frame)
        .border(1.0, t.edge)
        .transition(toast_transition(reduced, up))
        .transition_motion(
            Curve::tween(motion::SHEET_IN, Easing::EASE_OUT),
            Curve::tween(motion::SHEET_OUT, Easing::EASE_IN),
        )
        .gap(space::S)
        .child(
            row()
                .w_full()
                .gap(space::S)
                .items_start()
                .child(kind_icon(t, v.kind))
                .child(words),
        )
        .child(
            row()
                .key(format!("toast/{id}/actions"))
                .w_full()
                .justify_end()
                .child(actions),
        );
    let sentence = match &v.detail {
        Some(d) => format!("{}. {d}", v.title),
        None => v.title.clone(),
    };
    let (live, role) = if v.kind == Kind::Failure {
        (LiveRegion::Assertive, "alert")
    } else {
        (LiveRegion::Polite, "status")
    };
    HeadlessToast::new(format!("toast/{id}/live"))
        .role(role)
        .live_region(live)
        .label(sentence)
        .on_hover_change(|s: &mut State, over: bool, _: &mut Tx| {
            let now = s.clock;
            s.toasts.hover(over, now);
        })
        .content(card)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::error::ErrorCode;

    #[test]
    fn a_toast_stays_four_seconds_eight_with_undo_and_a_failure_until_dismissed() {
        assert_eq!(Toast::info("x").secs(), Some(4.0));
        assert_eq!(
            Toast::undo("x", Undo::Revert(entry("on"))).secs(),
            Some(8.0)
        );
        let f = Toast::failure(AppError::new(ErrorCode::WriteFailed, "d"), None);
        assert_eq!(f.secs(), None);
    }

    #[test]
    fn at_most_three_show_and_the_oldest_goes_first() {
        let mut q = Toasts::default();
        for i in 0..5 {
            q.push(0.0, Toast::info(format!("t{i}")));
        }
        let titles: Vec<&str> = q
            .visible()
            .iter()
            .map(|e| e.options.title.as_str())
            .collect();
        assert_eq!(titles, ["t2", "t3", "t4"]);
    }

    #[test]
    fn info_toasts_expire_and_failures_stay() {
        let mut q = Toasts::default();
        q.push(0.0, Toast::info("done"));
        q.push(0.0, Toast::undo("moved", Undo::Revert(entry("on"))));
        q.push(
            0.0,
            Toast::failure(AppError::new(ErrorCode::WriteFailed, "d"), None),
        );
        assert!(!q.tick(3.9));
        assert!(q.tick(4.1), "the plain one went");
        assert_eq!(q.len(), 2);
        assert!(q.tick(8.1), "the undo one went");
        assert_eq!(q.len(), 1);
        assert!(!q.tick(10_000.0), "the failure stays");
    }

    #[test]
    fn hovering_pauses_the_time() {
        let mut q = Toasts::default();
        q.push(0.0, Toast::info("done"));
        q.hover(true, 1.0);
        assert!(!q.tick(60.0));
        q.hover(false, 60.0);
        assert!(!q.tick(62.0));
        assert!(q.tick(64.0), "3 seconds were left");
    }

    #[test]
    fn the_same_words_again_update_in_place() {
        let mut q = Toasts::default();
        q.push(0.0, Toast::info("Saved"));
        q.push(1.0, Toast::info("Saved"));
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn a_failure_shows_the_presentation_and_details_toggle() {
        let mut q = Toasts::default();
        q.push(
            0.0,
            Toast::failure(AppError::new(ErrorCode::WriteFailed, "exit 1"), None),
        );
        let e = &q.visible()[0];
        assert_eq!(e.options.title, "Cyber couldn't save that");
        assert!(!e.options.details_open);
        let id = e.id;
        q.toggle_details(id);
        assert!(q.visible()[0].options.details_open);
    }

    #[test]
    fn toasts_sit_above_homes_tab_strip_and_otherwise_a_page_margin_up() {
        assert_eq!(bottom_inset(false), 20.0);
        assert_eq!(bottom_inset(true), 66.0);
    }

    #[test]
    fn only_a_completed_action_gets_the_success_check() {
        assert_eq!(glyph_of(Kind::Done), Icon::Done);
        assert_eq!(glyph_of(Kind::Undo), Icon::Done);
        assert_eq!(glyph_of(Kind::Info), Icon::Info);
        assert_eq!(glyph_of(Kind::Warning), Icon::Warning);
        assert_eq!(glyph_of(Kind::Failure), Icon::Failed);
        assert_eq!(Toast::info("x").0.kind, Kind::Info);
        assert_eq!(Toast::refused("x").0.kind, Kind::Warning);
    }

    #[test]
    fn a_refusal_stays_eight_seconds_and_a_refusing_state_pushes_one() {
        assert_eq!(Toast::refused("x").secs(), Some(8.0));
        let mut s = State {
            person: crate::loadout_edit::Person {
                agent: Some(("CLAUDECODE", "Claude Code")),
                headless: false,
            },
            ..State::default()
        };
        assert!(s.refuse());
        let e = &s.toasts.visible()[0];
        assert_eq!(e.options.kind, Kind::Warning);
        assert_eq!(e.options.title, "Changes are off");
        s.person = crate::loadout_edit::Person::present();
        assert!(!s.refuse());
        assert_eq!(s.toasts.len(), 1);
    }

    #[test]
    fn a_sheet_moves_the_toasts_to_the_top() {
        let mut s = State {
            person: crate::loadout_edit::Person::present(),
            ..State::default()
        };
        assert!(!s.sheet_open());
        s.acts.sheet = Some(crate::actions::Sheet::Rules {
            trigger: String::new(),
            current: None,
        });
        assert!(s.sheet_open());
    }

    fn entry(after: &str) -> Revert {
        Revert {
            label: "auto-keep".to_owned(),
            before: "off".to_owned(),
            after: after.to_owned(),
            read: Arc::new(|s: &State| s.problem.clone().unwrap_or_default()),
            apply: Arc::new(|s: &mut State, v: &str| s.problem = Some(v.to_owned())),
        }
    }

    fn undo_id(s: &State) -> u64 {
        s.toasts
            .visible()
            .iter()
            .find(|e| e.options.kind == Kind::Undo)
            .map(|e| e.id)
            .unwrap()
    }

    fn press_undo(s: &mut State) {
        let id = undo_id(s);
        let entry = s
            .toasts
            .visible()
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.options.undo.clone())
            .unwrap();
        s.run_undo(id, &entry);
    }

    #[test]
    fn undo_applies_only_while_the_value_is_still_what_the_change_left() {
        let e = entry("on");
        assert!(e.applies("on"));
        assert!(!e.applies("off"));
        assert!(!e.applies("other"));
    }

    #[test]
    fn a_toasts_undo_puts_the_old_value_back_when_nothing_changed_since() {
        let mut s = State {
            problem: Some("on".to_owned()),
            ..State::default()
        };
        s.toast_undo("Turned auto-keep on", Undo::Revert(entry("on")));
        press_undo(&mut s);
        assert_eq!(s.problem.as_deref(), Some("off"));
        assert_eq!(
            s.toasts.visible().last().map(|e| e.options.title.as_str()),
            Some("Undid auto-keep")
        );
        assert!(
            s.toasts
                .visible()
                .iter()
                .all(|e| e.options.kind != Kind::Undo),
            "the UNDO toast went with its press"
        );
    }

    #[test]
    fn a_toasts_undo_refuses_with_one_sentence_when_the_item_changed_since() {
        let mut s = State {
            problem: Some("changed elsewhere".to_owned()),
            ..State::default()
        };
        s.toast_undo("Turned auto-keep on", Undo::Revert(entry("on")));
        press_undo(&mut s);
        assert_eq!(
            s.problem.as_deref(),
            Some("changed elsewhere"),
            "nothing was written"
        );
        assert_eq!(
            s.toasts.visible().last().map(|e| e.options.title.as_str()),
            Some("Changed since; nothing undone")
        );
    }

    #[test]
    fn each_toast_undoes_only_its_own_item() {
        let mut s = State {
            problem: Some("on".to_owned()),
            ..State::default()
        };
        let mut other = entry("on");
        other.label = "the other".to_owned();
        other.apply =
            Arc::new(|s: &mut State, _: &str| s.problem = Some("other undone".to_owned()));
        s.toast_undo("First", Undo::Revert(entry("on")));
        s.toast_undo("Second", Undo::Revert(other));
        let first = s
            .toasts
            .visible()
            .iter()
            .find(|e| e.options.title == "First")
            .map(|e| (e.id, e.options.undo.clone().unwrap()))
            .unwrap();
        s.run_undo(first.0, &first.1);
        assert_eq!(s.problem.as_deref(), Some("off"));
    }

    #[test]
    fn a_sheet_undo_opens_its_sheet_and_says_nothing_was_undone_until_the_sheet_confirms() {
        let mut s = State::default();
        s.toast_undo(
            "Saved craft",
            Undo::sheet(|s: &mut State| s.problem = Some("sheet opened".to_owned())),
        );
        press_undo(&mut s);
        assert_eq!(s.problem.as_deref(), Some("sheet opened"));
        assert!(
            s.toasts
                .visible()
                .iter()
                .all(|e| !e.options.title.starts_with("Undid")),
            "no done toast before the sheet's confirm lands"
        );
        assert!(
            s.toasts
                .visible()
                .iter()
                .all(|e| e.options.kind != Kind::Undo),
            "the UNDO toast went with the press"
        );
    }
}
