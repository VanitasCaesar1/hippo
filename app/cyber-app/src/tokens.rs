use rune::Color;
use rune::color::hex;
use rune_kit::{Kit, PaletteFocus, PaletteSeed, Radius};

use crate::ui::state::Marks;

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    pub canvas: Color,
    pub frame: Color,
    pub well: Color,
    pub raised: Color,
    pub edge: Color,
    pub edge_strong: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub meter_fill: Color,
    pub meter_track: Color,
    pub skeleton: Color,
    pub block: [Color; 3],
    pub bright: Color,
    pub bright_ink: Color,
    pub marks: crate::ui::state::Marks,
    pub shadow: (f32, f32, Color),
    pub button: Color,
    pub button_hover: Color,
    pub button_press: Color,
    pub bright_hover: Color,
    pub bright_press: Color,
    pub ring: Color,
    pub contact: Color,
    pub glint: Color,
    pub track: Color,
    pub thumb: Color,
    pub button_off: Color,
    pub drop_far: Color,
    pub drop_near: Color,
    pub knob_drop: Color,
    pub knob_ring: Color,
}

fn c(s: &str) -> Color {
    hex(s).unwrap_or(Color::WHITE)
}

pub struct AppIcon {
    pub top: Color,
    pub bottom: Color,
    pub mark: Color,
    pub die: Color,
}

pub struct Package {
    pub top: Color,
    pub bottom: Color,
    pub rim: Color,
    pub ink: Color,
    pub engrave: Color,
    pub pin: Color,
    pub pin_shade: Color,
    pub sheen: Color,
    pub sheen_fade: Color,
    pub etch: Color,
}

pub fn package(dark: bool) -> Package {
    if dark {
        Package {
            top: c("#3E3E3E"),
            bottom: c("#1C1C1C"),
            rim: c("#5A5A5A"),
            ink: c("#F2F2F2"),
            engrave: c("#575757"),
            pin: c("#A8A8A8"),
            pin_shade: c("#6E6E6E"),
            sheen: Color::WHITE.alpha(0.09),
            sheen_fade: Color::WHITE.alpha(0.0),
            etch: c("#F2F2F2").alpha(0.72),
        }
    } else {
        Package {
            top: c("#3A3A3A"),
            bottom: c("#151515"),
            rim: c("#0C0C0C"),
            ink: c("#F4F4F4"),
            engrave: c("#4C4C4C"),
            pin: c("#C4C4C4"),
            pin_shade: c("#8C8C8C"),
            sheen: Color::WHITE.alpha(0.09),
            sheen_fade: Color::WHITE.alpha(0.0),
            etch: c("#F4F4F4").alpha(0.72),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Led {
    pub fill: Color,
    pub shine: Color,
    pub fade: Color,
    pub glow: Color,
}

pub fn led(t: &Tokens) -> Led {
    let fill = crate::ui::state::tone_color(t, crate::data::Tone::Ok);
    Led {
        fill,
        shine: Color::WHITE.alpha(0.65),
        fade: fill.alpha(0.0),
        glow: fill.alpha(if t.dark { 0.7 } else { 0.35 }),
    }
}

pub fn app_icon() -> AppIcon {
    AppIcon {
        top: c("#202020"),
        bottom: c("#060606"),
        mark: c("#F4F4F4"),
        die: c("#79DC62"),
    }
}

pub const CLEAR: Color = Color::TRANSPARENT;

pub fn faded(c: Color, alpha: f32) -> Color {
    c.alpha(alpha)
}

impl Tokens {
    pub fn dark() -> Tokens {
        Tokens {
            dark: true,
            canvas: c("#080808"),
            frame: c("#111111"),
            well: c("#030303"),
            raised: c("#1A1A1A"),
            edge: c("#2F2F2F"),
            edge_strong: c("#6A6A6A"),
            text: c("#F4F4F4"),
            muted: c("#A0A0A0"),
            faint: c("#8A8A8A"),
            meter_fill: c("#CFCFCF"),
            meter_track: c("#333333"),
            skeleton: c("#383838"),
            block: [c("#333333"), c("#222222"), c("#151515")],
            bright: c("#F4F4F4"),
            bright_ink: c("#080808"),
            marks: Marks::new(c("#5FB346"), c("#D9A845"), c("#E0524F")),
            shadow: (18.0, 40.0, Color::BLACK.alpha(0.70)),
            button: c("#262626"),
            button_hover: c("#2E2E2E"),
            button_press: c("#383838"),
            bright_hover: c("#E0E0E0"),
            bright_press: c("#C6C6C6"),
            ring: Color::WHITE.alpha(0.10),
            contact: Color::BLACK.alpha(0.45),
            glint: Color::WHITE.alpha(0.07),
            track: c("#1C1C1C"),
            thumb: c("#3A3A3A"),
            button_off: c("#262626").alpha(0.5),
            drop_far: Color::BLACK.alpha(0.40),
            drop_near: Color::BLACK.alpha(0.35),
            knob_drop: Color::BLACK.alpha(0.45),
            knob_ring: Color::BLACK.alpha(0.30),
        }
    }

    pub fn light() -> Tokens {
        Tokens {
            dark: false,
            canvas: c("#EBEBEB"),
            frame: c("#FAFAFA"),
            well: c("#FFFFFF"),
            raised: c("#D8D8D8"),
            edge: c("#CFCFCF"),
            edge_strong: c("#757575"),
            text: c("#0B0B0B"),
            muted: c("#4A4A4A"),
            faint: c("#5A5A5A"),
            meter_fill: c("#2A2A2A"),
            meter_track: c("#C9C9C9"),
            skeleton: c("#BEBEBE"),
            block: [c("#FFFFFF"), c("#D4D4D4"), c("#C4C4C4")],
            bright: c("#0B0B0B"),
            bright_ink: c("#F4F4F4"),
            marks: Marks::new(c("#2E7D1F"), c("#8A6100"), c("#C42B2A")),
            shadow: (12.0, 28.0, Color::BLACK.alpha(0.12)),
            button: c("#FFFFFF"),
            button_hover: c("#F5F5F5"),
            button_press: c("#E6E6E6"),
            bright_hover: c("#2A2A2A"),
            bright_press: c("#3D3D3D"),
            ring: Color::BLACK.alpha(0.14),
            contact: Color::BLACK.alpha(0.10),
            glint: Color::TRANSPARENT,
            track: c("#E2E2E2"),
            thumb: c("#FFFFFF"),
            button_off: c("#FFFFFF").alpha(0.5),
            drop_far: Color::BLACK.alpha(0.06),
            drop_near: Color::BLACK.alpha(0.08),
            knob_drop: Color::BLACK.alpha(0.18),
            knob_ring: Color::BLACK.alpha(0.12),
        }
    }

    pub fn for_appearance(dark: bool) -> Tokens {
        if dark {
            Tokens::dark()
        } else {
            Tokens::light()
        }
    }

    pub fn kit(&self) -> Kit {
        let mut kit = Kit::from_palette_focus(
            PaletteSeed {
                bg: self.canvas,
                fg: self.text,
                accent: self.bright,
            },
            PaletteFocus::Ink,
        );
        kit.c.surface_base = self.skeleton;
        kit.radius = Radius {
            xs: space::CORNER,
            sm: space::CORNER,
            md: space::CORNER,
            lg: space::CORNER_PANEL,
            xl: space::CORNER_PANEL,
        };
        kit
    }
}

pub mod space {
    pub const HAIRLINE: f32 = 1.0;
    pub const TIGHT: f32 = 2.0;
    pub const SNUG: f32 = 6.0;
    pub const COZY: f32 = 10.0;
    pub const KNOB_PX: f32 = 3.0;
    pub const TAB_PX: f32 = 14.0;
    pub const FOOTER_PAD: f32 = 14.0;
    pub const TITLE_ROW: f32 = 36.0;
    pub const SHEET_TITLE_ROW: f32 = 40.0;
    pub const SHEET_RULES: f32 = 372.0;
    pub const SHEET_EMPTY: f32 = 260.0;
    pub const TOAST_ROOM: f32 = 280.0;
    pub const FACT_LABEL: f32 = 104.0;
    pub const SWITCH_ROW: f32 = 28.0;
    pub const PILL_H: f32 = 20.0;
    pub const COUNT_H: f32 = 16.0;
    pub const COUNT_SMALL_H: f32 = 14.0;
    pub const BAR_H: f32 = 6.0;
    pub const PARTS_CELL: (f32, f32) = (250.0, 280.0);
    pub const PARTS_COLUMN: f32 = 500.0;
    pub const SETTINGS_LIST: f32 = 224.0;
    pub const SETTINGS_PANE: f32 = 640.0;
    pub const TIME_FIELD: f32 = 96.0;
    pub const MODEL_FIELD: f32 = 320.0;
    pub const MODEL_FIELD_COMPACT: f32 = 220.0;
    pub const SWITCH_COLUMN: f32 = 152.0;
    pub const SKILL_SWITCH: f32 = 80.0;
    pub const CHEVRON: f32 = 14.0;
    pub const DISCLOSURE: f32 = 10.0;
    pub const ZOOM_GLYPH: f32 = 16.0;
    pub const LIST_ICON: f32 = 16.0;
    pub const MARK: f32 = 14.0;
    pub const MARK_LINE: f32 = 18.0;
    pub const TIP_W: f32 = 280.0;
    pub const KEYCAP: f32 = 16.0;
    pub const SPINNER: f32 = 14.0;
    pub const COPY_BUTTON: f32 = 24.0;
    pub const SPINNER_COMPACT: f32 = 12.0;
    pub const SKELETON_TITLE: f32 = 120.0;
    pub const SKELETON_LABEL: f32 = 180.0;
    pub const SKELETON_VALUE: f32 = 96.0;
    pub const SKELETON_HIT: f32 = 220.0;
    pub const SKELETON_SNIPPET: f32 = 420.0;
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const PAGE: f32 = 20.0;

    pub const ROW_COMPACT: f32 = 32.0;
    pub const ROW_REGULAR: f32 = 44.0;
    pub const ROW_TALL: f32 = 60.0;

    pub const CONTROL: f32 = 32.0;
    pub const CONTROL_PX: f32 = 12.0;
    pub const CONTROL_COMPACT: f32 = 24.0;
    pub const CONTROL_COMPACT_PX: f32 = 8.0;
    pub const ICON_BUTTON: f32 = 32.0;

    pub const CORNER: f32 = 6.0;
    pub const CORNER_PANEL: f32 = 10.0;
    pub const SCROLL_FADE: f32 = 24.0;
    pub const FOCUS_WEIGHT: f32 = 1.5;
    pub const FOCUS_OFFSET: f32 = 2.0;
    pub const RING_ROOM: f32 = FOCUS_WEIGHT + FOCUS_OFFSET;
    pub const WINDOW: (f32, f32) = (1280.0, 760.0);
    pub const WINDOW_MIN: (f32, f32) = (880.0, 600.0);
    pub const WELCOME_COLUMN: f32 = 300.0;
    pub const WELCOME_STEP_H: f32 = 24.0;
    pub const WELCOME_TICK: f32 = 16.0;
    pub const WELCOME_DOT: f32 = 6.0;
    pub const WELCOME_ROW: f32 = 52.0;
    pub const WELCOME_TEXT_W: f32 = 520.0;
}

pub mod motion {
    pub const SHEET_IN: f32 = 0.220;
    pub const SHEET_OUT: f32 = 0.150;
    pub const PRESS: f32 = 0.080;
    pub const SKELETON_AFTER: f32 = 0.200;
    pub const SLIDE: f32 = 0.28;
    pub const SLIDE_QUICK: f32 = 0.12;
    pub const TIP_DELAY: f64 = 0.6;
    pub const TIP_SKIP: f64 = 0.3;
    pub const TIP_IN: f64 = 0.12;
    pub const TIP_OUT: f64 = 0.08;
    pub const TIP_SCALE: f32 = 0.96;

    pub struct Arrive {
        pub gap: f32,
        pub enter: f32,
        pub blur: f32,
    }

    pub struct Step {
        pub shift: f32,
        pub exit: f32,
        pub enter: f32,
    }

    pub struct Appear {
        pub fade: f32,
    }

    pub const ARRIVE: Arrive = Arrive {
        gap: 0.080,
        enter: SHEET_IN,
        blur: 6.0,
    };

    pub const STEP: Step = Step {
        shift: 24.0,
        exit: SLIDE_QUICK,
        enter: SHEET_IN,
    };

    pub const APPEAR: Appear = Appear { fade: SHEET_OUT };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::state::mark_colors;

    fn both() -> [Tokens; 2] {
        [Tokens::dark(), Tokens::light()]
    }

    fn luminance(col: Color) -> f64 {
        let (r, g, b) = channels(col);
        let lin = |v: f64| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    fn channels(col: Color) -> (f64, f64, f64) {
        let h = col.hex();
        let h = h.trim_start_matches('#');
        let v = |i: usize| f64::from(u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0)) / 255.0;
        assert_eq!(&h[6..8], "ff", "a token in a contrast pair is opaque: {h}");
        (v(0), v(2), v(4))
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn surfaces(t: &Tokens) -> [(&'static str, Color); 4] {
        [
            ("canvas", t.canvas),
            ("frame", t.frame),
            ("well", t.well),
            ("raised", t.raised),
        ]
    }

    fn name(t: &Tokens) -> &'static str {
        if t.dark { "dark" } else { "light" }
    }

    #[test]
    fn every_token_parses() {
        for t in both() {
            for (what, col) in [
                ("canvas", t.canvas),
                ("frame", t.frame),
                ("raised", t.raised),
                ("edge", t.edge),
                ("edge strong", t.edge_strong),
                ("muted", t.muted),
                ("faint", t.faint),
                ("meter track", t.meter_track),
                ("skeleton", t.skeleton),
                ("block left", t.block[1]),
                ("block right", t.block[2]),
                mark_colors(&t)[0],
                mark_colors(&t)[1],
                mark_colors(&t)[2],
            ] {
                assert_ne!(col, Color::WHITE, "{what} is white in {}", name(&t));
            }
        }
        assert_eq!(Tokens::light().well, Color::WHITE);
        assert_eq!(Tokens::light().block[0], Color::WHITE);
        assert_ne!(Tokens::dark().block[0], Color::WHITE);
        assert_ne!(Tokens::dark().well, Color::WHITE);
    }

    #[test]
    fn text_levels_meet_their_ratios_on_every_surface() {
        for t in both() {
            for (surface, bg) in surfaces(&t) {
                for (level, fg) in [("text", t.text), ("muted", t.muted), ("faint", t.faint)] {
                    let r = contrast(fg, bg);
                    assert!(
                        r >= 4.5,
                        "{level} on {surface} in {} is {r:.2}:1, under 4.5:1",
                        name(&t)
                    );
                }
            }
        }
        let on_raised = |t: &Tokens, fg: Color| contrast(fg, t.raised);
        let (d, l) = (Tokens::dark(), Tokens::light());
        assert!(on_raised(&d, d.muted) >= 6.65, "{}", on_raised(&d, d.muted));
        assert!(on_raised(&l, l.muted) >= 6.15, "{}", on_raised(&l, l.muted));
        assert!(on_raised(&d, d.faint) >= 4.95, "{}", on_raised(&d, d.faint));
        assert!(on_raised(&l, l.faint) >= 4.75, "{}", on_raised(&l, l.faint));
    }

    #[test]
    fn the_selection_underline_is_at_least_13_to_1() {
        for t in both() {
            for (surface, bg) in surfaces(&t) {
                let r = contrast(t.text, bg);
                assert!(r >= 13.0, "text on {surface} in {} is {r:.2}:1", name(&t));
            }
        }
    }

    #[test]
    fn a_controls_edge_is_at_least_3_to_1_on_every_surface() {
        for t in both() {
            for (surface, bg) in surfaces(&t) {
                let r = contrast(t.edge_strong, bg);
                assert!(
                    r >= 3.2,
                    "edge strong on {surface} in {} is {r:.2}:1, under 3.2:1",
                    name(&t)
                );
            }
        }
    }

    #[test]
    fn a_blocks_outline_reads_on_the_canvas_and_a_miss_ring_on_every_face() {
        for t in both() {
            let r = contrast(t.edge_strong, t.canvas);
            assert!(
                r >= 3.0,
                "the outline on the canvas in {} is {r:.2}:1",
                name(&t)
            );
            for (i, face) in t.block.into_iter().enumerate() {
                let r = contrast(mark_colors(&t)[2].1, face);
                assert!(
                    r >= 3.2,
                    "bad on face {i} in {} is {r:.2}:1, under 3.2:1",
                    name(&t)
                );
                let r = contrast(t.bright, face);
                assert!(r >= 3.0, "bright on face {i} in {} is {r:.2}:1", name(&t));
            }
        }
    }

    #[test]
    fn state_dots_and_rings_are_at_least_3_to_1_on_every_surface() {
        for t in both() {
            for (surface, bg) in surfaces(&t) {
                for (state, fg) in mark_colors(&t) {
                    let r = contrast(fg, bg);
                    assert!(
                        r >= 3.0,
                        "{state} on {surface} in {} is {r:.2}:1, under 3:1",
                        name(&t)
                    );
                }
            }
        }
        let l = Tokens::light();
        assert!(
            contrast(mark_colors(&l)[0].1, l.raised) >= 3.55,
            "{}",
            contrast(mark_colors(&l)[0].1, l.raised)
        );
    }

    #[test]
    fn bright_carries_its_ink_and_the_meter_reads_on_its_panel() {
        for t in both() {
            let r = contrast(t.bright_ink, t.bright);
            assert!(r >= 4.5, "bright ink on bright in {} is {r:.2}:1", name(&t));
            for (surface, bg) in [("frame", t.frame), ("well", t.well)] {
                let r = contrast(t.meter_fill, bg);
                assert!(
                    r >= 3.0,
                    "meter fill on {surface} in {} is {r:.2}:1",
                    name(&t)
                );
            }
        }
    }

    #[test]
    fn a_skeleton_bar_reads_at_1_3_to_1_on_every_panel_it_sits_on() {
        for t in both() {
            for (surface, bg) in [("frame", t.frame), ("well", t.well), ("canvas", t.canvas)] {
                let r = contrast(t.skeleton, bg);
                assert!(
                    r >= 1.3,
                    "skeleton on {surface} in {} is {r:.2}:1, under 1.3:1",
                    name(&t)
                );
            }
        }
    }

    #[test]
    fn the_kit_seeds_its_skeleton_from_the_token() {
        for t in both() {
            assert_eq!(t.kit().c.surface_base, t.skeleton);
        }
    }

    #[test]
    fn bright_is_the_text_colour_so_the_kit_accent_seeds_from_it() {
        for t in both() {
            assert_eq!(t.bright, t.text);
        }
    }

    #[test]
    fn the_light_well_is_lighter_and_the_dark_well_darker_than_the_panel() {
        let (d, l) = (Tokens::dark(), Tokens::light());
        assert!(luminance(d.well) < luminance(d.frame));
        assert!(luminance(l.well) > luminance(l.frame));
    }
}
