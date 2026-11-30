//! The app's tokens, in Metro: nsh-metro's palette (black or white ground,
//! one flat accent) is written into the design tokens every control reads,
//! and written again whenever the mode or accent changes, so
//! `Theme::set_mode` and `Theme::set_accent` re-skin the whole window.

use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_metro::{Accent, Palette, palette};

/// Draws the app with Metro's palette from now on. Call once, in the root,
/// before building anything.
pub fn install() {
    effect(move || {
        let json = theme_json(&palette());
        match nsh_base::tokens_of(Some(&json)) {
            Ok(tokens) => set_tokens(tokens),
            Err(error) => log::error!("metro theme: {error}"),
        }
    });
}

/// `#rrggbb` or `#rrggbbaa` of a color.
pub fn hex(color: Hsla) -> String {
    let (h, s, l) = (color.h, color.s, color.l);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h * 6.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h * 6.0).floor() as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let byte = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    let alpha = (color.a.clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha == 255 {
        format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
    } else {
        format!("#{:02x}{:02x}{:02x}{alpha:02x}", byte(r), byte(g), byte(b))
    }
}

/// The lanes of the graph, in Metro accents, the theme's own first.
const LANES: [Accent; 8] =
    [Accent::Cyan, Accent::Magenta, Accent::Orange, Accent::Lime, Accent::Violet, Accent::Red, Accent::Teal, Accent::Yellow];

/// A theme file of `p`'s colors, the same for light and dark: Metro's mode
/// is the app's, not the system's.
fn theme_json(p: &Palette) -> String {
    let dark = p.background.l < 0.5;
    let (fg, bg) = (hex(p.foreground), hex(p.background));
    let accent = hex(p.accent);
    let subtle = hex(p.subtle);
    let hairline = hex(p.foreground.opacity(if dark { 0.18 } else { 0.14 }));
    let raised = hex(if dark { rgb(0x141414).into() } else { rgb(0xF2F2F2).into() });
    let pairs = [
        ("background", bg.clone()),
        ("foreground", fg.clone()),
        ("card", raised.clone()),
        ("card-foreground", fg.clone()),
        ("popover", hex(p.chrome)),
        ("popover-foreground", fg.clone()),
        ("primary", accent.clone()),
        ("primary-foreground", hex(p.accent_ink)),
        ("secondary", hex(p.foreground.opacity(0.1))),
        ("secondary-foreground", fg.clone()),
        ("muted", hex(p.foreground.opacity(0.06))),
        ("muted-foreground", subtle.clone()),
        ("accent", hex(p.accent.opacity(0.25))),
        ("accent-foreground", fg.clone()),
        ("destructive", hex(Accent::Red.color())),
        ("border", hairline.clone()),
        ("input", hex(p.border)),
        ("ring", accent.clone()),
        ("sidebar", raised),
        ("sidebar-foreground", fg.clone()),
        ("sidebar-accent", hex(p.accent.opacity(0.3))),
        ("sidebar-accent-foreground", fg.clone()),
        ("sidebar-border", hairline),
        ("selection", hex(p.accent.opacity(0.35))),
        ("added", hex(Accent::Lime.color())),
        ("modified", hex(Accent::Amber.color())),
        ("deleted", hex(Accent::Red.color())),
        ("success", accent.clone()),
        ("success-soft", accent.clone()),
        ("ref-chip", accent),
        ("field", hex(p.input)),
        ("field-focused", hex(p.input_focused)),
        ("field-ink", hex(p.input_ink)),
        ("scrim", hex(p.scrim)),
        ("subtle", subtle),
    ];
    let lanes = LANES.iter().enumerate().map(|(i, a)| (format!("lane-{i}"), hex(a.color())));
    let vars: Vec<String> = pairs
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .chain(lanes)
        .map(|(k, v)| format!("\"{k}\": \"{v}\""))
        .collect();
    let vars = vars.join(", ");
    format!(
        r#"{{"name": "githago metro", "cssVars": {{"theme": {{"radius": "0px", "font-sans": "{font}"}}, "light": {{{vars}}}, "dark": {{{vars}}}}}}}"#,
        font = nsh_metro::theme::FONT_FAMILY()
    )
}

/// A custom token, or the destructive color (which should look wrong) when missing.
fn token(name: &str) -> AdaptiveColor {
    theme().color(name).unwrap_or(theme().destructive)
}

pub fn added() -> AdaptiveColor {
    token("added")
}
pub fn modified() -> AdaptiveColor {
    token("modified")
}
pub fn deleted() -> AdaptiveColor {
    token("deleted")
}
pub fn ref_chip() -> AdaptiveColor {
    token("ref-chip")
}
pub fn field() -> AdaptiveColor {
    token("field")
}
pub fn field_focused() -> AdaptiveColor {
    token("field-focused")
}
pub fn field_ink() -> AdaptiveColor {
    token("field-ink")
}
pub fn selection() -> AdaptiveColor {
    theme().selection()
}

/// The color of graph lane `i`.
pub fn lane(i: usize) -> AdaptiveColor {
    const NAMES: [&str; 8] = ["lane-0", "lane-1", "lane-2", "lane-3", "lane-4", "lane-5", "lane-6", "lane-7"];
    token(NAMES[i % NAMES.len()])
}

/// The height of a history row.
pub const ROW_H: f32 = 30.0;
/// The width of one graph lane.
pub const LANE_W: f32 = 16.0;
/// The sidebar's width.
pub const SIDEBAR_W: f32 = 260.0;
/// The changes panel's width.
pub const CHANGES_W: f32 = 400.0;
/// The toolbar's height.
pub const TOOLBAR_H: f32 = 76.0;
/// The tab strip's height (the window's title bar).
pub const TABS_H: f32 = 34.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_of_colors() {
        assert_eq!(hex(rgb(0x000000).into()), "#000000");
        assert_eq!(hex(rgb(0xffffff).into()), "#ffffff");
        assert_eq!(hex(rgb(0x0050ef).into()), "#0050ef");
        assert_eq!(hex(Hsla::from(rgb(0xffffff)).opacity(0.6)), "#ffffff99");
    }

    #[test]
    fn the_theme_parses() {
        for mode in [nsh_metro::Mode::Dark, nsh_metro::Mode::Light] {
            let json = theme_json(&Palette::resolve(mode, Accent::Cobalt));
            let (tokens, ignored) = (nsh_base::tokens_of(Some(&json)), ());
            let _ = ignored;
            let tokens = tokens.unwrap();
            assert!(tokens.color("lane-7").is_some(), "{json}");
            assert!(tokens.color("field-ink").is_some());
        }
    }
}
