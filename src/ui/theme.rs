//! The app's tokens: the theme file, its own color roles, and sizes.

use nsh_base::theme;
use nsh_core::prelude::*;

use super::custom_accent;

/// The theme file, installed by [`install`].
const THEME: &str = include_str!("../../theme.json");

/// Draws the app with its theme file, its accent roles and the sidebar's
/// taken from `accent`'s palette: the shown repository's
/// (docs/design/repo-accent-and-sidebar-width.md). Call once in the root,
/// before building anything (Blue is the theme as written); calling it
/// again while the app runs recolours it in place.
pub fn install_repo_accent(accent: Accent) {
    match themed(accent).and_then(|json| nsh_base::tokens_of(Some(&json))) {
        Ok(tokens) => set_tokens(tokens),
        Err(error) => log::error!("theme.json: {error}"),
    }
}

/// The accents a repository can take (docs/design/repo-accent-and-sidebar-width.md):
/// ten hues curated in OKLCH so each holds the same contrast in light and
/// dark and none reads as a status colour (`added`, `modified`,
/// `deleted`). Each is a palette in `theme.json`, in light and dark:
/// `accent-<key>` (the base: `primary`, `ring`, a monogram), `-foreground`
/// (on the base), `-selection`, `-tint`, and the sidebar's ramp `-wash`,
/// `-wash-hover`, `-wash-strong` (lightest to strongest in light, darkest
/// to strongest in dark). Blue is the theme's own `primary`.
///
/// Or a colour of the user's own, [`Accent::Custom`]: its palette is
/// derived from it in both appearances (`ui::custom_accent`, §4.5), not
/// read from `theme.json`. Saved as the hue's key (`"teal"`) or as the
/// pick, `"#rrggbb"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Accent {
    #[default]
    Blue,
    Sky,
    Teal,
    Moss,
    Sand,
    Pink,
    Plum,
    Violet,
    Slate,
    Graphite,
    /// The user's own colour, as picked (sRGB). What shows is its derived
    /// palette, which keeps its hue but may differ in lightness and chroma.
    Custom([u8; 3]),
}

impl serde::Serialize for Accent {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.saved())
    }
}

impl<'de> serde::Deserialize<'de> for Accent {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(d)?;
        Accent::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("no accent {text:?}")))
    }
}

impl Accent {
    /// In the order the swatches show them, round the wheel from blue,
    /// the two quiet ones last. [`Accent::auto`] indexes it, so the order
    /// is fixed: changing it recolours every repository left on Auto.
    pub const ALL: [Accent; 10] = [
        Accent::Blue,
        Accent::Sky,
        Accent::Teal,
        Accent::Moss,
        Accent::Sand,
        Accent::Pink,
        Accent::Plum,
        Accent::Violet,
        Accent::Slate,
        Accent::Graphite,
    ];

    /// What it is called: the swatch's accessible name.
    pub fn name(self) -> &'static str {
        match self {
            Accent::Blue => "Blue",
            Accent::Sky => "Sky",
            Accent::Teal => "Teal",
            Accent::Moss => "Moss",
            Accent::Sand => "Sand",
            Accent::Pink => "Pink",
            Accent::Plum => "Plum",
            Accent::Violet => "Violet",
            Accent::Slate => "Slate",
            Accent::Graphite => "Graphite",
            Accent::Custom(_) => "Custom",
        }
    }

    /// Its palette's key in `theme.json` (`accent-<key>…`), as it is saved.
    pub fn key(self) -> &'static str {
        match self {
            Accent::Blue => "blue",
            Accent::Sky => "sky",
            Accent::Teal => "teal",
            Accent::Moss => "moss",
            Accent::Sand => "sand",
            Accent::Pink => "pink",
            Accent::Plum => "plum",
            Accent::Violet => "violet",
            Accent::Slate => "slate",
            Accent::Graphite => "graphite",
            Accent::Custom(_) => "custom",
        }
    }

    /// How it is saved: a hue's [`Accent::key`], or a custom colour as
    /// `#rrggbb` (lower case).
    pub fn saved(self) -> String {
        match self {
            Accent::Custom(c) => hex(c),
            a => a.key().to_owned(),
        }
    }

    /// What [`Accent::saved`] wrote: a hue's key, or `#rrggbb` (either
    /// case). Anything else is `None`.
    pub fn parse(text: &str) -> Option<Accent> {
        if text.starts_with('#') {
            let lower = text.to_ascii_lowercase();
            return rgb(&lower).map(Accent::Custom);
        }
        Accent::ALL.into_iter().find(|a| a.key() == text)
    }

    /// A custom colour's derived palette in light (`dark` false) or dark;
    /// `None` for a curated hue, whose palette is `theme.json`'s.
    pub fn palette(self, dark: bool) -> Option<custom_accent::Palette> {
        match self {
            Accent::Custom(c) => Some(custom_palette(c, dark)),
            _ => None,
        }
    }

    /// A repository's accent on Auto: its name (as its tab shows it)
    /// hashed with 32-bit FNV-1a, onto [`Accent::ALL`]. The same name is
    /// the same colour on every launch and every machine.
    pub fn auto(name: &str) -> Accent {
        Accent::ALL[Self::hashed(name, 0) as usize % Accent::ALL.len()]
    }

    /// How many hues a repository is offered besides Auto.
    pub const OFFERED: usize = 4;

    /// The hues Settings offers a repository (docs/design/repo-accent-and-sidebar-width.md §3b):
    /// its name hashed again with seeds 1, 2, … until [`Accent::OFFERED`]
    /// hues turn up that differ from Auto's and from each other. Fixed per
    /// name, like Auto, and different names get different sets.
    pub fn offered(name: &str) -> Vec<Accent> {
        let auto = Self::auto(name);
        let mut out = Vec::with_capacity(Self::OFFERED);
        let mut seed = 1_u32;
        while out.len() < Self::OFFERED {
            let a = Accent::ALL[Self::hashed(name, seed) as usize % Accent::ALL.len()];
            if a != auto && !out.contains(&a) {
                out.push(a);
            }
            seed += 1;
            // Ten hues, so this ends; the cap only guards a mistake.
            if seed > 512 {
                break;
            }
        }
        out
    }

    /// 32-bit FNV-1a of `name`; a non-zero `seed` mixes into the offset
    /// basis and a final avalanche, so nearby seeds part ways. Seed 0 is
    /// plain FNV-1a, Auto's, which must never change.
    fn hashed(name: &str, seed: u32) -> u32 {
        let basis = 0x811c_9dc5_u32 ^ seed.wrapping_mul(0x9e37_79b9);
        let h = name.bytes().fold(basis, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
        if seed == 0 {
            return h;
        }
        let h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
        h ^ (h >> 13)
    }

    /// Its colour, whatever accent is installed: a swatch's fill, a
    /// repository's monogram.
    pub fn swatch(self) -> AdaptiveColor {
        self.colour("")
    }

    /// The colour of a check (or a monogram's letter) on its swatch.
    pub fn swatch_foreground(self) -> AdaptiveColor {
        self.colour("-foreground")
    }

    /// Its palette's colour of `suffix`: a curated hue's token, or a custom
    /// colour's derived one (no token: computed, and cached).
    fn colour(self, suffix: &str) -> AdaptiveColor {
        match (self.palette(false), self.palette(true)) {
            (Some(light), Some(dark)) => {
                let of = |p: custom_accent::Palette| hsla(p.get(suffix).unwrap_or(p.base));
                AdaptiveColor { light: of(light), dark: of(dark) }
            }
            _ => token(&format!("accent-{}{suffix}", self.key())),
        }
    }
}

/// An sRGB colour as nsh's.
fn hsla(c: [u8; 3]) -> Hsla {
    Hsla::from(nsh_core::prelude::rgb((u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2])))
}

/// [`custom_accent::derive`], cached: a monogram's fill reads it on every
/// restyle. The few custom colours in use (one per repository, and the
/// popover's while dragging) fit.
fn custom_palette(c: [u8; 3], dark: bool) -> custom_accent::Palette {
    use std::cell::RefCell;
    /// A pick and its appearance, and its palette.
    type Cached = (([u8; 3], bool), custom_accent::Palette);
    thread_local! {
        static CACHE: RefCell<Vec<Cached>> = const { RefCell::new(Vec::new()) };
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, p)) = cache.iter().find(|(k, _)| *k == (c, dark)) {
            return *p;
        }
        let p = custom_accent::derive_with(c, dark, &|base| rail_reads(base, dark));
        if cache.len() >= 64 {
            cache.remove(0);
        }
        cache.push(((c, dark), p));
        p
    })
}

/// The roles an accent drives, and the suffix of the palette key each
/// takes: the principal action and the current-branch dot (`primary`),
/// text on it, focus rings, the selection's fill, and the quiet tint.
pub const ACCENT_ROLES: [(&str, &str); 5] =
    [("primary", ""), ("primary-foreground", "-foreground"), ("ring", ""), ("selection", "-selection"), ("accent", "-tint")];

/// The sidebar's roles the shown repository's accent drives as well
/// (docs/design/repo-accent-and-sidebar-width.md §4): its fill (`-wash`),
/// a row's hover and the Filter field's fill (`-wash-hover`), a row
/// pressed and the chosen tab (`-wash-strong`), and a row selected, its
/// fill and its ink (`-wash-selected`, `-ink`; docs/design/
/// sidebar-tree-and-accent-selection.md §4). Graphite's ramp is today's
/// neutral sidebar.
pub const SIDEBAR_ROLES: [(&str, &str); 5] = [
    ("sidebar", "-wash"),
    ("sidebar-hover", "-wash-hover"),
    ("sidebar-accent", "-wash-strong"),
    ("sidebar-selected", "-wash-selected"),
    ("sidebar-selected-foreground", "-ink"),
];

/// The theme file with `accent`'s palette in its accent and sidebar roles,
/// in light and dark.
fn themed(accent: Accent) -> Result<String, String> {
    let mut theme: serde_json::Value = serde_json::from_str(THEME).map_err(|e| e.to_string())?;
    for appearance in ["light", "dark"] {
        let Some(vars) = theme.pointer_mut(&format!("/cssVars/{appearance}")).and_then(serde_json::Value::as_object_mut) else {
            return Err(format!("no cssVars.{appearance}"));
        };
        let custom = accent.palette(appearance == "dark");
        for (role, suffix) in ACCENT_ROLES.into_iter().chain(SIDEBAR_ROLES) {
            let key = format!("accent-{}{suffix}", accent.key());
            let value = match custom {
                Some(p) => p.get(suffix).map(|c| serde_json::Value::String(hex(c))),
                None => vars.get(&key).cloned(),
            };
            vars.insert(role.to_owned(), value.ok_or_else(|| format!("no {key} in {appearance}"))?);
        }
        rail_roles(vars, appearance == "dark")?;
    }
    serde_json::to_string(&theme).map_err(|e| e.to_string())
}

/// How much of the accent's base each rail role mixes into the
/// appearance's ground (docs/design/rail.md §3):
/// the strip well deeper than the sidebar's wash, a tab's hover a step
/// deeper still. In light the shown tab's fill stays white; in dark it
/// takes more of the hue, so it still stands clear of the tinted strip.
pub const RAIL_MIX: [(&str, f32, f32); 3] = [("rail", 0.22, 0.26), ("rail-hover", 0.29, 0.33), ("rail-selection", 0.0, 0.36)];

/// How much of `foreground` the rail's quiet text (`rail-muted`) mixes
/// into the strip: `muted-foreground` is too faint on a strip this deep.
pub const RAIL_MUTED: f32 = 0.62;

/// The rail's roles in the accent's hue: each a share of its base (the
/// `primary` just installed) over the ground (`#ffffff` light, `#121214`
/// dark); a share of 0 keeps the theme's own value.
fn rail_roles(vars: &mut serde_json::Map<String, serde_json::Value>, dark: bool) -> Result<(), String> {
    let base = vars.get("primary").and_then(serde_json::Value::as_str).and_then(rgb).ok_or_else(|| "no primary".to_owned())?;
    let ground = if dark { [0x12, 0x12, 0x14] } else { [0xff, 0xff, 0xff] };
    for (role, light_share, dark_share) in RAIL_MIX {
        let share = if dark { dark_share } else { light_share };
        if share > 0.0 {
            vars.insert(role.to_owned(), serde_json::Value::String(hex(mix(base, ground, share))));
        }
    }
    let colour = |k: &str| vars.get(k).and_then(serde_json::Value::as_str).and_then(rgb).ok_or_else(|| format!("no {k}"));
    let quiet = mix(colour("foreground")?, colour("rail")?, RAIL_MUTED);
    vars.insert("rail-muted".to_owned(), serde_json::Value::String(hex(quiet)));
    Ok(())
}

/// The rail's roles of a base `base`, in light or dark: `(rail,
/// rail-hover, rail-selection, rail-muted)` as [`rail_roles`] mixes them,
/// `rail-selection` `None` where the theme keeps its own.
fn rail_of(base: [u8; 3], foreground: [u8; 3], dark: bool) -> ([u8; 3], [u8; 3], Option<[u8; 3]>, [u8; 3]) {
    let ground = if dark { [0x12, 0x12, 0x14] } else { [0xff, 0xff, 0xff] };
    let share = |i: usize| if dark { RAIL_MIX[i].2 } else { RAIL_MIX[i].1 };
    let at = |i: usize| (share(i) > 0.0).then(|| mix(base, ground, share(i)));
    let rail = at(0).unwrap_or(ground);
    (rail, at(1).unwrap_or(rail), at(2), mix(foreground, rail, RAIL_MUTED))
}

/// One appearance's `(foreground, rail-selection)`.
type Givens = ([u8; 3], [u8; 3]);

/// `theme.json`'s `foreground` and `rail-selection`, `(light, dark)`, which
/// [`rail_reads`] checks a custom base against (a unit test holds them to
/// the file).
const RAIL_GIVENS: (Givens, Givens) = (([0x1d, 0x1d, 0x20], [0xff; 3]), ([0xec, 0xec, 0xef], [0x2c, 0x2c, 0x31]));

/// Whether a custom base keeps the rail's floors (the ones the curated
/// hues are tested for: the rail's quiet text, the foreground on a shown
/// or hovered tab, and the shown tab apart from the strip), so the
/// derivation (`custom_accent::derive_with`) only picks one that does.
fn rail_reads(base: [u8; 3], dark: bool) -> bool {
    use custom_accent::contrast;
    let (foreground, own) = if dark { RAIL_GIVENS.1 } else { RAIL_GIVENS.0 };
    let (rail, hover, chosen, quiet) = rail_of(base, foreground, dark);
    let chosen = chosen.unwrap_or(own);
    let margin = 0.05;
    contrast(quiet, rail) >= 4.1 + margin
        && contrast(quiet, chosen) >= 3.6 + margin
        && contrast(foreground, chosen) >= 7.0 + margin
        && contrast(foreground, hover) >= 7.0 + margin
        && contrast(chosen, rail) >= 1.2 + margin / 4.0
}

/// `#rrggbb` as its channels.
fn rgb(s: &str) -> Option<[u8; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([c(0)?, c(2)?, c(4)?])
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// `share` of `a` over `b`, per channel.
fn mix(a: [u8; 3], b: [u8; 3], share: f32) -> [u8; 3] {
    let m = |x: u8, y: u8| (f32::from(x) * share + f32::from(y) * (1.0 - share)).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// A custom token, or the neutral `muted_foreground` when the theme has
/// none by that name. `set_tokens` takes effect after the pass that calls
/// it, so a token read once while the first view is built (not inside a
/// closure) is nsh's default theme's, which has none of these: read them
/// inside the closure that styles (`.bg(move || t::rail())`). The
/// fallback is never red, so such a slip reads as grey, not as an error.
fn token(name: &str) -> AdaptiveColor {
    theme().color(name).unwrap_or_else(|| theme().muted_foreground)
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
/// A check's tone (docs/quality.md, B3): passed is the added green,
/// failed the deleted red, running the modified amber.
pub fn check_passed() -> AdaptiveColor {
    added()
}
pub fn check_failed() -> AdaptiveColor {
    deleted()
}
pub fn check_running() -> AdaptiveColor {
    modified()
}
/// A merged pull request's glyph (GitHub's purple), apart from the
/// status colours and readable on the sidebar's fills.
pub fn merged() -> AdaptiveColor {
    token("merged")
}
/// The repository tabs' strip, a step below the sidebar.
pub fn rail() -> AdaptiveColor {
    token("rail")
}
/// The shown tab's fill on the rail: clear of the rail and of a tab's
/// hover (`secondary`) in both appearances.
pub fn rail_selection() -> AdaptiveColor {
    token("rail-selection")
}
/// Quiet text on the rail (a tab's branch, its rows, the eyebrow).
pub fn rail_muted() -> AdaptiveColor {
    token("rail-muted")
}
/// A rail tab's hover: a step deeper than the strip, in its hue.
pub fn rail_hover() -> AdaptiveColor {
    token("rail-hover")
}
/// The hairline where two fills meet edge to edge (a seam): the content
/// panel's edge on the frame, the sidebar's, the right pane's, a banner's
/// (docs/design/rail.md §4, "Seams"). `foreground` at a few percent, so it
/// sits a quiet step from whichever fill it is drawn on, in that fill's
/// hue: drawn on the deeper side it reads as that side's rim, never as a
/// grid. [`SEAM_W`] wide.
pub fn seam() -> AdaptiveColor {
    token("seam")
}
/// A seam's width at 100 %: one point, on the half point at the zoom.
pub const SEAM_W: f32 = 1.0;
/// [`SEAM_W`] at the window's zoom, never under half a point (tracked).
pub fn seam_w() -> Points {
    px(zf(SEAM_W).max(0.5))
}
pub fn selection() -> AdaptiveColor {
    theme().selection()
}
/// A history row the search matches, while the band is open
/// (docs/design/search-highlight.md §4): a pale amber, apart from every
/// accent's `selection`, under which muted ink keeps at least 3.6:1.
pub fn find_match() -> AdaptiveColor {
    token("find-match")
}
/// The match the search points at (the selected row, when it matches):
/// a step deeper than [`find_match`] in the same hue, like a browser's
/// current find.
pub fn find_current() -> AdaptiveColor {
    token("find-current")
}
/// A sidebar row's hover, and the sidebar's Filter field's fill: a step
/// above the sidebar's fill (`sidebar`) and below a selected row's
/// (`sidebar_accent`), in the shown repository's hue once its accent
/// drives [`SIDEBAR_ROLES`]; today's `secondary` grey until then.
pub fn sidebar_hover() -> AdaptiveColor {
    token("sidebar-hover")
}
/// A sidebar row selected (docs/design/sidebar-tree-and-accent-selection.md
/// §4): a fill clearly in the shown repository's hue, a step past
/// `sidebar_accent` (a row pressed).
pub fn sidebar_selected() -> AdaptiveColor {
    token("sidebar-selected")
}
/// The hue's ink: a selected row's name, glyph, lane and dot (on
/// [`sidebar_selected`]), and the current branch's name (on `sidebar`),
/// at least 4.5 : 1 on both.
pub fn sidebar_selected_foreground() -> AdaptiveColor {
    token("sidebar-selected-foreground")
}
/// Inverted floating dock surface: dark charcoal in light mode, crisp white in dark mode.
pub fn dock_bg() -> AdaptiveColor {
    token("dock-bg")
}
pub fn dock_border() -> AdaptiveColor {
    token("dock-border")
}
pub fn dock_fg() -> AdaptiveColor {
    token("dock-fg")
}
pub fn dock_muted() -> AdaptiveColor {
    token("dock-muted")
}
pub fn dock_hover() -> AdaptiveColor {
    token("dock-hover")
}
/// A chart's datum tip (docs/design/insights-2.md): the dock's inverted
/// surface, so a floating readout over content reads as the dock does,
/// flat, without a border or shadow. Its value in `tip-foreground`, its
/// date and notes in `tip-muted`.
pub fn tip() -> AdaptiveColor {
    token("tip")
}
pub fn tip_foreground() -> AdaptiveColor {
    token("tip-foreground")
}
pub fn tip_muted() -> AdaptiveColor {
    token("tip-muted")
}
/// A dock action's fill while it runs: primary accent tint over the inverted dock surface.
pub fn dock_running() -> AdaptiveColor {
    theme().primary.opacity(0.22)
}

/// The color of graph lane `i`. The eight hues are ordered so that
/// neighbouring lanes alternate warm and cool; each holds at least 3:1
/// against `background`, `muted` (hover) and `selection` in its appearance.
pub fn lane(i: usize) -> AdaptiveColor {
    const NAMES: [&str; 8] = ["lane-0", "lane-1", "lane-2", "lane-3", "lane-4", "lane-5", "lane-6", "lane-7"];
    token(NAMES[i % NAMES.len()])
}

/// The fill of a ref chip on lane `i`: the lane's hue at [`LANE_TINT`],
/// [`LANE_TINT_HEAD`] for HEAD's. Its text is `foreground`, so it reads in
/// both appearances.
pub fn lane_tint(i: usize, head: bool) -> AdaptiveColor {
    let (light, dark) = if head { LANE_TINT_HEAD } else { LANE_TINT };
    let base = lane(i);
    AdaptiveColor { light: base.opacity(light).light, dark: base.opacity(dark).dark }
}
/// The strength of [`lane_tint`], `(light, dark)`. Dark was 0.16 until
/// 0.1.36, where a remote branch's chip (`origin/…`) all but sank into the
/// background; 0.30 gives it a body as clear as light's 0.24.
pub const LANE_TINT: (f32, f32) = (0.24, 0.30);
/// A HEAD chip's: twice light's rest. Dark stays at the same 0.48 rather
/// than twice its rest, so `foreground` on it keeps its contrast.
pub const LANE_TINT_HEAD: (f32, f32) = (0.48, 0.48);

/// The band a history row lays behind its graph, from its node to the
/// graph column's trailing edge, in lane `i`'s hue
/// (docs/design/graph-bands.md): faint at rest, stronger on the selected
/// row so the selection still reads over it. Stronger in dark, where the
/// same alpha over `background` reads fainter.
pub fn lane_band(i: usize, selected: bool) -> AdaptiveColor {
    band_of(lane(i), if selected { BAND_SELECTED } else { BAND })
}

/// The lead's faint line (docs/design/branch-lead-lane.md, section 15):
/// lane `i`'s hue at [`LANE_GHOST`], solid, so it reads as the lead's own
/// line to come, quieter than any drawn lane and unlike a stash's dashes.
pub fn lane_ghost(i: usize) -> AdaptiveColor {
    band_of(lane(i), LANE_GHOST)
}
/// The strength of [`lane_ghost`], `(light, dark)`.
pub const LANE_GHOST: (f32, f32) = (0.30, 0.35);

/// [`lane_band`] for a stash's row: the neutral ink, not a lane's hue.
pub fn stash_band(selected: bool) -> AdaptiveColor {
    let strength = if selected { STASH_BAND_SELECTED } else { STASH_BAND };
    band_of(theme().muted_foreground, strength)
}

fn band_of(base: AdaptiveColor, (light, dark): (f32, f32)) -> AdaptiveColor {
    AdaptiveColor { light: base.opacity(light).light, dark: base.opacity(dark).dark }
}
/// The soft shadow the message column's leading edge casts over the
/// graph's trailing end (so lanes clipped under it sink into it): ink
/// (`foreground` in light; in dark `background` taken to black, since the
/// message column is `background` itself) at `(0.12, 0.60)` at the edge,
/// or clear for the far end of the gradient.
pub fn edge_shadow(strong: bool) -> AdaptiveColor {
    let (l, d) = if strong { (0.12, 0.60) } else { (0.0, 0.0) };
    AdaptiveColor { light: theme().foreground.opacity(l).light, dark: theme().background.dark.darken(1.0).opacity(d) }
}
/// The shadow's width, on the graph's side of its bar.
pub const SHADOW_W: f32 = 20.0;
/// A band's strength at rest, `(light, dark)`.
pub const BAND: (f32, f32) = (0.26, 0.16);
/// A band's strength on the selected row, `(light, dark)`.
pub const BAND_SELECTED: (f32, f32) = (0.44, 0.32);
/// A stash row's band at rest: grey is not a hue, so it stays quiet.
pub const STASH_BAND: (f32, f32) = (0.18, 0.16);
/// A stash row's band when selected.
pub const STASH_BAND_SELECTED: (f32, f32) = (0.34, 0.32);

/// The edge of a card `depth` (1, 2) behind a ref stack's top card on
/// lane `i`: the lane's hue, stronger than a chip's fill so the edge reads
/// against the card in front of it, fainter the deeper it lies.
pub fn stack_edge(i: usize, depth: usize) -> AdaptiveColor {
    lane(i).opacity(STACK_EDGE_TINT / depth.max(1) as f32)
}
/// The strength of [`stack_edge`] one card deep.
pub const STACK_EDGE_TINT: f32 = 0.56;

/// A person's avatar color from a 16-hue palette tuned for both light and
/// dark appearances.
pub fn avatar_color(i: usize) -> AdaptiveColor {
    const NAMES: [&str; 16] = [
        "avatar-0",
        "avatar-1",
        "avatar-2",
        "avatar-3",
        "avatar-4",
        "avatar-5",
        "avatar-6",
        "avatar-7",
        "avatar-8",
        "avatar-9",
        "avatar-10",
        "avatar-11",
        "avatar-12",
        "avatar-13",
        "avatar-14",
        "avatar-15",
    ];
    token(NAMES[i % NAMES.len()])
}

/// The tinted background of an avatar in `Tone::Tint`: crisp pastel in light
/// and deep translucent hue in dark.
pub fn avatar_tint(i: usize) -> AdaptiveColor {
    let base = avatar_color(i);
    AdaptiveColor { light: base.opacity(0.16).light, dark: base.opacity(0.24).dark }
}

/// A skeleton's bars while content is genuinely loading.
pub fn skeleton() -> AdaptiveColor {
    token("skeleton")
}

/// Radius tiers (the theme's `radius-sm`, `radius` and `radius-lg`):
/// chips, checkboxes and tags; controls; surfaces that hold controls
/// (the dialog).
pub mod radius {
    use nsh_base::theme;
    use nsh_core::prelude::*;

    pub fn sm() -> Points {
        px(theme().number("radius-sm").unwrap_or(4.0) * super::z())
    }
    pub fn md() -> Points {
        px(theme().radius.0 * super::z())
    }
    pub fn lg() -> Points {
        px(theme().number("radius-lg").unwrap_or(10.0) * super::z())
    }
}

/// The height of a history row (the WIP row too).
pub const ROW_H: f32 = 34.0;
/// The refs column's widest, at a history row's leading edge before the
/// graph: a row's branch and tag chips, right-aligned toward the graph.
/// The column is as wide as the listing's widest chip set, up to this, and
/// gives way to the summary (see [`row_fit()`]).
#[allow(dead_code)]
pub const REFS_W: f32 = 160.0;

/// How a history row gives its message room (docs/design/history-rows.md).
#[allow(dead_code)]
pub mod row_fit {
    /// The summary the rule protects.
    pub const SUMMARY_MIN: f32 = 240.0;
    /// The refs column's floor, while the listing has any refs.
    pub const REFS_MIN: f32 = 72.0;
    /// The refs column's widest: the old fixed width.
    pub const REFS_MAX: f32 = super::REFS_W;
    /// The capped graph's floor; lanes past it clip.
    pub const GRAPH_MIN: f32 = 96.0;
    /// A width change at least this big at once glides the columns.
    pub const JUMP: f32 = 24.0;
    /// Between the message, author, date and id columns, and after the id.
    pub const GAP: f32 = 12.0;
    /// The author's slot (a 20 pt avatar centred in it).
    pub const AUTHOR_W: f32 = 28.0;
    /// The date's column.
    pub const DATE_W: f32 = 80.0;
    /// Between the checks' mark and the id.
    pub const MARK_GAP: f32 = 6.0;
    /// The id.
    pub const ID_W: f32 = 64.0;
    /// Before the id, its checks' mark (B3), once the repository is on
    /// GitHub.
    pub const MARK_W: f32 = super::size::GLYPH_SM + MARK_GAP;
}

/// What a history row shows at one width: the refs and graph columns'
/// widths and whether the author, date and id columns show.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RowFit {
    pub refs: f32,
    pub graph: f32,
    pub author: bool,
    pub date: bool,
    pub id: bool,
    /// The slot the id column reserves for its checks' mark: [`row_fit::MARK_W`]
    /// while the repository is on GitHub, else none.
    pub mark: f32,
}

#[allow(dead_code)]
impl RowFit {
    /// The id column's width: the id, and its mark's slot when reserved.
    pub fn id_w(&self) -> f32 {
        row_fit::ID_W + self.mark
    }
}

/// The columns of a history `w` wide (`None`: not measured yet, every
/// column at its natural width) whose listing wants `refs` for its chips
/// and `graph` for its lanes, its ids with their checks' `mark` or not.
/// Starting from every column natural, while
/// the summary is under [`row_fit::SUMMARY_MIN`]: the date drops, the id
/// drops, the refs shrink toward [`row_fit::REFS_MIN`], the author drops,
/// the graph caps toward [`row_fit::GRAPH_MIN`]; the first step that reaches the
/// minimum ends it. A shrinking step takes only the deficit.
#[allow(dead_code)]
pub fn row_fit(w: Option<f32>, refs: f32, graph: f32, mark: bool) -> RowFit {
    use row_fit::{AUTHOR_W, DATE_W, GAP, GRAPH_MIN, REFS_MIN, SUMMARY_MIN};
    let mark = if mark { row_fit::MARK_W } else { 0.0 };
    let mut fit = RowFit { refs, graph, author: true, date: true, id: true, mark };
    let Some(w) = w else { return fit };
    let summary = |f: &RowFit| {
        w - GAP
            - f.refs
            - f.graph
            - if f.author { GAP + AUTHOR_W } else { 0.0 }
            - if f.date { GAP + DATE_W } else { 0.0 }
            - if f.id { GAP + f.id_w() } else { 0.0 }
    };
    let short = |f: &RowFit| SUMMARY_MIN - summary(f);
    let steps: [fn(&mut RowFit, f32); 5] = [
        |f, _| f.date = false,
        |f, _| f.id = false,
        |f, d| f.refs = (f.refs - d).max(REFS_MIN.min(f.refs)),
        |f, _| f.author = false,
        |f, d| f.graph = (f.graph - d).max(GRAPH_MIN.min(f.graph)),
    ];
    for step in steps {
        let d = short(&fit);
        if d <= 0.0 {
            break;
        }
        step(&mut fit, d);
    }
    fit
}
/// The repository tabs' width.
pub const RAIL_W: f32 = 184.0;
/// The repository tabs folded to their marks: a tab's 24 pt mark with its
/// 8 pt padding and 8 pt margin each side (docs/design/rail.md).
pub const RAIL_COLLAPSED_W: f32 = 56.0;
/// The width macOS's window controls (the traffic lights) take at the
/// title bar's leading edge, when the window does not say
/// (`title_bar().left`): the toolbar's text starts past it.
pub const TRAFFIC_LIGHTS_W: f32 = 78.0;
/// The Open repository step's card: its width, its filter band's height
/// and its tallest.
pub const RECENTS_W: f32 = 360.0;
pub const RECENTS_FIELD_H: f32 = 40.0;
pub const RECENTS_MAX_H: f32 = 420.0;
/// The history's author picker (docs/design/author-highlight.md §2): its
/// card's width and tallest, and the most authors it lists with no filter
/// field.
pub const PICK_W: f32 = 320.0;
pub const PICK_MAX_H: f32 = 420.0;
pub const PICK_FIELD_AT: usize = 8;
/// How faint a history row is whose author is not highlighted (§3): its
/// words still read, plainly not the ones asked for.
pub const FADED: f32 = 0.3;
/// The sidebar's width.
pub const SIDEBAR_W: f32 = 236.0;
/// The file view's FILE HISTORY column, between the sidebar and the diff
/// (docs/design/file-history-from-diff.md, section 2): its fixed width.
pub const FILE_HISTORY_W: f32 = 256.0;
/// The narrowest the file view's diff is let be before its Commit pane
/// gives way (narrows, then hides).
pub const FILE_DIFF_MIN: f32 = 480.0;
/// The toolbar's height, which is also the window's title bar.
pub const TOOLBAR_H: f32 = 52.0;
/// The gap between the sidebar's four tabs (docs/design/sidebar-tabs.md).
pub const SIDEBAR_TAB_GAP: f32 = 2.0;
/// The sidebar width (at 100 %) below which the heading's count hides, so
/// the heading has the room.
pub const SIDEBAR_COUNT_MIN_W: f32 = 220.0;
/// The deepest level of a sidebar tree that indents further (docs/design/
/// sidebar-tree-and-accent-selection.md, 2.1); deeper rows sit at its indent.
pub const SIDEBAR_TREE_MAX_DEPTH: usize = 5;
/// The floating dock of the repository's actions (docs/design/dock.md).
/// The pill: `PAD` round its `BUTTON`-tall buttons inside a 1 pt hairline
/// (so `H` is 42), `GAP` between the items of a group and `GROUP_GAP`
/// between groups. A text action (Fetch, Pull, Push) is at least
/// `ACTION_MIN_W` wide with `ACTION_PX` side padding; its count badge is
/// `COUNT_GAP` after the word, `COUNT_H` tall and round, `COUNT_PX` inside.
/// `MARGIN` is its distance from the window's bottom edge (and from the
/// side pane's divider), and `CLEARANCE` the room the panes under it leave
/// at the end of their scroll, so their last rows rise above it.
pub mod dock {
    pub const PAD: f32 = 4.0;
    pub const BUTTON: f32 = super::size::LG;
    pub const GAP: f32 = 2.0;
    /// Between a text action's glyph and its word.
    pub const GLYPH_GAP: f32 = 6.0;
    pub const GROUP_GAP: f32 = 22.0;
    pub const ACTION_MIN_W: f32 = 64.0;
    pub const ACTION_PX: f32 = 14.0;
    pub const COUNT_GAP: f32 = 6.0;
    pub const COUNT_H: f32 = 18.0;
    pub const COUNT_PX: f32 = 5.0;
    pub const MARGIN: f32 = 16.0;
    pub const H: f32 = BUTTON + 2.0 * PAD + 2.0;
    pub const CLEARANCE: f32 = H + MARGIN;
    /// The air a diff leaves between its last line and the dock.
    pub const DIFF_AIR: f32 = 8.0;
}

/// The command palette's card: its width (narrower windows take the
/// window less 48) and its field band's height.
pub const PALETTE_W: f32 = 560.0;
pub const PALETTE_FIELD_H: f32 = 52.0;
/// The palette card's top edge, from the window's: the toolbar's bottom
/// plus 24, so the repository's name stays readable through the scrim.
pub const PALETTE_TOP: f32 = TOOLBAR_H + 24.0;
/// The palette card's tallest.
pub const PALETTE_MAX_H: f32 = 480.0;

/// The commit graph's geometry, in points (docs/design/redesign.md, "The
/// graph"). One canvas per row draws it.
pub mod graph {
    /// The distance between lane centres. Always this: a graph with many
    /// lanes does not narrow its lanes or shrink its nodes, it clips the
    /// lanes past its column's width (docs/design/graph-bands.md, 2.1).
    /// 22 since 0.1.53 (was 30): a smaller graph, same proportions.
    pub const PITCH: f32 = 22.0;
    /// The most lanes the column's natural width shows; the user can drag
    /// it wider, and a narrow window caps it.
    pub const ROOMY_LANES: usize = 10;
    /// Space before the first lane and after the last.
    pub const INSET: f32 = 10.0;
    /// A lane's stroke.
    pub const LINE: f32 = 2.0;
    /// A commit's avatar node's diameter (26 before 0.1.53).
    pub const NODE: f32 = 20.0;
    /// The ring around HEAD's node: its stroke and the gap inside it.
    pub const HEAD_RING: f32 = 1.5;
    pub const HEAD_GAP: f32 = 2.0;
    /// The 1 pt line from the graph's leading edge to a commit with refs,
    /// leading the eye from its chips (in the refs column) to its node.
    pub const REF_LINE: f32 = 1.0;
    /// The WIP connector's dash and gap.
    pub const DASH: f32 = 3.0;

    /// The graph column's natural width for `lanes` lanes, at most
    /// [`ROOMY_LANES`] of them: the inset, the lanes, the tail the last
    /// lane's band runs into, and the bar. It is the same for every row
    /// and does not change while scrolling.
    pub fn width(lanes: usize) -> f32 {
        INSET + lanes.clamp(1, ROOMY_LANES) as f32 * PITCH + TAIL + BAR
    }

    /// The diameter of a commit's mark: [`NODE`] for a portrait,
    /// [`MERGE_DOT`] for a merge's dot.
    pub fn mark(merge: bool) -> f32 {
        if merge { MERGE_DOT } else { NODE }
    }

    /// A stash's mark (docs/design/stash-graph.md): a dashed hollow circle,
    /// [`STASH_INSET`] inside the commit's node so it reads lighter than a
    /// commit.
    pub const STASH_INSET: f32 = 5.0;
    /// The stash mark's stroke.
    pub const STASH_LINE: f32 = 1.5;

    /// A stash's mark: 15 pt. Lines on a stash's row stop at half of it.
    pub const STASH_MARK: f32 = NODE - STASH_INSET;

    /// The radius of HEAD's ring, out to the middle of its stroke.
    pub fn head_ring(merge: bool) -> f32 {
        mark(merge) / 2.0 + HEAD_GAP + HEAD_RING / 2.0
    }

    /// The lane-coloured ring round a commit's avatar.
    pub const RING: f32 = 2.0;
    /// A merge's solid dot across, at every pitch.
    pub const MERGE_DOT: f32 = 8.0;
    /// A row's band stops this far from the row's top and bottom edges, so
    /// neighbouring bands read apart (8 pt between them).
    pub const BAND_INSET: f32 = 4.0;
    /// The bar in the row's lane colour at the graph column's trailing edge.
    pub const BAR: f32 = 3.0;
    /// Room after the last lane's column, before the bar, so the band of a
    /// commit on the last lane still shows.
    pub const TAIL: f32 = 24.0;

    /// One row's measures for a graph `lanes` wide; lines stop at the
    /// mark's edge, or short of HEAD's ring on HEAD's row.
    pub fn geometry(head: bool, merge: bool) -> crate::graph::Geometry {
        let edge = if head { head_ring(merge) + HEAD_RING / 2.0 } else { mark(merge) / 2.0 };
        crate::graph::Geometry { pitch: PITCH, row_h: super::ROW_H, inset: INSET, edge }
    }
}

/// The type ramp: every text in the app takes one of these roles. Sizes
/// are nsh's presets (12, 14, 18, 24 pt); two weights in chrome (regular,
/// medium), light for the large sizes.
pub mod typography {
    use nsh_base::theme;
    use nsh_core::prelude::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Type {
        /// 24/32 light: the one headline of an empty window or pane.
        Hero,
        /// 18/28 light: the object a pane is about (the repository in the
        /// toolbar, a commit's summary, a dialog's question).
        Title,
        /// 14/20 medium: a pane's or row's name (the diff's file, an author).
        Heading,
        /// 14/20 regular: what is read (summaries, file names, messages).
        Body,
        /// 12/16 regular, muted: dates, counts, origins, hints.
        Meta,
        /// 12/16 medium, upper case, tracked 0.6, muted: group headers.
        /// Callers write the upper case themselves (`"LOCAL"`).
        Eyebrow,
        /// 12/16 monospace, muted: ids, shas.
        Mono,
    }

    /// `s` with a font size and line height of `size` / `line` points at
    /// 100 %, following the window's zoom (the type is set again at its
    /// real size, never stretched).
    pub fn sized<S: Styled>(s: S, size: f32, line: f32) -> S {
        s.text_size(move || px(size * super::z())).line_height(move || px(line * super::z()))
    }

    impl Type {
        /// `s` set in this role.
        pub fn apply<S: Styled>(self, s: S) -> S {
            match self {
                Type::Hero => sized(s, 24.0, 32.0).font_weight(FontWeight::LIGHT),
                Type::Title => sized(s, 18.0, 28.0).font_weight(FontWeight::LIGHT),
                Type::Heading => sized(s, 14.0, 20.0).font_weight(FontWeight::MEDIUM),
                Type::Body => sized(s, 14.0, 20.0).font_weight(FontWeight::NORMAL),
                Type::Meta => sized(s, 12.0, 16.0).text_color(move || theme().muted_foreground),
                Type::Eyebrow => sized(s, 12.0, 16.0)
                    .font_weight(FontWeight::MEDIUM)
                    .letter_spacing(move || px(0.6 * super::z()))
                    .text_color(move || theme().muted_foreground),
                Type::Mono => sized(s, 12.0, 16.0)
                    .tabular_nums()
                    .font_family(move || theme().font_mono.clone().unwrap_or_else(|| "Menlo".into()))
                    .text_color(move || theme().muted_foreground),
            }
        }
    }
}

/// Control sizes: one size sets height, padding, text and glyph together.
#[allow(dead_code)] // the whole scale, some steps not used yet
pub mod size {
    /// Actions on a diff's hunk header, which is one 20 pt diff line tall.
    pub const XS: f32 = 18.0;
    /// Row actions, pane-header actions, segments, chips' height is 20.
    pub const SM: f32 = 24.0;
    /// The default: fields, buttons, dialog actions, toolbar icon buttons.
    pub const MD: f32 = 28.0;
    /// The commit button, the empty window's action.
    pub const LG: f32 = 32.0;
    /// A ref chip's height.
    pub const CHIP: f32 = 20.0;
    /// The least a ref chip's name narrows to when space is short: a name
    /// narrower than this stays whole.
    pub const CHIP_NAME_MIN: f32 = 32.0;
    /// How far each card behind a ref stack's top card shows below it
    /// (docs/design/history-rows.md §3.1): a 1 pt gap, then 2 pt of the
    /// card's edge; two cards take the 6 pt between a chip and the row's
    /// edge.
    pub const STACK_EDGE: f32 = 3.0;
    /// How much narrower, a side, each card behind is than the one in
    /// front: the pile recedes.
    pub const STACK_INSET: f32 = 6.0;
    /// The cards a ref stack shows at most, its top card included; the
    /// rest are a count beside it.
    pub const STACK_LAYERS: usize = 3;
    /// Glyphs: in SM controls and rows, in MD controls, in the toolbar.
    pub const GLYPH_SM: f32 = 14.0;
    pub const GLYPH_MD: f32 = 15.0;
    pub const GLYPH_TOOL: f32 = 16.0;
    /// A pane header's height (history has none; diff, changes, details).
    pub const PANE_HEADER: f32 = 40.0;
    /// A list row in the sidebar, changes and details.
    pub const LIST_ROW: f32 = 28.0;
    /// The in-progress banner under the toolbar (a merge, a rebase).
    pub const BANNER: f32 = 44.0;
    /// A row of the diff (nsh's `DiffView` default line height): a hunk
    /// header is one.
    pub const DIFF_LINE: f32 = 20.0;
}

/// The window's zoom (docs/design/ui-zoom.md): the steps ⌘- and ⌘= move
/// between, ⌘0's 100 %, and how long the percentage shows after a step.
/// Every size in this file is at 100 %; the window multiplies it by the
/// zoom where it is used.
pub mod zoom {
    /// The steps, smallest first: Settings ▸ Appearance ▸ Zoom shows each.
    pub const STEPS: [f32; 8] = [0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5];
    /// What each step reads as ([`label`]), as Settings' segments are named.
    pub const LABELS: [&str; 8] = ["67%", "75%", "80%", "90%", "100%", "110%", "125%", "150%"];
    /// ⌘0, and a settings file without a zoom or with one off the steps
    /// that is not finite.
    pub const DEFAULT: f32 = 1.0;
    /// The scale every step is taken from: "100 %" draws the sizes in this
    /// file at 90 %, githago's compact density (the steps keep their names).
    pub const BASE: f32 = 0.9;
    /// Where [`DEFAULT`] is among [`STEPS`].
    const DEFAULT_INDEX: usize = 4;
    /// How long the percentage stays after the last step, in ms, before it
    /// fades (`motion::FAST`).
    pub const INDICATOR_HOLD: f32 = 1200.0;
    /// The percentage's pill: its height and side padding, at 100 % (it
    /// grows with the zoom like everything else).
    pub const INDICATOR_H: f32 = 32.0;
    pub const INDICATOR_PX: f32 = 14.0;
    /// The pill's distance below the toolbar.
    pub const INDICATOR_TOP: f32 = 16.0;

    /// `zoom` on a step: the nearest one (a hand-edited settings file).
    pub fn snap(zoom: f32) -> f32 {
        if !zoom.is_finite() {
            return DEFAULT;
        }
        STEPS.into_iter().min_by(|a, b| (a - zoom).abs().total_cmp(&(b - zoom).abs())).unwrap_or(DEFAULT)
    }

    /// The step after `zoom` (⌘=), or `None` at the largest.
    pub fn bigger(zoom: f32) -> Option<f32> {
        let at = snap(zoom);
        STEPS.into_iter().find(|s| *s > at)
    }

    /// The step before `zoom` (⌘-), or `None` at the smallest.
    pub fn smaller(zoom: f32) -> Option<f32> {
        let at = snap(zoom);
        STEPS.into_iter().rev().find(|s| *s < at)
    }

    /// Where `zoom` is among [`STEPS`] (Settings' segment).
    pub fn index(zoom: f32) -> usize {
        let at = snap(zoom);
        STEPS.iter().position(|s| (s - at).abs() < f32::EPSILON).unwrap_or(DEFAULT_INDEX)
    }

    /// What it reads as: "110%".
    pub fn label(zoom: f32) -> String {
        format!("{}%", (snap(zoom) * 100.0).round() as i32)
    }

    /// `points` at `zoom`, on the half point so hairlines and 1 pt strokes
    /// stay on the pixel grid of a 2× display.
    pub fn scaled(points: f32, zoom: f32) -> f32 {
        (points * zoom * 2.0).round() / 2.0
    }
}

thread_local! {
    /// The window's zoom, made once by the root ([`install_zoom`]).
    static ZOOM: std::cell::Cell<Option<Memo<f32>>> = const { std::cell::Cell::new(None) };
}

/// Makes `zoom` (a memo of the settings' zoom) the window's: [`z`] and
/// every scaled size read it. Call once in the root, before building.
pub fn install_zoom(zoom: Memo<f32>) {
    ZOOM.with(|z| z.set(Some(zoom)));
}

/// The window's scale now (`zoom::BASE` at 100 %), tracked: a closure that reads it
/// runs again when the zoom steps. 1.0 before the root installs it.
pub fn z() -> f32 {
    base() * ZOOM.with(std::cell::Cell::get).map_or(1.0, |m| m.get())
}

/// The scale "100 %" draws at: [`zoom::BASE`], unless a test asked for
/// the sizes as written ([`crate::use_scale`]).
static BASE_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn base() -> f32 {
    match BASE_SCALE.load(std::sync::atomic::Ordering::Relaxed) {
        0 => zoom::BASE,
        bits => f32::from_bits(bits),
    }
}

/// Draws "100 %" at `scale` from now on (tests that measure the sizes in
/// this file use 1.0).
pub fn set_base(scale: f32) {
    BASE_SCALE.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// `points` at the window's zoom, on the half point (tracked).
pub fn zf(points: f32) -> f32 {
    zoom::scaled(points, z())
}

/// A length of `points` at 100 %, as a binding for a style method
/// (`.w(zpx(24.0))`): it follows the zoom without remaking the view.
pub fn zpx(points: f32) -> impl Fn() -> Points + Copy + 'static {
    move || px(zf(points))
}

/// Text of `points` at 100 % (a font size or a line height), as a binding:
/// not on the half point, since type is set at its real size.
pub fn zpx_text(points: f32) -> impl Fn() -> Points + Copy + 'static {
    move || px(points * z())
}

/// How much the graph's drawing (in points at 100 %) is scaled: the row
/// height's, so a lane runs unbroken from one row to the next (tracked).
pub fn graph_scale() -> f32 {
    row_h() / ROW_H
}

/// A history row's height at the window's zoom (tracked).
pub fn row_h() -> f32 {
    zf(ROW_H)
}

/// Motion tokens, in milliseconds (the design guides' "Define motion
/// tokens once"). Under reduced motion nothing uses them: changes jump.
/// The whole scale is kept, some steps not used yet.
#[allow(dead_code)]
pub mod motion {
    use nsh_core::prelude::Easing;

    /// A hover wash, a color change.
    pub const INSTANT: f32 = 120.0;
    /// A press, a control's state.
    pub const FAST: f32 = 180.0;
    /// Moving into place: a glyph settling, a selection sliding.
    pub const BASE: f32 = 240.0;
    /// The accent crossing to the shown repository's on a switch: the
    /// rail, the selection and the wash under the pane ease from the old
    /// hue to the new one together (docs/design/repo-accent-and-sidebar-width.md §7.3).
    pub const RECOLOUR: f32 = BASE;
    /// Reveals: a menu or dialog opening.
    pub const SLOW: f32 = 360.0;
    /// Unhurried: a skeleton's half breath is 2×.
    pub const SLOWER: f32 = 500.0;
    /// A busy glyph's half turn (a full turn in 900 ms): calm, not urgent.
    pub const SPIN_HALF_TURN: f32 = 450.0;
    /// How long a load runs before its skeleton or "Loading…" shows, so a
    /// fast read never flashes one.
    pub const REVEAL_DELAY: f32 = 150.0;
    /// The search's scroll to a match (docs/design/search-highlight.md §7):
    /// a short hop within a screen takes [`SEEK_NEAR`], anything further
    /// [`SEEK`], never longer however far the match is (a far one jumps to
    /// a screen short of it first, then glides the last screen).
    pub const SEEK: f32 = FAST;
    pub const SEEK_NEAR: f32 = INSTANT;
    /// The furthest a seek glides, in viewports: beyond it the rest is a jump.
    pub const SEEK_REACH: f32 = 1.0;
    /// The delay between the steps of a wave (Settings' sections).
    pub const STAGGER: f32 = 40.0;
    /// The history's entrance on the first read: the graph draws down the
    /// rows in view, nodes popping, text fading in (`crate::entrance`).
    pub const ENTRANCE: f32 = 420.0;

    /// Distances: a label rising, a popup or pane sliding, items entering.
    pub const RISE: f32 = 4.0;
    pub const SLIDE: f32 = 8.0;
    pub const TRAVEL: f32 = 16.0;

    /// [`RISE`], [`SLIDE`] and [`TRAVEL`] at the window's zoom now, for a
    /// motion made as a view is (not a binding): a 4 pt rise at 150 % is
    /// 6 pt, in proportion.
    pub fn rise_dist() -> f32 {
        RISE * zoom_now()
    }
    pub fn slide() -> f32 {
        SLIDE * zoom_now()
    }
    pub fn travel() -> f32 {
        TRAVEL * zoom_now()
    }
    fn zoom_now() -> f32 {
        nsh_core::prelude::untracked(super::z)
    }

    /// Scales: a button pressed, an icon button pressed, a dialog entering.
    pub const PRESS: f32 = 0.97;
    pub const PRESS_ICON: f32 = 0.95;
    pub const ENTER: f32 = 0.97;

    /// The soft settle of a press.
    pub fn soft() -> Easing {
        Easing::Bezier(0.22, 1.0, 0.36, 1.0)
    }

    use nsh_core::animation::PlaybackDirection;
    use nsh_core::prelude::{KeyframeTiming, MotionChannel, MotionSpec};

    /// A motion over `ms` from `from` (each channel's start) to rest:
    /// an entrance. Played with `Motion::entering`, the view's first frame
    /// is where it starts.
    pub fn enter(ms: f32, easing: Easing, from: &[(MotionChannel, f32)]) -> MotionSpec {
        from.iter().fold(MotionSpec::new(KeyframeTiming::new(ms).easing(easing)), |spec, &(c, v)| spec.values(c, [v, c.identity()]))
    }

    /// A motion over `ms` from rest to `to`: an exit.
    pub fn exit(ms: f32, easing: Easing, to: &[(MotionChannel, f32)]) -> MotionSpec {
        to.iter().fold(MotionSpec::new(KeyframeTiming::new(ms).easing(easing)), |spec, &(c, v)| spec.values(c, [c.identity(), v]))
    }

    /// A fade in, rising `RISE`: content that arrives in place.
    pub fn rise() -> MotionSpec {
        enter(FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateY, rise_dist())])
    }

    /// [`rise`] that waits `delay` ms first: one step of a wave
    /// (Settings' sections, `STAGGER` apart).
    pub fn rise_after(delay: f32) -> MotionSpec {
        MotionSpec::new(KeyframeTiming::new(FAST).easing(Easing::EaseOut).delay(delay))
            .values(MotionChannel::Opacity, [0.0, 1.0])
            .values(MotionChannel::TranslateY, [rise_dist(), 0.0])
    }

    /// A shared element's move (docs/design/shared-element-transitions.md):
    /// the file's name, or a header's leading group, travelling from where
    /// it showed to its place in the view that replaces it. `BASE`, eased in
    /// and out as a `glide` is, so it lands with the layout it moves beside.
    /// nsh places it at once under reduced motion.
    pub fn flight() -> nsh_core::LayoutTransition {
        nsh_core::LayoutTransition::new(nsh_core::LayoutCurve::EaseInEaseOut, flight_ms())
    }

    /// How long a flight lasts: [`BASE`]. Debug builds read
    /// `GITHAGO_FLIGHT_MS` (the `flight-slow` capture holds a move for a
    /// minute so a screenshot can catch it).
    pub fn flight_ms() -> f32 {
        #[cfg(debug_assertions)]
        if let Some(ms) = std::env::var("GITHAGO_FLIGHT_MS").ok().and_then(|v| v.parse::<f32>().ok()) {
            return ms;
        }
        BASE
    }

    /// A plain fade in: a sibling cross-fading in.
    pub fn fade() -> MotionSpec {
        enter(FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0)])
    }

    /// A skeleton's breath: 1 ↔ 0.55, a second each way, for good.
    pub fn breath() -> MotionSpec {
        MotionSpec::new(KeyframeTiming::new(SLOWER * 2.0).easing(Easing::EaseInOut).infinite().direction(PlaybackDirection::Alternate))
            .values(MotionChannel::Opacity, [1.0, 0.55])
    }
}

#[cfg(test)]
mod tests {
    use super::graph::{NODE, PITCH, STASH_MARK, geometry, mark, width};
    use super::{ACCENT_ROLES, Accent, SIDEBAR_ROLES, THEME, themed};

    #[test]
    fn every_accent_has_its_palette_and_blue_is_the_theme_as_written() {
        let plain: serde_json::Value = serde_json::from_str(THEME).unwrap();
        for accent in Accent::ALL {
            let json: serde_json::Value = serde_json::from_str(&themed(accent).unwrap()).unwrap();
            for appearance in ["light", "dark"] {
                for (role, suffix) in ACCENT_ROLES.into_iter().chain(SIDEBAR_ROLES) {
                    let at = |v: &serde_json::Value, k: &str| v[&"cssVars"][appearance][k].as_str().map(str::to_owned);
                    let want = at(&plain, &format!("accent-{}{suffix}", accent.name().to_lowercase()));
                    assert!(want.is_some(), "{accent:?} {appearance} {role}");
                    assert_eq!(at(&json, role), want, "{accent:?} {appearance} {role}");
                    // The sidebar's roles as written are graphite's, today's.
                    if accent == Accent::Blue && !SIDEBAR_ROLES.iter().any(|(r, _)| *r == role) {
                        assert_eq!(at(&plain, role), want, "blue is today's {role} in {appearance}");
                    }
                    if accent == Accent::Graphite && SIDEBAR_ROLES.iter().any(|(r, _)| *r == role) {
                        assert_eq!(at(&plain, role), want, "graphite's wash is today's {role} in {appearance}");
                    }
                }
            }
        }
        assert!(nsh_base::tokens_of(Some(&themed(Accent::Teal).unwrap())).is_ok());
    }

    #[test]
    fn the_curated_selected_steps_are_the_derivations_of_their_bases() {
        let theme: serde_json::Value = serde_json::from_str(THEME).unwrap();
        for appearance in ["light", "dark"] {
            for accent in Accent::ALL {
                let at = |s: &str| {
                    let k = format!("accent-{}{s}", accent.key());
                    theme["cssVars"][appearance][&k].as_str().unwrap_or_else(|| panic!("no {k} in {appearance}")).to_owned()
                };
                let c = |s: &str| super::rgb(&at(s)).unwrap();
                let (fill, ink) = super::custom_accent::selected_steps(c(""), c("-wash"), appearance == "dark");
                assert_eq!((super::hex(fill), super::hex(ink)), (at("-wash-selected"), at("-ink")), "{accent:?} {appearance}");
            }
        }
    }

    #[test]
    fn the_rail_takes_the_accent_deeper_than_the_sidebar_and_still_reads() {
        for accent in Accent::ALL {
            let json: serde_json::Value = serde_json::from_str(&themed(accent).unwrap()).unwrap();
            for appearance in ["light", "dark"] {
                rail_reads(&json, appearance, &format!("{accent:?}"));
            }
        }
    }

    /// The rail's floors in a themed file's `appearance`.
    fn rail_reads(json: &serde_json::Value, appearance: &str, accent: &str) {
        let at = |k: &str| json["cssVars"][appearance][k].as_str().unwrap_or_else(|| panic!("no {k}")).to_owned();
        let light = appearance == "light";
        let id = format!("{accent} {appearance}");
        let (rail, hover, chosen) = (at("rail"), at("rail-hover"), at("rail-selection"));
        let (fg, wash) = (at("foreground"), at("sidebar"));
        let quiet = at("rail-muted");
        assert!(contrast(&quiet, &rail) >= 4.1, "{id}: quiet text on the rail");
        assert!(contrast(&quiet, &chosen) >= 3.6, "{id}: quiet text on the shown tab");
        assert!(contrast(&fg, &chosen) >= 7.0, "{id}: foreground on the shown tab");
        assert!(contrast(&fg, &hover) >= 7.0, "{id}: foreground on a hovered tab");
        assert!(contrast(&chosen, &rail) >= 1.2, "{id}: the shown tab off the rail");
        // Deeper than the sidebar's wash: darker in light, lighter in dark.
        let y = |h: &str| oklab(h)[0];
        let ramp = [y(&wash), y(&rail), y(&hover)];
        assert!(ramp.windows(2).all(|w| if light { w[0] > w[1] } else { w[0] < w[1] }), "{id}: wash, rail, hover {ramp:?}");
    }

    /// `#rrggbb` as 0–1 channels.
    fn rgb(hex: &str) -> [f64; 3] {
        let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap();
        [(n >> 16) & 255, (n >> 8) & 255, n & 255].map(|c| f64::from(c) / 255.0)
    }
    fn linear(c: f64) -> f64 {
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    /// WCAG 2 contrast of two colours.
    fn contrast(a: &str, b: &str) -> f64 {
        let lum = |h: &str| {
            let [r, g, b] = rgb(h).map(linear);
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    /// `OKLab`, for how far apart two colours look.
    #[allow(clippy::many_single_char_names)] // the colour science's own names
    fn oklab(h: &str) -> [f64; 3] {
        let [r, g, b] = rgb(h).map(linear);
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        [
            0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
            1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
            0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
        ]
    }

    /// The floors every accent's palette (`k(suffix)`) holds in one
    /// appearance, on its `[background, foreground, muted-foreground]`.
    fn palette_reads(k: &dyn Fn(&str) -> String, [bg, fg, muted]: [&str; 3], light: bool, id: &str) {
        // Text on the base (a primary button, a monogram's letter).
        assert!(contrast(&k("-foreground"), &k("")) >= 4.5, "{id}: foreground on base");
        // The base as a ring or a glyph, on the window and on the sidebar.
        assert!(contrast(&k(""), bg) >= 3.0, "{id}: base on background");
        assert!(contrast(&k(""), &k("-wash")) >= 3.0, "{id}: base on the sidebar");
        // The sidebar's text: no worse than today's grey sidebar.
        assert!(contrast(fg, &k("-wash-strong")) >= 7.0, "{id}: foreground on a selected row");
        let (wash, strong) = if light { (3.95, 3.5) } else { (5.0, 4.3) };
        assert!(contrast(muted, &k("-wash")) >= wash, "{id}: muted on the sidebar");
        assert!(contrast(muted, &k("-wash-strong")) >= strong, "{id}: muted on a selected row");
        // A selected row's ink, on its fill and on the wash (the current
        // branch's name), as body text.
        assert!(contrast(&k("-ink"), &k("-wash-selected")) >= 4.5, "{id}: ink on a selected row");
        assert!(contrast(&k("-ink"), &k("-wash")) >= 4.5, "{id}: ink on the sidebar");
        // The ramp runs one way: wash, hover, strong (pressed), selected.
        let y = |s: &str| oklab(&k(s))[0];
        let ramp = [y("-wash"), y("-wash-hover"), y("-wash-strong"), y("-wash-selected")];
        assert!(ramp.windows(2).all(|w| if light { w[0] > w[1] } else { w[0] < w[1] }), "{id}: ramp order {ramp:?}");
    }

    /// The custom colours the sweeps try: greys, primaries and
    /// secondaries, near-white and near-black, the curated bases, and 200
    /// more from a fixed seed.
    fn sweep() -> Vec<[u8; 3]> {
        let mut out: Vec<[u8; 3]> = (0..=16).map(|i| [(i * 255 / 16) as u8; 3]).collect();
        out.extend([
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [255, 255, 0],
            [0, 255, 255],
            [255, 0, 255],
            [254, 254, 250],
            [250, 255, 252],
            [3, 2, 8],
            [12, 0, 0],
            [0, 8, 2],
            [255, 128, 0],
            [128, 0, 255],
            [0x3b, 0x6c, 0xf6],
            [0xe0, 0x59, 0x2a],
        ]);
        let mut x = 0x2545_f491_u32;
        for _ in 0..200 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            out.push([(x >> 16) as u8, (x >> 8) as u8, x as u8]);
        }
        out
    }

    #[test]
    fn a_custom_colour_reads_in_both_appearances_as_the_curated_ones_do() {
        let theme: serde_json::Value = serde_json::from_str(THEME).unwrap();
        for appearance in ["light", "dark"] {
            let at = |k: &str| theme["cssVars"][appearance][k].as_str().unwrap_or_else(|| panic!("no {k} in {appearance}")).to_owned();
            let (bg, fg, muted) = (at("background"), at("foreground"), at("muted-foreground"));
            let light = appearance == "light";
            // The derivation's ground is the file's.
            let ground = if light { super::custom_accent::LIGHT_GROUND } else { super::custom_accent::DARK_GROUND };
            assert_eq!(super::hex(ground), bg, "{appearance}");
            for pick in sweep() {
                let accent = Accent::Custom(pick);
                let palette = accent.palette(!light).unwrap();
                let k = |suffix: &str| super::hex(palette.get(suffix).unwrap());
                palette_reads(&k, [&bg, &fg, &muted], light, &format!("{} {appearance}", accent.saved()));
            }
        }
    }

    #[test]
    fn a_custom_colour_installs_its_palette_and_its_rail() {
        for pick in sweep() {
            let accent = Accent::Custom(pick);
            let json: serde_json::Value = serde_json::from_str(&themed(accent).unwrap()).unwrap();
            for appearance in ["light", "dark"] {
                let palette = accent.palette(appearance == "dark").unwrap();
                for (role, suffix) in ACCENT_ROLES.into_iter().chain(SIDEBAR_ROLES) {
                    let got = json["cssVars"][appearance][role].as_str().map(str::to_owned);
                    assert_eq!(got, Some(super::hex(palette.get(suffix).unwrap())), "{} {appearance} {role}", accent.saved());
                }
                rail_reads(&json, appearance, &accent.saved());
            }
        }
        assert!(nsh_base::tokens_of(Some(&themed(Accent::Custom([0xe0, 0x59, 0x2a])).unwrap())).is_ok());
        // What the derivation checks the rail against is the file's.
        let plain: serde_json::Value = serde_json::from_str(THEME).unwrap();
        for (appearance, (fg, chosen)) in [("light", super::RAIL_GIVENS.0), ("dark", super::RAIL_GIVENS.1)] {
            assert_eq!(plain["cssVars"][appearance]["foreground"].as_str(), Some(super::hex(fg).as_str()));
            assert_eq!(plain["cssVars"][appearance]["rail-selection"].as_str(), Some(super::hex(chosen).as_str()));
        }
    }

    #[test]
    fn an_accent_saves_as_its_key_or_its_colour() {
        for accent in Accent::ALL {
            assert_eq!(Accent::parse(&accent.saved()), Some(accent));
            assert_eq!(serde_json::to_string(&accent).unwrap(), format!("\"{}\"", accent.key()));
        }
        let custom = Accent::Custom([0xe0, 0x59, 0x2a]);
        assert_eq!(custom.saved(), "#e0592a");
        assert_eq!(serde_json::from_str::<Accent>("\"#E0592A\"").unwrap(), custom);
        assert_eq!(serde_json::from_str::<Accent>("\"#e0592a\"").unwrap(), custom);
        for bad in ["\"chartreuse\"", "\"#e0592\"", "\"#zzzzzz\"", "\"Teal\"", "7"] {
            assert!(serde_json::from_str::<Accent>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_accent_reads_in_both_appearances_and_none_is_another() {
        let theme: serde_json::Value = serde_json::from_str(THEME).unwrap();
        for appearance in ["light", "dark"] {
            let at = |k: &str| theme["cssVars"][appearance][k].as_str().unwrap_or_else(|| panic!("no {k} in {appearance}")).to_owned();
            let (bg, fg, muted) = (at("background"), at("foreground"), at("muted-foreground"));
            let light = appearance == "light";
            for accent in Accent::ALL {
                let k = |suffix: &str| at(&format!("accent-{}{suffix}", accent.key()));
                palette_reads(&k, [&bg, &fg, &muted], light, &format!("{accent:?} {appearance}"));
            }
            // Ten colours a person tells apart, and none a status colour.
            for (i, a) in Accent::ALL.iter().enumerate() {
                for b in &Accent::ALL[i + 1..] {
                    let d = oklab(&at(&format!("accent-{}", a.key())))
                        .iter()
                        .zip(oklab(&at(&format!("accent-{}", b.key()))))
                        .map(|(x, y)| (x - y).powi(2))
                        .sum::<f64>()
                        .sqrt();
                    assert!(d >= 0.06, "{a:?} and {b:?} in {appearance}: {d:.3} apart");
                }
                for status in ["added", "modified", "deleted"] {
                    let d = oklab(&at(&format!("accent-{}", a.key())))
                        .iter()
                        .zip(oklab(&at(status)))
                        .map(|(x, y)| (x - y).powi(2))
                        .sum::<f64>()
                        .sqrt();
                    assert!(d >= 0.07, "{a:?} and {status} in {appearance}: {d:.3} apart");
                }
            }
        }
    }

    #[test]
    fn the_pull_request_glyph_tones_read_on_the_sidebar() {
        let theme: serde_json::Value = serde_json::from_str(THEME).unwrap();
        for appearance in ["light", "dark"] {
            let at =
                |k: &str| super::rgb(theme["cssVars"][appearance][k].as_str().unwrap_or_else(|| panic!("no {k} in {appearance}"))).unwrap();
            // The sidebar's own fills, and every accent's wash that takes
            // their place (`SIDEBAR_ROLES`), with the contrast a glyph
            // needs on each: 3:1 at rest (WCAG's non-text contrast); on a
            // selected row's fill a little less, as `added` on the blue
            // wash's strongest step (2.96:1) has always had.
            let mut fills = vec![("sidebar".to_owned(), 3.0), ("sidebar-accent".to_owned(), 2.9)];
            for accent in Accent::ALL {
                fills.push((format!("accent-{}-wash", accent.key()), 3.0));
                fills.push((format!("accent-{}-wash-strong", accent.key()), 2.9));
            }
            for tone in ["added", "deleted", "merged", "muted-foreground"] {
                for (fill, least) in &fills {
                    let c = super::custom_accent::contrast(at(tone), at(fill));
                    assert!(c >= *least, "{tone} on {fill} in {appearance}: {c:.2}");
                }
            }
        }
    }

    #[test]
    fn auto_spreads_names_over_the_ten_and_never_moves() {
        let auto = |n: &str| Accent::auto(n);
        // Fixed: a change here recolours repositories left on Auto.
        assert_eq!(
            ["alpha", "beta", "gamma", "crepe", "githago", "open-webui", "nsh"].map(auto),
            [Accent::Violet, Accent::Sky, Accent::Sand, Accent::Slate, Accent::Plum, Accent::Teal, Accent::Blue]
        );
        let names: Vec<String> = (0..1000).map(|i| format!("repo-{i}")).collect();
        for accent in Accent::ALL {
            let n = names.iter().filter(|n| auto(n) == accent).count();
            assert!((70..=130).contains(&n), "{accent:?} takes {n} of 1000");
        }
    }

    #[test]
    fn each_name_is_offered_its_own_four_hues_besides_auto() {
        for name in ["alpha", "crepe", "githago", "nsh", "open-webui"] {
            let offered = Accent::offered(name);
            assert_eq!(offered.len(), Accent::OFFERED, "{name}");
            assert!(!offered.contains(&Accent::auto(name)), "{name}: Auto's hue is not offered twice");
            let mut unique = offered.clone();
            unique.dedup();
            unique.sort_by_key(|a| a.key());
            unique.dedup();
            assert_eq!(unique.len(), Accent::OFFERED, "{name}: {offered:?}");
            assert_eq!(Accent::offered(name), offered, "{name}: fixed");
        }
        // Different names, different sets; and every hue is offered to some.
        let sets: Vec<Vec<Accent>> = (0..200).map(|i| Accent::offered(&format!("repo-{i}"))).collect();
        let distinct: std::collections::HashSet<_> = sets.iter().cloned().collect();
        assert!(distinct.len() > 100, "{} distinct sets of 200", distinct.len());
        for accent in Accent::ALL {
            let n = sets.iter().filter(|s| s.contains(&accent)).count();
            assert!(n >= 40, "{accent:?} offered to {n} of 200");
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // steps are exact constants
    fn zoom_steps_between_67_and_150_and_snaps_strays() {
        use super::zoom::{STEPS, bigger, index, label, scaled, smaller, snap};
        assert_eq!(bigger(1.0), Some(1.1));
        assert_eq!(bigger(1.5), None);
        assert_eq!(smaller(1.0), Some(0.9));
        assert_eq!(smaller(0.8), Some(0.75));
        assert_eq!(smaller(0.67), None);
        assert_eq!(snap(0.1), 0.67);
        assert_eq!(STEPS[4], super::zoom::DEFAULT);
        assert_eq!(index(1.0), 4);
        assert_eq!(snap(1.17), 1.1);
        assert_eq!(snap(9.0), 1.5);
        assert_eq!(snap(f32::NAN), 1.0);
        assert_eq!(index(1.25), 6);
        assert_eq!(label(1.25), "125%");
        assert_eq!(label(0.9), "90%");
        assert_eq!(label(0.67), "67%");
        assert_eq!(scaled(1.0, 1.25), 1.5);
        assert_eq!(scaled(34.0, 1.1), 37.5);
        for (step, name) in STEPS.into_iter().zip(super::zoom::LABELS) {
            assert_eq!(label(step), name);
        }
        for pair in STEPS.windows(2) {
            assert_eq!(bigger(pair[0]), Some(pair[1]));
            assert_eq!(smaller(pair[1]), Some(pair[0]));
        }
    }

    #[test]
    fn the_graph_column_has_one_width_for_every_row() {
        let whole = |v: f32| v as i32;
        assert_eq!((whole(width(1)), whole(width(10))), (59, 257));
        assert_eq!(whole(width(0)), whole(width(1)));
        // The pitch and node never shrink: a graph with many lanes keeps
        // the natural width of ten and clips the rest.
        assert_eq!(whole(width(24)), whole(width(10)));
        assert_eq!(whole(width(60)), whole(width(10)));
        assert_eq!((whole(NODE), whole(mark(false)), whole(mark(true))), (20, 20, 8));
        assert_eq!(whole(STASH_MARK), 15);
        // Every row is laid out at the full pitch whatever the lane count.
        assert!((geometry(false, false).pitch - PITCH).abs() < f32::EPSILON);
    }

    #[test]
    fn rows_give_way_in_order_until_the_summary_has_its_room() {
        use super::{RowFit, row_fit};
        let fit = |w: f32| row_fit(Some(w), 160.0, 208.0, true);
        let summary = |w: f32, f: RowFit| {
            w - 12.0
                - f.refs
                - f.graph
                - [(f.author, 40.0), (f.date, 92.0), (f.id, 96.0)].iter().map(|&(on, n)| if on { n } else { 0.0 }).sum::<f32>()
        };
        // open-webui (docs/design/history-rows.md §2.4).
        let table = [
            (1140.0, true, 160.0, true, true, 208.0, 532.0),
            (820.0, false, 160.0, true, true, 208.0, 304.0),
            (660.0, false, 160.0, false, true, 208.0, 240.0),
            (500.0, false, 72.0, false, false, 176.0, 240.0),
            (400.0, false, 72.0, false, false, 96.0, 220.0),
        ];
        for (w, date, refs, id, author, graph, room) in table {
            let f = fit(w);
            assert_eq!(f, RowFit { refs, graph, author, date, id, mark: row_fit::MARK_W }, "at {w}");
            assert!((summary(w, f) - room).abs() < 0.01, "at {w}: {}", summary(w, f));
        }
        // Not measured: every column.
        assert_eq!(
            row_fit(None, 160.0, 208.0, true),
            RowFit { refs: 160.0, graph: 208.0, author: true, date: true, id: true, mark: row_fit::MARK_W }
        );
        // No refs reserve nothing, and a narrow listing keeps its width.
        assert_eq!(row_fit(Some(400.0), 0.0, 32.0, true).refs, 0.0);
        assert_eq!(row_fit(Some(300.0), 50.0, 32.0, true).refs, 50.0);
        assert_eq!(row_fit(Some(300.0), 50.0, 32.0, true).graph, 32.0);
        // The fixture of tests/history_refs.rs at 1100 × 800.
        // The id goes before the refs shrink: a chip keeps its name.
        let f = row_fit(Some(400.0), 145.0, 32.0, true);
        assert_eq!(f, RowFit { refs: 76.0, graph: 32.0, author: true, date: false, id: false, mark: row_fit::MARK_W });
        // Widening replays the steps in reverse: nothing shrinks or hides
        // as the width grows.
        let mut last = fit(200.0);
        for w in (200..1400).map(|w| w as f32) {
            let f = fit(w);
            assert!(f.refs >= last.refs && f.graph >= last.graph, "at {w}");
            assert!((f.date || !last.date) && (f.id || !last.id) && (f.author || !last.author), "at {w}");
            last = f;
        }
    }

    #[test]
    fn the_id_reserves_its_mark_only_on_github() {
        use super::row_fit;
        use super::row_fit as rf;
        let on = row_fit(Some(1140.0), 160.0, 208.0, true);
        let off = row_fit(Some(1140.0), 160.0, 208.0, false);
        assert_eq!(on.id_w(), rf::ID_W + rf::MARK_W);
        assert_eq!(off.id_w(), rf::ID_W);
        // Without the mark the id gives up its slot, and a narrower
        // listing keeps its id where the mark would have dropped it.
        // At 750 (after the date): the id drops with the mark (a summary of
        // 222 with it), and stays without it (a summary of 254).
        let at = |mark| row_fit(Some(750.0), 160.0, 208.0, mark);
        assert!(!at(true).id && at(false).id);
    }
}
