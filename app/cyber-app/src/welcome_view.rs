use rune::{AnimExt, Curve, Easing, El, ScrollSpec, Transition, Tx, col, el, row, text};

use crate::State;
use crate::data::{Tone, agent_name};
use crate::onboard::{self, Quote, Reading};
use crate::shell::TOP_BAR;
use crate::tokens::{Tokens, motion, space};
use crate::ui::button::{Button, Tier, screen_primary};
use crate::ui::icons::{self, Icon};
use crate::ui::state::{self, BlockSize, EmptyKind, Preview};
use crate::ui::{console, ty};
use crate::welcome::{CAPSULE, Moving, Probe, ReadState, Step, Welcome, counting_sentence};

const COLUMN_GAP: f32 = space::L;
const QUOTE_FADE_IN: Easing = Easing::EASE_OUT;
const QUOTE_FADE_OUT: Easing = Easing::EASE_IN;

pub fn screen(t: &Tokens, s: &State, leading: f32, window_w: f32, reduced: bool) -> El {
    let page = col().key("welcome").w_full().h_full().fill(t.canvas);
    let Some(w) = s.welcome_shown() else {
        return page.child(top_bar(t, None, leading));
    };
    let column_w = ((window_w - 2.0 * space::PAGE - COLUMN_GAP) / 3.0).max(space::WELCOME_COLUMN);
    page.child(top_bar(t, Some(w), leading)).child(
        row()
            .key("welcome/frame")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(space::PAGE)
            .gap(COLUMN_GAP)
            .child(evidence(t, s, w, reduced))
            .child(column(t, s, w, column_w, reduced)),
    )
}

fn top_bar(t: &Tokens, w: Option<&Welcome>, leading: f32) -> El {
    row()
        .key("welcome/top-bar")
        .w_full()
        .h(TOP_BAR)
        .center_y()
        .fill(t.frame)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.edge)
        .window_drag()
        .child(el().w(leading))
        .child(el().grow(1.0))
        .children(w.map(|w| capsule(t, w)))
        .child(el().grow(1.0))
        .child(el().w(leading))
}

fn capsule(t: &Tokens, w: &Welcome) -> El {
    let at = w.step.capsule();
    let mut list = console::rounded(row())
        .key("welcome/capsule")
        .role("list")
        .label("Setup steps")
        .fill(t.track)
        .padding(console::SEGMENT_PAD)
        .gap(console::SEGMENT_PAD);
    for (i, name) in CAPSULE.iter().enumerate() {
        let current = at == Some(i);
        let done = at.is_some_and(|a| i < a);
        let mut item = console::rounded(row())
            .key(format!("welcome/step/{}", name.to_lowercase()))
            .role("listitem")
            .label(if done {
                format!("{name}, done")
            } else {
                (*name).to_owned()
            })
            .a11y_selected(current)
            .h(space::WELCOME_STEP_H)
            .px(space::M)
            .gap(space::SNUG)
            .center_y();
        if current {
            item = item.fill(t.button).border(1.0, t.edge);
        }
        if done {
            item = item.child(
                el().size(space::WELCOME_DOT, space::WELCOME_DOT)
                    .radius(space::WELCOME_DOT / 2.0)
                    .fill(t.text)
                    .a11y_hidden(),
            );
        }
        list = list.child(
            item.child(
                text((*name).to_owned())
                    .font(ty::TITLE)
                    .color(if current { t.text } else { t.muted })
                    .a11y_hidden(),
            ),
        );
    }
    list
}

struct Words {
    headline: String,
    sentence: String,
    primary: &'static str,
    leave: &'static str,
    because: Option<String>,
}

fn words(w: &Welcome) -> Words {
    match w.step {
        Step::Hello => Words {
            headline: "Teach your agents.".to_owned(),
            sentence: "Cyber reads your coding agent sessions on this Mac and turns what you keep correcting into rules. Nothing leaves this Mac until you press Draft rules.".to_owned(),
            primary: "Set up Cyber",
            leave: "Skip setup",
            because: None,
        },
        Step::Install => Words {
            headline: "Cyber is installed.".to_owned(),
            sentence: "Welcome runs the copy shown here.".to_owned(),
            primary: "Find agents",
            leave: "Skip setup",
            because: w
                .engine
                .is_none()
                .then(|| "Cyber isn't installed where the app looks.".to_owned()),
        },
        Step::Detect => detect_words(w),
        Step::Index => index_words(w),
    }
}

fn detect_words(w: &Welcome) -> Words {
    let mut out = Words {
        headline: "Which agents to read?".to_owned(),
        sentence: "Looking for agents on this Mac.".to_owned(),
        primary: "Read sessions",
        leave: "Skip setup",
        because: Some("Cyber is still looking.".to_owned()),
    };
    match &w.detect {
        Probe::Idle | Probe::Pending(_) => {}
        Probe::Failed(_) => {
            out.sentence = "Cyber couldn't look for agents.".to_owned();
            out.because = Some("Look again first.".to_owned());
        }
        Probe::Ready(d) if d.agents.is_empty() => {
            out.headline = "No agents found.".to_owned();
            out.sentence = format!(
                "Cyber looked in {}.",
                onboard::plural(d.looked_in.len() as u64, "folder", "folders")
            );
            out.because = Some("There is nothing to read.".to_owned());
        }
        Probe::Ready(d) => {
            let found: u64 = d.agents.iter().map(|a| a.sessions).sum();
            if w.ticks.iter().any(|t| *t) {
                out.sentence = format!(
                    "Cyber found {} and {} on this Mac. Untick any to leave them out.",
                    onboard::plural(d.agents.len() as u64, "agent", "agents"),
                    onboard::plural(found, "session", "sessions")
                );
                out.because = match &w.read {
                    ReadState::Running => None,
                    ReadState::Failed(_) => Some("The read stopped. Look again.".to_owned()),
                    ReadState::Idle => Some("Cyber is still getting ready.".to_owned()),
                };
            } else {
                out.sentence = "Tick one agent to read.".to_owned();
                out.because = Some("Tick one agent to read.".to_owned());
            }
        }
    }
    out
}

fn index_words(w: &Welcome) -> Words {
    let r = &w.reading;
    let mut out = Words {
        headline: "Counting your corrections.".to_owned(),
        sentence: counting_sentence(r),
        primary: "Draft rules",
        leave: "Skip drafting",
        because: Some("Cyber is still reading.".to_owned()),
    };
    if let Some(why) = &r.failed {
        out.headline = "The read stopped.".to_owned();
        out.sentence = first_line(why);
        out.because = Some("The read stopped.".to_owned());
        return out;
    }
    let Some(ranked) = r.ranked() else {
        return out;
    };
    if ranked.top.is_empty() {
        out.headline = "No repeated corrections.".to_owned();
        out.sentence = "Cyber found nothing you corrected twice in 30 days.".to_owned();
        out.because = Some("There is nothing to draft from.".to_owned());
        return out;
    }
    out.headline = "Your repeated corrections.".to_owned();
    let n = ranked.top.len();
    let most = match n {
        1 => "The one you repeated most:".to_owned(),
        3 => "The three you repeated most:".to_owned(),
        n => format!("The {n} you repeated most:"),
    };
    out.sentence = format!(
        "You corrected your agents {} in 30 days. {most}",
        onboard::plural(ranked.corrections, "time", "times")
    );
    out.because = if !r.ended {
        Some("Cyber is still reading older sessions.".to_owned())
    } else {
        match &w.estimate {
            Some(e) if !e.model_found => Some("Add a model to draft rules.".to_owned()),
            Some(e) if e.calls == 0 => Some("There is nothing to draft from.".to_owned()),
            Some(_) => None,
            None => Some("Cyber is working out the calls.".to_owned()),
        }
    };
    out
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or_default().trim().to_owned()
}

fn consent(w: &Welcome) -> Option<String> {
    if w.step != Step::Index || !w.reading.ended {
        return None;
    }
    let e = w.estimate.as_ref()?;
    if !e.model_found {
        return Some(format!(
            "Cyber looks for {} on this Mac and found none.",
            onboard::list(&e.looked_for)
        ));
    }
    (e.calls > 0).then(|| {
        format!(
            "Next, Cyber drafts rules with {}: about {}. The redacted turns go to your model provider and nowhere else. Drafts can be wrong, and redaction is pattern matching.",
            e.command,
            onboard::plural(e.calls as u64, "call", "calls")
        )
    })
}

fn tween(secs: f32, easing: Easing) -> Curve {
    Curve::tween(secs, easing)
}

fn slide(w: &Welcome, key: String, body: El, reduced: bool) -> El {
    let shift = motion::STEP.shift;
    let dir = |m: &Moving| if m.back { -1.0 } else { 1.0 };
    let enter = Transition::offset(w.moving.as_ref().map_or(0.0, |m| shift * dir(m)), 0.0)
        .combined(Transition::opacity());
    let base = body.key(key);
    if reduced {
        return base.transition(Transition::none());
    }
    let base = base
        .transition(Transition::asymmetric(enter, Transition::none()))
        .transition_motion(
            tween(motion::STEP.enter, Easing::EASE_OUT),
            tween(motion::STEP.exit, Easing::EASE_IN),
        );
    match w.moving.as_ref().filter(|m| m.leaving()) {
        Some(m) => base
            .offset(-shift * dir(m), 0.0)
            .offset_motion(tween(motion::STEP.exit, Easing::EASE_IN))
            .opacity(0.0)
            .opacity_motion(tween(motion::STEP.exit, Easing::EASE_IN)),
        None => base,
    }
}

fn arriving(w: &Welcome, index: usize, reduced: bool, e: El) -> El {
    if w.step != Step::Hello {
        return e;
    }
    let (opacity, blur) = match w.frozen {
        Some(p) => (p, motion::ARRIVE.blur * (1.0 - p)),
        None if w.arrived || reduced => (1.0, 0.0),
        None => (0.0, motion::ARRIVE.blur),
    };
    let curve =
        tween(motion::ARRIVE.enter, Easing::EASE_OUT).delay(index as f32 * motion::ARRIVE.gap);
    e.opacity(opacity)
        .opacity_motion(curve)
        .blur(blur)
        .blur_motion(curve)
}

fn column(t: &Tokens, s: &State, w: &Welcome, width: f32, reduced: bool) -> El {
    let words = words(w);
    let body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(space::COZY)
        .child(arriving(
            w,
            0,
            reduced,
            text(words.headline.clone())
                .key("welcome/headline")
                .font(ty::ITEM)
                .color(t.text)
                .wrap()
                .role("heading")
                .level(1),
        ))
        .child(arriving(
            w,
            1,
            reduced,
            text(words.sentence.clone())
                .key("welcome/sentence")
                .font(ty::BODY)
                .color(t.muted)
                .wrap(),
        ));
    let mut panel = console::panel(t)
        .key("welcome/column")
        .w(width)
        .h_full()
        .gap(space::L)
        .child(slide(
            w,
            format!("welcome/{}/column", w.step.name()),
            body,
            reduced,
        ));
    if let Some(note) = consent(w) {
        panel = panel.child(
            row()
                .key("welcome/consent")
                .role("note")
                .label(note.clone())
                .w_full()
                .gap(space::S)
                .child(icons::icon(Icon::Info, t.muted, space::MARK).a11y_hidden())
                .child(
                    text(note)
                        .font(ty::CAPTION)
                        .color(t.muted)
                        .wrap()
                        .grow(1.0)
                        .a11y_hidden(),
                ),
        );
    }
    panel.child(foot(t, s, w, &words, reduced))
}

fn foot(t: &Tokens, _s: &State, w: &Welcome, words: &Words, reduced: bool) -> El {
    let leave = Button::new(t, "welcome/leave", words.leave, Tier::Secondary)
        .writes()
        .build()
        .on_press(|s: &mut State| {
            s.welcome_leave();
        });
    let mut primary = screen_primary(t, "welcome/primary", words.primary).writes();
    if let Some(why) = &words.because {
        primary = primary.because(why.clone());
    }
    let primary = primary.build().on_press(|s: &mut State| {
        s.welcome_primary();
    });
    row()
        .key("welcome/foot")
        .w_full()
        .gap(space::S)
        .justify_end()
        .child(arriving(w, 2, reduced, leave))
        .child(arriving(w, 2, reduced, primary))
}

fn evidence(t: &Tokens, s: &State, w: &Welcome, reduced: bool) -> El {
    let body = match w.step {
        Step::Hello => hello_evidence(t),
        Step::Install => install_evidence(t, s, w),
        Step::Detect => detect_evidence(t, s, w),
        Step::Index => index_evidence(t, s, w, reduced),
    };
    let scroll = col()
        .key("welcome/evidence")
        .role("group")
        .label("What Cyber found")
        .focusable(true)
        .w_full()
        .h_full()
        .padding(space::L)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(space::SCROLL_FADE)
        .child(slide(
            w,
            format!("welcome/{}/evidence", w.step.name()),
            body.w_full(),
            reduced,
        ));
    console::rounded_panel(col())
        .key("welcome/evidence-panel")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(t.frame)
        .border(1.0, t.edge)
        .child(scroll)
}

fn hello_evidence(t: &Tokens) -> El {
    col()
        .h_full()
        .w_full()
        .center()
        .child(state::preview(t, Preview::Rows(3)))
}

fn fact(t: &Tokens, key: &str, label: &str, value: El) -> El {
    row()
        .key(key.to_owned())
        .role("group")
        .label(label.to_owned())
        .w_full()
        .min_h(space::ROW_COMPACT)
        .gap(space::L)
        .center_y()
        .child(
            text(label.to_owned())
                .font(ty::BODY)
                .color(t.muted)
                .w(space::FACT_LABEL)
                .a11y_hidden(),
        )
        .child(value)
}

fn tilde(path: &std::path::Path, user: Option<&std::path::Path>) -> String {
    match user.and_then(|u| path.strip_prefix(u).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn install_evidence(t: &Tokens, s: &State, w: &Welcome) -> El {
    let user = s.dirs.user_home.as_deref();
    let mut out = col().w_full().gap(space::S);
    match &w.engine {
        None => {
            return state::block(
                t,
                "welcome/install",
                EmptyKind::NotHereYet,
                Some(Preview::Rows(2)),
                "Cyber isn't here",
                Some("Install the cyber command, then open Welcome again."),
                None,
                BlockSize::Full,
            );
        }
        Some(e) => {
            let path = tilde(&e.path, user);
            out = out
                .child(fact(
                    t,
                    "welcome/engine/path",
                    "Where",
                    text(path.clone())
                        .font(ty::MONO)
                        .color(t.text)
                        .grow(1.0)
                        .a11y_hidden(),
                ))
                .child(fact(
                    t,
                    "welcome/engine/version",
                    "Version",
                    text(e.version.clone().unwrap_or_else(|| "Checking".to_owned()))
                        .font(ty::BODY_NUMBER)
                        .color(t.text)
                        .a11y_hidden(),
                ));
            if !w.path_on_shell && path.starts_with("~/.local/bin") {
                let line = "export PATH=\"$HOME/.local/bin:$PATH\"".to_owned();
                let copy = line.clone();
                out = out.child(fact(
                    t,
                    "welcome/engine/path-line",
                    "On your PATH",
                    row()
                        .grow(1.0)
                        .gap(space::S)
                        .center_y()
                        .child(
                            text(line)
                                .font(ty::MONO)
                                .color(t.text)
                                .grow(1.0)
                                .wrap()
                                .a11y_hidden(),
                        )
                        .child(
                            Button::new(t, "welcome/engine/copy", "Copy line", Tier::Quiet)
                                .compact()
                                .build()
                                .on_press(move |_: &mut State, tx: &mut Tx| tx.copy(copy.clone())),
                        ),
                ));
            }
        }
    }
    out
}

fn tick_box(t: &Tokens, on: bool) -> El {
    let b = console::rounded(el())
        .size(space::WELCOME_TICK, space::WELCOME_TICK)
        .center();
    if on {
        b.fill(t.bright)
            .child(icons::icon(Icon::Done, t.bright_ink, space::MARK).a11y_hidden())
    } else {
        b.border(1.0, t.edge_strong)
    }
}

fn skeleton(t: &Tokens) -> El {
    let kit = t.kit();
    let mut out = col().key("welcome/detect/loading").w_full().gap(space::M);
    for _ in 0..3 {
        out = out.child(console::skeleton_bar(
            t,
            &kit,
            space::SKELETON_HIT,
            space::ROW_REGULAR,
        ));
    }
    out
}

fn detect_evidence(t: &Tokens, s: &State, w: &Welcome) -> El {
    let again = || {
        Button::new(t, "welcome/look-again", "Look again", Tier::Secondary)
            .build()
            .on_press(|s: &mut State| {
                s.welcome_look_again();
            })
    };
    match &w.detect {
        Probe::Idle => el(),
        Probe::Pending(since) => {
            if since.elapsed().as_secs_f32() >= motion::SKELETON_AFTER {
                skeleton(t)
            } else {
                el()
            }
        }
        Probe::Failed(why) => state::block(
            t,
            "welcome/detect",
            EmptyKind::NotHereYet,
            Some(Preview::Rows(3)),
            "Agents didn't load",
            Some(&first_line(why)),
            Some(again()),
            BlockSize::Full,
        ),
        Probe::Ready(d) if d.agents.is_empty() => state::block(
            t,
            "welcome/detect",
            EmptyKind::NotHereYet,
            Some(Preview::Rows(3)),
            "No agents found",
            (!d.looked_in.is_empty())
                .then(|| {
                    format!(
                        "Cyber looked in {}.",
                        d.looked_in
                            .iter()
                            .take(3)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .as_deref(),
            Some(again()),
            BlockSize::Full,
        ),
        Probe::Ready(d) => {
            let total = d.sessions(&w.ticks);
            let kit = t.kit();
            let mut out = col().w_full().gap(space::L);
            out = out.child(
                row()
                    .key("welcome/total")
                    .role("group")
                    .label(format!(
                        "{} to read",
                        onboard::plural(total, "session", "sessions")
                    ))
                    .gap(space::M)
                    .center_y()
                    .child(console::rolling(
                        &kit,
                        "welcome/total/n".to_owned(),
                        onboard::number(total),
                        ty::HERO,
                        t.text,
                        s.home_view.reduce_motion.get(),
                    ))
                    .child(
                        col()
                            .gap(space::TIGHT)
                            .child(
                                text(if total == 1 { "session" } else { "sessions" }.to_owned())
                                    .font(ty::BODY)
                                    .color(t.text)
                                    .a11y_hidden(),
                            )
                            .children(d.span().map(|(a, b)| {
                                text(onboard::span(a, b))
                                    .font(ty::CAPTION)
                                    .color(t.muted)
                                    .a11y_hidden()
                            })),
                    ),
            );
            let mut rows = console::inset(t)
                .key("welcome/agents")
                .w_full()
                .gap(space::TIGHT);
            for (i, (agent, folder)) in d.folders().into_iter().enumerate() {
                let on = w.ticks.get(i).copied().unwrap_or(false);
                let name = agent_name(&agent.tool);
                let shown = if folder.profile.is_empty() || folder.profile == "default" {
                    name.clone()
                } else {
                    format!("{name}, {}", folder.profile)
                };
                let span = match (agent.oldest, agent.newest) {
                    (Some(a), Some(b)) => format!(
                        "{} · {}",
                        onboard::plural(folder.files, "session", "sessions"),
                        onboard::span(a, b)
                    ),
                    _ => onboard::plural(folder.files, "session", "sessions"),
                };
                let r = row()
                    .key(format!("welcome/row/{i}"))
                    .role("checkbox")
                    .label(format!("{shown}, {span}"))
                    .checked(on)
                    .hit()
                    .w_full()
                    .min_h(space::WELCOME_ROW)
                    .px(space::S)
                    .gap(space::M)
                    .center_y()
                    .radius(space::CORNER)
                    .continuous_corners()
                    .hover_fill(t.raised)
                    .child(tick_box(t, on))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(space::TIGHT)
                            .child(text(shown).font(ty::ROW).color(t.text).a11y_hidden())
                            .child(
                                text(span)
                                    .font(ty::BODY_NUMBER)
                                    .color(t.muted)
                                    .a11y_hidden(),
                            ),
                    )
                    .children(folder.protected.then(|| {
                        text("Read after you confirm".to_owned())
                            .font(ty::CAPTION)
                            .color(t.muted)
                            .a11y_hidden()
                    }))
                    .on_press(move |s: &mut State| {
                        s.welcome_toggle(i);
                    });
                rows = rows.child(console::quick(console::focusable(r, t)));
            }
            out = out.child(rows);
            out.child(restore(t, w))
        }
    }
}

fn restore(t: &Tokens, w: &Welcome) -> El {
    let mut out = col().key("welcome/restore").w_full().gap(space::S).child(
        Button::new(t, "welcome/restore/open", "Restore a backup", Tier::Quiet)
            .disclosure(w.restore_open)
            .build()
            .on_press(|s: &mut State| {
                s.welcome_restore();
            }),
    );
    if w.restore_open {
        out = out
            .child(
                text(
                    "Run this in a terminal. Welcome closes when the restored home is there."
                        .to_owned(),
                )
                .font(ty::BODY)
                .color(t.muted)
                .wrap(),
            )
            .child(
                text("cyber restore".to_owned())
                    .key("welcome/restore/command")
                    .font(ty::MONO)
                    .color(t.text),
            );
    }
    out
}

fn appear(e: El, reduced: bool) -> El {
    e.transition(if reduced {
        Transition::none()
    } else {
        Transition::opacity()
    })
    .transition_motion(
        tween(motion::APPEAR.fade, QUOTE_FADE_IN),
        tween(motion::APPEAR.fade, QUOTE_FADE_OUT),
    )
}

fn quote_row(t: &Tokens, q: &Quote, reduced: bool) -> El {
    let last = q
        .last
        .map(|d| format!(" · last on {}", onboard::day(d)))
        .unwrap_or_default();
    let meta = format!("{}{last}", onboard::list(&q.agents));
    let r = row()
        .key(format!("welcome/quote/{}", q.id))
        .role("group")
        .label(format!(
            "“{}”, {}",
            q.quote,
            onboard::plural(q.count, "time", "times")
        ))
        .w_full()
        .gap(space::M)
        .py(space::S)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.edge)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(space::TIGHT)
                .child(
                    text(format!("“{}”", q.quote))
                        .font(ty::ROW)
                        .color(t.text)
                        .wrap()
                        .a11y_hidden(),
                )
                .child(
                    text(meta)
                        .font(ty::CAPTION)
                        .color(t.muted)
                        .wrap()
                        .a11y_hidden(),
                ),
        )
        .child(
            text(onboard::plural(q.count, "time", "times"))
                .font(ty::NUMBER)
                .color(t.text)
                .nowrap()
                .a11y_hidden(),
        );
    appear(r, reduced)
}

fn quote_list(t: &Tokens, key: &str, quotes: &[Quote], reduced: bool) -> El {
    let mut out = col().key(key.to_owned()).w_full();
    for q in quotes {
        out = out.child(quote_row(t, q, reduced));
    }
    out
}

fn per_agent(t: &Tokens, w: &Welcome) -> Option<El> {
    let d = w.detected()?;
    let mut out = row().key("welcome/per-agent").w_full().gap(space::XL);
    let mut at = 0;
    let mut any = false;
    for a in &d.agents {
        let n: u64 = a
            .folders
            .iter()
            .enumerate()
            .filter(|(i, _)| w.ticks.get(at + i).copied().unwrap_or(false))
            .map(|(_, f)| f.files)
            .sum();
        at += a.folders.len();
        if n == 0 {
            continue;
        }
        any = true;
        let name = agent_name(&a.tool);
        out = out.child(
            col()
                .key(format!("welcome/agent/{}", a.tool))
                .role("group")
                .label(format!(
                    "{name}, {}",
                    onboard::plural(n, "session", "sessions")
                ))
                .gap(space::TIGHT)
                .child(text(name).font(ty::BODY).color(t.muted).a11y_hidden())
                .child(
                    text(onboard::plural(n, "session", "sessions"))
                        .font(ty::NUMBER)
                        .color(t.text)
                        .a11y_hidden(),
                ),
        );
    }
    any.then_some(out)
}

fn hero(t: &Tokens, s: &State, r: &Reading) -> El {
    let kit = t.kit();
    let (n, unit) = match r.ranked() {
        Some(th) => (th.corrections, "corrections in 30 days".to_owned()),
        None => (
            r.corrections,
            format!(
                "corrections in {}",
                onboard::plural(r.sessions, "session", "sessions")
            ),
        ),
    };
    row()
        .key("welcome/hero")
        .role("group")
        .label(format!("{} {unit}", onboard::number(n)))
        .gap(space::M)
        .center_y()
        .child(console::rolling(
            &kit,
            "welcome/hero/n".to_owned(),
            onboard::number(n),
            ty::HERO,
            t.text,
            s.home_view.reduce_motion.get(),
        ))
        .child(text(unit).font(ty::BODY).color(t.text).a11y_hidden())
}

fn index_evidence(t: &Tokens, s: &State, w: &Welcome, reduced: bool) -> El {
    let r = &w.reading;
    if let Some(why) = &r.failed {
        return col().w_full().gap(space::M).child(crate::ui::state::notice(
            t,
            "welcome/index/failed",
            Tone::Bad,
            &first_line(why),
            Some(
                Button::new(t, "welcome/index/retry", "Try again", Tier::Quiet)
                    .build()
                    .on_press(|s: &mut State| {
                        s.welcome_retry_index();
                    }),
            ),
        ));
    }
    let mut out = col().w_full().gap(space::L).child(hero(t, s, r));
    out = out.children(per_agent(t, w));
    match r.ranked() {
        Some(ranked) if ranked.top.is_empty() => out.child(state::block(
            t,
            "welcome/index",
            EmptyKind::Cleared,
            Some(Preview::Rows(2)),
            "No repeated corrections",
            Some("Nothing you corrected twice in 30 days."),
            None,
            BlockSize::Compact,
        )),
        Some(ranked) => {
            let mut section = col().key("welcome/ranked").w_full().gap(space::S);
            section = section.child(quote_list(t, "welcome/ranked/list", &ranked.top, reduced));
            if !r.ended {
                section = section.child(
                    text(format!(
                        "Reading older sessions: {} of {}.",
                        onboard::number(r.files_done),
                        onboard::number(r.files_total)
                    ))
                    .key("welcome/older")
                    .font(ty::BODY_NUMBER)
                    .color(t.muted)
                    .wrap(),
                );
            }
            out.child(appear(section, reduced))
        }
        None => {
            let mut section = col().key("welcome/so-far").w_full().gap(space::S).child(
                text("Quotes so far".to_owned())
                    .font(ty::HEADING)
                    .color(t.text)
                    .role("heading")
                    .level(2),
            );
            section = section.child(quote_list(
                t,
                "welcome/so-far/list",
                r.shown_quotes(),
                reduced,
            ));
            out.child(appear(section, reduced))
        }
    }
}
