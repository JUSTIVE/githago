//! A custom accent's palette, derived from the one colour the user picked
//! (docs/design/repo-accent-and-sidebar-width.md §4.5): the same seven
//! colours a curated hue has in `theme.json` (`base`, `-foreground`,
//! `-selection`, `-tint`, `-wash`, `-wash-hover`, `-wash-strong`), and the
//! sidebar's selected row (`-wash-selected`, `-ink`; docs/design/
//! sidebar-tree-and-accent-selection.md §4), in light and dark, made to hold the same contrast floors the curated ones are
//! tested for. Plain colour arithmetic in OKLCH; no nsh.
//!
//! The hue of the pick is kept, and its chroma up to a cap. The base's
//! lightness is solved for, starting from the pick's own (held to a band
//! around the curated ones' L ≈ 0.55 in light and ≈ 0.72 in dark), so the
//! text on it reads (≥ 4.5 : 1, white or near-black, whichever reads
//! better) and it reads on the window and on the sidebar (≥ 3 : 1). The
//! quiet colours sit at the curated ones' lightness steps, their chroma a
//! share of the base's, capped as the curated ones are. A grey pick (no
//! chroma) gives a neutral palette.

/// A colour as 8-bit sRGB channels.
pub type Rgb = [u8; 3];

/// The window's ground (`background` in `theme.json`), light and dark: what
/// the base must read on. A unit test of `theme.rs` holds these to the file.
pub const LIGHT_GROUND: Rgb = [0xff, 0xff, 0xff];
pub const DARK_GROUND: Rgb = [0x16, 0x16, 0x18];

/// A margin over each contrast floor, so rounding a channel never drops
/// a colour under one.
const MARGIN: f64 = 0.06;

/// One appearance's palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Palette {
    pub base: Rgb,
    pub foreground: Rgb,
    pub selection: Rgb,
    pub tint: Rgb,
    pub wash: Rgb,
    pub wash_hover: Rgb,
    pub wash_strong: Rgb,
    /// A sidebar row selected: a fill clearly in the hue, a step past
    /// `wash_strong`.
    pub wash_selected: Rgb,
    /// Text and glyphs in the hue: on `wash_selected` (a selected row) and
    /// on `wash` (the current branch's name), at least 4.5 : 1 on both.
    pub ink: Rgb,
}

impl Palette {
    /// The colour of a palette key's suffix (`""` is the base,
    /// `"-foreground"`, …, as `theme.json` names a curated hue's).
    pub fn get(&self, suffix: &str) -> Option<Rgb> {
        Some(match suffix {
            "" => self.base,
            "-foreground" => self.foreground,
            "-selection" => self.selection,
            "-tint" => self.tint,
            "-wash" => self.wash,
            "-wash-hover" => self.wash_hover,
            "-wash-strong" => self.wash_strong,
            "-wash-selected" => self.wash_selected,
            "-ink" => self.ink,
            _ => return None,
        })
    }
}

/// A quiet colour's place: its OKLCH lightness, and its chroma as a share
/// of the base's up to a cap. Measured off the curated ten (their L is
/// within ±0.003 of these; their C/base C runs 0.1–0.2 in light and
/// 0.2–0.35 in dark, the caps their largest).
struct Step {
    l: f64,
    share: f64,
    cap: f64,
}

const LIGHT_STEPS: [Step; 5] = [
    Step { l: 0.952, share: 0.15, cap: 0.024 }, // -selection
    Step { l: 0.962, share: 0.12, cap: 0.019 }, // -tint
    Step { l: 0.978, share: 0.09, cap: 0.014 }, // -wash
    Step { l: 0.960, share: 0.14, cap: 0.022 }, // -wash-hover
    Step { l: 0.943, share: 0.20, cap: 0.032 }, // -wash-strong
];

const DARK_STEPS: [Step; 5] = [
    Step { l: 0.291, share: 0.33, cap: 0.048 },
    Step { l: 0.285, share: 0.30, cap: 0.042 },
    Step { l: 0.220, share: 0.21, cap: 0.030 },
    Step { l: 0.252, share: 0.24, cap: 0.034 },
    Step { l: 0.280, share: 0.30, cap: 0.042 },
];

/// The sidebar's selected row (`-wash-selected`): a step past
/// `-wash-strong`, with more of the hue (measured off the curated ten as
/// the steps above are; `theme.json`'s values are these steps of each
/// curated base).
const LIGHT_SELECTED: Step = Step { l: 0.912, share: 0.34, cap: 0.060 };
const DARK_SELECTED: Step = Step { l: 0.345, share: 0.50, cap: 0.075 };

/// The ink's place to start (`-ink`): its lightness, and its chroma as a
/// share of the base's up to a cap. From there it goes darker (light) or
/// lighter (dark) until it reads on the selected fill and the wash.
const LIGHT_INK: Step = Step { l: 0.455, share: 1.0, cap: 0.170 };
const DARK_INK: Step = Step { l: 0.865, share: 0.60, cap: 0.100 };

/// The base's chroma cap (the curated bases run to 0.214 light, 0.158 dark).
const LIGHT_CHROMA: f64 = 0.21;
const DARK_CHROMA: f64 = 0.16;

/// The band the base's lightness starts in: the pick's own lightness held
/// to it (dark: the pick's lightness raised by `DARK_LIFT` first, so a
/// darker pick stays darker there too).
const LIGHT_BAND: (f64, f64) = (0.55, 0.60);
const DARK_BAND: (f64, f64) = (0.70, 0.75);
const DARK_LIFT: f64 = 0.16;

/// The palette of `pick` in light (`dark` false) or dark, with no floors
/// but its own (the app uses [`derive_with`]).
#[cfg(test)]
pub fn derive(pick: Rgb, dark: bool) -> Palette {
    derive_with(pick, dark, &|_| true)
}

/// [`derive`] whose base must also pass `also` (the theme's rail floors,
/// which mix the base into roles of their own).
pub fn derive_with(pick: Rgb, dark: bool, also: &dyn Fn(Rgb) -> bool) -> Palette {
    let [l0, c0, h] = oklch(pick);
    let steps = if dark { &DARK_STEPS } else { &LIGHT_STEPS };
    let c = c0.min(if dark { DARK_CHROMA } else { LIGHT_CHROMA });
    let quiet = |s: &Step| from_oklch(s.l, (c * s.share).min(s.cap), h);
    let [selection, tint, wash, wash_hover, wash_strong] = [0, 1, 2, 3, 4].map(|i| quiet(&steps[i]));
    let ground = if dark { DARK_GROUND } else { LIGHT_GROUND };
    let (lo, hi) = if dark { DARK_BAND } else { LIGHT_BAND };
    let start = if dark { (l0 + DARK_LIFT).clamp(lo, hi) } else { l0.clamp(lo, hi) };
    // The text on the base: white, or near-black in the hue (as the
    // curated dark foregrounds are), whichever reads better.
    let reads = |base: Rgb, c: f64| -> Option<Rgb> {
        let ink = from_oklch(0.18, (c * 0.25).min(0.04), h);
        let on = if contrast([0xff; 3], base) >= contrast(ink, base) { [0xff; 3] } else { ink };
        (contrast(on, base) >= 4.5 + MARGIN && contrast(base, ground) >= 3.0 + MARGIN && contrast(base, wash) >= 3.0 + MARGIN && also(base))
            .then_some(on)
    };
    // Out from the start, a step at a time each way: the nearest lightness
    // that reads; failing every lightness, the same with less chroma (a
    // grey's lightness always reads somewhere). The neutral is a guard.
    let found = [1.0, 0.8, 0.6, 0.4, 0.2, 0.0].into_iter().find_map(|k| {
        let c = c * k;
        (0..240).flat_map(|i| [1.0, -1.0].map(|sign| start + sign * f64::from(i) * 0.0025)).find_map(|l| {
            if !(0.05..=0.95).contains(&l) {
                return None;
            }
            let base = from_oklch(l, c, h);
            reads(base, c).map(|on| (base, on))
        })
    });
    let (base, foreground) = found.unwrap_or(if dark { ([0xb4, 0xb4, 0xbd], [0x16, 0x16, 0x18]) } else { ([0x55, 0x55, 0x5e], [0xff; 3]) });
    let (wash_selected, ink) = selected_steps_of(c, h, dark, wash);
    Palette { base, foreground, selection, tint, wash, wash_hover, wash_strong, wash_selected, ink }
}

/// A hue's selected-row steps (`-wash-selected`, `-ink`) from its base and
/// its wash: the curated ten's in `theme.json` are these of their bases
/// (a unit test of `theme.rs` holds the file to it).
#[cfg(test)]
pub fn selected_steps(base: Rgb, wash: Rgb, dark: bool) -> (Rgb, Rgb) {
    let [_, c, h] = oklch(base);
    selected_steps_of(c.min(if dark { DARK_CHROMA } else { LIGHT_CHROMA }), h, dark, wash)
}

fn selected_steps_of(c: f64, h: f64, dark: bool, wash: Rgb) -> (Rgb, Rgb) {
    let s = if dark { &DARK_SELECTED } else { &LIGHT_SELECTED };
    let fill = from_oklch(s.l, (c * s.share).min(s.cap), h);
    (fill, ink_of(c, h, dark, [fill, wash]))
}

/// The ink of a hue (`c`, `h`: the base's capped chroma and its hue): from
/// its starting place, darker (light) or lighter (dark) a step at a time
/// until it reads at 4.5 : 1 (and the margin) on every one of `on`.
fn ink_of(c: f64, h: f64, dark: bool, on: [Rgb; 2]) -> Rgb {
    let s = if dark { &DARK_INK } else { &LIGHT_INK };
    let chroma = (c * s.share).min(s.cap);
    let step = if dark { 0.0025 } else { -0.0025 };
    (0..240)
        .map(|i| from_oklch((s.l + step * f64::from(i)).clamp(0.0, 1.0), chroma, h))
        .find(|ink| on.iter().all(|&o| contrast(*ink, o) >= 4.5 + MARGIN))
        .unwrap_or(if dark { [0xff; 3] } else { [0; 3] })
}

fn linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn gamma(c: f64) -> f64 {
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// WCAG 2's relative luminance.
fn luminance(c: Rgb) -> f64 {
    let [r, g, b] = c.map(|v| linear(f64::from(v) / 255.0));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG 2's contrast of two colours.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `OKLab` of an sRGB colour.
#[allow(clippy::many_single_char_names)] // the colour science's own names
fn oklab(c: Rgb) -> [f64; 3] {
    let [r, g, b] = c.map(|v| linear(f64::from(v) / 255.0));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

/// OKLCH of an sRGB colour: lightness 0–1, chroma, hue in radians.
pub fn oklch(c: Rgb) -> [f64; 3] {
    let [l, a, b] = oklab(c);
    [l, a.hypot(b), b.atan2(a)]
}

/// Linear sRGB of `OKLab`, unclipped.
#[allow(clippy::many_single_char_names)]
fn linear_of(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m_ = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s_ = (l - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_,
        -1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701 * s_,
    ]
}

/// The sRGB colour of OKLCH `l`, `c`, `h`, its chroma lowered (lightness
/// and hue kept) until it is inside sRGB.
pub fn from_oklch(l: f64, c: f64, h: f64) -> Rgb {
    let at = |c: f64| linear_of(l, c * h.cos(), c * h.sin());
    let inside = |v: [f64; 3]| v.iter().all(|x| (-1e-4..=1.0 + 1e-4).contains(x));
    let mut rgb = at(c);
    if !inside(rgb) {
        let (mut lo, mut hi) = (0.0, c);
        for _ in 0..24 {
            let mid = f64::midpoint(lo, hi);
            if inside(at(mid)) { lo = mid } else { hi = mid }
        }
        rgb = at(lo);
    }
    rgb.map(|x| (gamma(x.clamp(0.0, 1.0)) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints the curated hues' selected-row steps, for `theme.json`:
    /// `cargo test print_selected_steps -- --ignored --nocapture`.
    #[test]
    #[ignore = "a generator, not a check"]
    fn print_selected_steps() {
        let theme: serde_json::Value = serde_json::from_str(include_str!("../../theme.json")).unwrap();
        let rgb = |h: &str| {
            let n = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap();
            [(n >> 16) as u8, (n >> 8) as u8, n as u8]
        };
        let hex = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        for appearance in ["light", "dark"] {
            for k in ["blue", "sky", "teal", "moss", "sand", "pink", "plum", "violet", "slate", "graphite"] {
                let at = |s: &str| rgb(theme["cssVars"][appearance][&format!("accent-{k}{s}")].as_str().unwrap());
                let (fill, ink) = selected_steps(at(""), at("-wash"), appearance == "dark");
                println!("{appearance} \"accent-{k}-wash-selected\": \"{}\", \"accent-{k}-ink\": \"{}\"", hex(fill), hex(ink));
            }
        }
    }

    #[test]
    fn oklch_round_trips_in_gamut() {
        for c in [[0x3b, 0x6c, 0xf6], [0x0b, 0x7f, 0x76], [0x80, 0x80, 0x80], [0xff, 0xff, 0x00], [0x10, 0x10, 0x10]] {
            let [l, ch, h] = oklch(c);
            let back = from_oklch(l, ch, h);
            for i in 0..3 {
                assert!((i32::from(back[i]) - i32::from(c[i])).abs() <= 1, "{c:?} → {back:?}");
            }
        }
    }

    #[test]
    fn a_pick_keeps_its_hue_and_a_grey_stays_grey() {
        let p = derive([0xe0, 0x59, 0x2a], false);
        let (h0, h1) = (oklch([0xe0, 0x59, 0x2a])[2], oklch(p.base)[2]);
        assert!((h0 - h1).abs() < 0.05, "hue {h0} → {h1}");
        for dark in [false, true] {
            let p = derive([0x80, 0x80, 0x80], dark);
            for c in [p.base, p.wash, p.wash_strong, p.selection, p.wash_selected, p.ink] {
                assert!(oklch(c)[1] < 0.01, "{c:?} is grey");
            }
        }
    }
}
