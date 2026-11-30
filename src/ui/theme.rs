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
pub fn ref_chip() -> AdaptiveColor {
    token("ref-chip")
}
pub fn ref_chip_ink() -> AdaptiveColor {
    token("ref-chip-ink")
}
/// The repository tabs' strip, a step below the sidebar.
pub fn rail() -> AdaptiveColor {
    token("rail")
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
pub const LANE_W: f32 = 14.0;
/// The repository tabs' width.
pub const RAIL_W: f32 = 184.0;
/// The sidebar's width.
pub const SIDEBAR_W: f32 = 236.0;
/// The changes panel's width.
pub const CHANGES_W: f32 = 360.0;
/// The toolbar's height, which is also the window's title bar.
pub const TOOLBAR_H: f32 = 52.0;

/// Motion tokens, in milliseconds (the design guides' "Define motion
/// tokens once"). Under reduced motion nothing uses them: changes jump.
/// The whole scale is kept, some steps not used yet.
#[allow(dead_code)]
pub mod motion {
    /// A hover wash, a color change.
    pub const INSTANT: f32 = 120.0;
    /// A press, a control's state.
    pub const FAST: f32 = 180.0;
    /// Moving into place: a glyph settling, a selection sliding.
    pub const BASE: f32 = 240.0;
    /// Reveals: a menu or dialog opening.
    pub const SLOW: f32 = 360.0;
    /// A busy glyph's half turn (a full turn in 900 ms): calm, not urgent.
    pub const SPIN_HALF_TURN: f32 = 450.0;
}
