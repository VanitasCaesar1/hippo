use cyber_core::usage::local_offset_at;
use rune::{Cx, El, col, el, row, text};
use time::OffsetDateTime;

use crate::State;
use crate::data::{Hooks, Tone};
use crate::tokens::{Tokens, space};
use crate::ui::button::icon_button;
use crate::ui::console;
use crate::ui::ty;

pub const TOP_BAR: f32 = 48.0;
pub const TRAFFIC_LIGHTS: f32 = 78.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Home,
    Memory,
    Loadout,
    Settings,
}

impl Section {
    pub const ALL: [Section; 3] = [Section::Home, Section::Loadout, Section::Settings];

    pub fn label(self) -> &'static str {
        match self {
            Section::Home => "Home",
            Section::Memory => "Memory",
            Section::Loadout => "Loadout",
            Section::Settings => "Settings",
        }
    }

    pub fn index(self) -> usize {
        Section::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

pub fn window(s: &State, cx: &mut Cx<State>) -> El {
    let t = Tokens::for_appearance(s.appearance.dark(cx.system_dark()));
    let (view_w, view_h) = cx.window_size();
    let applied = s.zoom_applied.get();
    let window = (view_w * applied, view_h * applied);
    let k = s.zoom.fit(window, space::WINDOW_MIN);
    cx.zoom(k);
    cx.titlebar_height(TOP_BAR * k);
    s.zoom_applied.set(k);
    s.window_points.set(window);
    let leading = cx.chrome_insets().leading.max(TRAFFIC_LIGHTS / k);
    let window_w = window.0 / k;
    s.narrow.set(window_w < crate::sidebar::FITS_FROM);
    crate::settings_view::set_compact(
        window_w - s.sidebar_width() < crate::settings_view::COMPACT_BELOW,
    );
    s.home_view.reduce_motion.set(cx.is_reduced_motion());
    crate::ui::button::set_reduced_motion(cx.is_reduced_motion());
    crate::ui::button::set_writes_off(s.person.notice());
    cx.help_look(crate::ui::console::help_look(&t, cx.is_reduced_motion()));
    cx.tab_into_view();
    if s.section == Section::Loadout
        && let Some(w) = cx.layout_with("loadout/sockets", |r| r[2])
    {
        s.sockets_w.set(w);
    }
    if s.welcome_open() || s.welcome_asking() {
        let toasts = crate::ui::toast::layer(&t, s, crate::ui::toast::bottom_inset(false));
        let page = crate::welcome_view::screen(&t, s, leading, window_w, cx.is_reduced_motion());
        let window = row()
            .key("window")
            .w_full()
            .h_full()
            .fill(t.canvas)
            .child(page);
        return rune_kit::root(window, toasts);
    }
    let body = match s.section {
        _ if s.parts => crate::parts::screen(&t, s),
        Section::Home => crate::home::screen(&t, s),
        Section::Loadout => crate::loadout_view::screen(&t, s),
        Section::Settings => crate::settings_view::screen(&t, s),
        other => placeholder(&t, other),
    }
    .instant_entrances()
    .transition(rune::Transition::none());
    let mut layer = Vec::new();
    crate::sheet::build(&t, s, &mut layer);
    crate::actions::build(&t, s, &mut layer);
    crate::loadout_sheet::build(&t, s, &mut layer);
    layer.extend(crate::ui::toast::layer(
        &t,
        s,
        crate::ui::toast::bottom_inset(s.section == Section::Home)
            + if s.section == Section::Loadout {
                crate::loadout_view::toast_lift(s)
            } else {
                0.0
            },
    ));
    let mut window = row().key("window").w_full().h_full().fill(t.canvas);
    if s.sidebar_shown() {
        window = window.child(console::appear(
            crate::sidebar::build(&t, s, leading),
            rune::Edge::Leading,
            cx.is_reduced_motion(),
        ));
    }
    let window = window.child(
        col()
            .key("main")
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .child(toolbar(
                &t,
                s,
                leading,
                if s.section == Section::Home && !s.parts {
                    s.next_step_in_top_bar()
                } else {
                    None
                },
            ))
            .children(s.person.notice().map(|why| {
                crate::ui::state::notice(&t, "chrome/agent-notice", Tone::Warn, &why, None)
            }))
            .child(
                el().key("body")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(if s.section == Section::Home {
                        0.0
                    } else {
                        space::PAGE
                    })
                    .child(body),
            ),
    );
    rune_kit::root(window, layer)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub words: String,
    pub full: String,
    pub tone: Option<Tone>,
}

impl Reading {
    pub fn of(hooks: &Hooks) -> Reading {
        let agents = |n: usize| format!("{n} agent{}", if n == 1 { "" } else { "s" });
        match (hooks.found, hooks.tone) {
            (0, _) => Reading {
                words: "No agent found".to_owned(),
                full: "Hooks: no agent found. Cyber looks for the agents it supports in their usual folders.".to_owned(),
                tone: None,
            },
            (_, Tone::Ok) => Reading {
                words: format!("Hooks set up for {}", agents(hooks.with_hook)),
                full: format!(
                    "Hooks: every agent found has its hook, {}.",
                    agents(hooks.with_hook)
                ),
                tone: Some(Tone::Ok),
            },
            (_, Tone::Warn) if hooks.with_hook == hooks.found => Reading {
                words: format!(
                    "{} to set up",
                    if hooks.missing == 1 {
                        "1 hook".to_owned()
                    } else {
                        format!("{} hooks", hooks.missing)
                    }
                ),
                full: format!(
                    "Hooks: {}. Set up hooks adds it.",
                    crate::data::missing_hooks(hooks.missing)
                ),
                tone: Some(Tone::Warn),
            },
            (_, Tone::Warn) => Reading {
                words: needs_hook(hooks.found - hooks.with_hook),
                full: format!(
                    "Hooks: {} of {} agents found have their hook. Check which in Settings, Agents.",
                    hooks.with_hook, hooks.found
                ),
                tone: Some(Tone::Warn),
            },
            (_, Tone::Bad) => Reading {
                words: "Sessions start without memory".to_owned(),
                full: format!(
                    "Hooks: {} of {} agents found have their hook, and sessions are starting without memory. See Settings, Agents.",
                    hooks.with_hook, hooks.found
                ),
                tone: Some(Tone::Bad),
            },
        }
    }

    pub fn dot(&self, t: &Tokens) -> El {
        crate::ui::state::dot_of(t, self.tone)
    }
}

fn needs_hook(n: usize) -> String {
    if n == 1 {
        "1 agent needs its hook".to_owned()
    } else {
        format!("{n} agents need their hook")
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Read {
    pub at: Option<OffsetDateTime>,
    pub reading: bool,
}

pub fn local_now() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    now.to_offset(local_offset_at(now))
}

impl Read {
    pub fn words(&self) -> Option<String> {
        if self.reading {
            return Some("Reading".to_owned());
        }
        self.at
            .map(|t| format!("Read {:02}:{:02}", t.hour(), t.minute()))
    }
}

fn toolbar(t: &Tokens, s: &State, inset: f32, next: Option<crate::ui::error::Action>) -> El {
    let title = if s.parts { "Parts" } else { s.section.label() };
    let toggle_name = if s.sidebar_shown() {
        "Hide sidebar"
    } else {
        "Show sidebar"
    };
    let mut bar = row()
        .key("top-bar")
        .w_full()
        .h(TOP_BAR)
        .center_y()
        .gap(space::XS)
        .fill(t.frame)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.edge)
        .window_drag()
        .child(el().w(if s.sidebar_shown() { space::S } else { inset }))
        .child(
            icon_button(
                t,
                "toolbar/sidebar",
                toggle_name,
                toggle_name,
                crate::ui::icons::icon(
                    crate::ui::icons::Icon::Sidebar,
                    if s.sidebar_shown() { t.text } else { t.muted },
                    18.0,
                ),
            )
            .help_keys([
                rune::HelpKey::ctrl(),
                rune::HelpKey::cmd(),
                rune::HelpKey::text("S"),
            ])
            .on_press(|s: &mut State| s.toggle_sidebar()),
        );
    if !s.sidebar_shown() {
        bar = bar.child(
            icon_button(t, "search", "Search", "Search", console::search_glyph(t))
                .help_keys([rune::HelpKey::cmd(), rune::HelpKey::text("K")])
                .on_press(|s: &mut State| s.toggle_search()),
        );
    }
    bar = bar
        .child(el().w(space::S))
        .child(
            row()
                .key("toolbar/title")
                .role("heading")
                .level(2)
                .label(title)
                .child(
                    text(title.to_owned())
                        .font(ty::HEADING)
                        .color(t.text)
                        .a11y_hidden(),
                ),
        )
        .child(el().grow(1.0));
    if let Some(action) = next {
        bar = bar.child(crate::ui::error::primary_action_button(
            t,
            "top-bar/next",
            &action,
        ));
    }
    bar.child(el().w(space::M))
}

fn placeholder(t: &Tokens, section: Section) -> El {
    el().key(format!("placeholder/{}", section.label().to_lowercase()))
        .w_full()
        .h_full()
        .child(crate::ui::state::block(
            t,
            &format!("placeholder/{}", section.label().to_lowercase()),
            crate::ui::state::EmptyKind::NotHereYet,
            Some(crate::ui::state::Preview::Notes),
            &format!("{} comes in a later version", section.label()),
            Some("Until then, Home shows what Cyber learned."),
            Some(
                crate::ui::button::Button::new(
                    t,
                    "placeholder/home",
                    "Open Home",
                    crate::ui::button::Tier::Secondary,
                )
                .build()
                .on_press(|s: &mut State| s.go(Section::Home)),
            ),
            crate::ui::state::BlockSize::Full,
        ))
}
