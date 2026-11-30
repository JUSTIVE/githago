//! The app's tokens: the theme file, its own color roles, and sizes.

use nsh_base::theme;
use nsh_core::prelude::*;

/// The theme file, installed by [`install`].
const THEME: &str = include_str!("../../theme.json");

/// Draws the app with its theme file. Call once, in the root, before
/// building anything.
pub fn install() {
    match nsh_base::tokens_of(Some(THEME)) {
        Ok(tokens) => set_tokens(tokens),
        Err(error) => log::error!("theme.json: {error}"),
    }
}

/// A custom token, or `fallback` (which should look wrong) when missing.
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
pub fn success() -> AdaptiveColor {
    token("success")
}
pub fn success_soft() -> AdaptiveColor {
    token("success-soft")
}
pub fn ref_chip() -> AdaptiveColor {
    token("ref-chip")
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
pub const ROW_H: f32 = 28.0;
/// The width of one graph lane.
pub const LANE_W: f32 = 16.0;
/// The sidebar's width.
pub const SIDEBAR_W: f32 = 260.0;
/// The changes panel's width.
pub const CHANGES_W: f32 = 380.0;
/// The toolbar's height.
pub const TOOLBAR_H: f32 = 52.0;
/// The tab strip's height (the window's title bar).
pub const TABS_H: f32 = 38.0;
