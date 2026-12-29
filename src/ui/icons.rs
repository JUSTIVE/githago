//! Line glyphs on a 24-point grid, stroked 2 wide in `currentColor` so the
//! element's text color tints them.

use nsh_core::{element::ImageSrc, prelude::*};

use super::theme::zpx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // the glyph set: not every glyph has a place yet
pub enum Icon {
    Undo,
    Redo,
    Pull,
    Push,
    Branch,
    Stash,
    Pop,
    Terminal,
    Search,
    ChevronRight,
    ChevronDown,
    /// The search band's previous match (docs/design/search-highlight.md).
    ChevronUp,
    Laptop,
    Cloud,
    /// Fetch: a cloud and an arrow down out of it (Refresh keeps the turning arrows).
    CloudDown,
    Tag,
    Folder,
    Worktree,
    Archive,
    List,
    Tree,
    Plus,
    Minus,
    Pencil,
    Check,
    Commit,
    Filter,
    Clock,
    Settings,
    Back,
    Github,
    PullRequest,
    /// A draft pull request: the head's side dashed, not yet joined.
    PullRequestDraft,
    /// A merged pull request: the head's line curving into the base.
    PullRequestMerged,
    /// A closed pull request: the head's side ends in a cross.
    PullRequestClosed,
    Issue,
    Fetch,
    Close,
    Trash,
    Sort,
    /// The diff's unified layout: one column of lines.
    Unified,
    /// The diff's split layout: two columns.
    Split,
    /// An error: a circle with an exclamation mark.
    Alert,
    /// Copy to the clipboard.
    Copy,
    /// The light appearance (Settings).
    Sun,
    /// The dark appearance (Settings).
    Moon,
    /// Pick a colour off the screen (a custom accent's popover).
    Eyedropper,
    /// A file in conflict: two chevrons meeting (docs/design/everyday-git-2.md).
    Conflict,
    /// More actions in a menu: three dots.
    More,
    /// Open in another app (an editor): a box with an arrow leaving it.
    External,
    /// A check still running: a ring.
    Running,
    /// Options of a view (the diff's whitespace and context): two sliders.
    Options,
    /// The Insights page (the toolbar's toggle beside Search): three bars
    /// of a column chart, no axes.
    Insights,
    /// Settings ▸ Shortcuts (docs/design/shortcuts.md): a key board's
    /// outline, two rows of keys and a space bar, all strokes.
    Keyboard,
}

impl Icon {
    fn paths(self) -> &'static str {
        match self {
            Icon::Undo => r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>"#,
            Icon::Redo => r#"<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>"#,
            Icon::Pull => r#"<path d="M12 3v13"/><path d="m6 11 6 6 6-6"/><path d="M5 21h14"/>"#,
            Icon::Push => r#"<path d="M12 21V8"/><path d="m6 13 6-6 6 6"/><path d="M5 3h14"/>"#,
            Icon::Branch => {
                r#"<circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="7" r="2.2"/><path d="M6 7.2v9.6"/><path d="M18 9.2c0 5-6 4-11 8"/>"#
            }
            Icon::Stash => r#"<path d="M4 13v6h16v-6"/><path d="M12 3v11"/><path d="m8 10 4 4 4-4"/>"#,
            Icon::Pop => r#"<path d="M4 13v6h16v-6"/><path d="M12 14V3"/><path d="m8 7 4-4 4 4"/>"#,
            Icon::Terminal => r#"<path d="m4 7 5 5-5 5"/><path d="M12 19h8"/>"#,
            Icon::Search => r#"<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>"#,
            Icon::ChevronRight => r#"<path d="m9 6 6 6-6 6"/>"#,
            Icon::ChevronDown => r#"<path d="m6 9 6 6 6-6"/>"#,
            Icon::ChevronUp => r#"<path d="m6 15 6-6 6 6"/>"#,
            Icon::Laptop => r#"<rect x="4" y="5" width="16" height="11" rx="1.5"/><path d="M2 19h20"/>"#,
            Icon::Cloud => r#"<path d="M7 18a4.5 4.5 0 0 1-.5-9 6 6 0 0 1 11.4 1.5A4 4 0 0 1 17.5 18z"/>"#,
            Icon::CloudDown => {
                r#"<path d="M7.5 15a4 4 0 0 1-.6-8 6 6 0 0 1 11.3 1.7A3.5 3.5 0 0 1 17.5 15"/><path d="M12 11v10"/><path d="m8.5 17.5 3.5 3.5 3.5-3.5"/>"#
            }
            Icon::Tag => r#"<path d="M3 12V4h8l9.5 9.5-8 8z"/><circle cx="7.5" cy="8.5" r="1.3"/>"#,
            Icon::Folder => r#"<path d="M3 6.5V19h18V8.5h-9l-2-2z"/>"#,
            Icon::Worktree => r#"<path d="M12 21v-9"/><path d="M12 12 7 7"/><path d="m12 14 5-5"/><circle cx="12" cy="5" r="2.2"/>"#,
            Icon::Archive => r#"<rect x="3" y="4" width="18" height="5" rx="1"/><path d="M5 9v11h14V9"/><path d="M10 13h4"/>"#,
            Icon::List => r#"<path d="M9 6h11M9 12h11M9 18h11"/><path d="M4 6h1M4 12h1M4 18h1"/>"#,
            Icon::Tree => r#"<path d="M4 4h6v5H4z"/><path d="M7 9v9h5"/><path d="M7 13h5"/><path d="M14 11h6v4h-6zM14 16h6v4h-6z"/>"#,
            Icon::Close => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
            Icon::Back => r#"<path d="M19 12H5"/><path d="m11 6-6 6 6 6"/>"#,
            Icon::Github => {
                r#"<path d="M9 19c-4 1.3-4-2-6-2.5M15 21v-3.5c0-1 .1-1.4-.5-2 2.8-.3 5.5-1.4 5.5-6a4.6 4.6 0 0 0-1.3-3.2 4.3 4.3 0 0 0-.1-3.2s-1-.3-3.4 1.3a11.6 11.6 0 0 0-6.2 0C6.6 2.8 5.6 3.1 5.6 3.1a4.3 4.3 0 0 0-.1 3.2A4.6 4.6 0 0 0 4.2 9.5c0 4.6 2.7 5.7 5.5 6-.6.6-.6 1.2-.5 2V21"/>"#
            }
            Icon::PullRequest => {
                r#"<circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="19" r="2.2"/><path d="M6 7.2v9.6"/><path d="M18 16.8V9a3 3 0 0 0-3-3h-4"/><path d="m13 3.5-2.5 2.5L13 8.5"/>"#
            }
            Icon::PullRequestDraft => {
                r#"<circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="19" r="2.2"/><path d="M6 7.2v9.6"/><path d="M18 4v1.5M18 9.5v2.5"/>"#
            }
            Icon::PullRequestMerged => {
                r#"<circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="15" r="2.2"/><path d="M6 7.2v9.6"/><path d="M6 7.2c0 4.6 4 7.8 9.8 7.8"/>"#
            }
            Icon::PullRequestClosed => {
                r#"<circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="19" r="2.2"/><path d="M6 7.2v9.6"/><path d="M18 16.8V11"/><path d="m15.5 3.5 5 5M20.5 3.5l-5 5"/>"#
            }
            Icon::Issue => r#"<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="1.5"/>"#,
            Icon::Fetch => {
                r#"<path d="M4 12a8 8 0 0 1 14-5.3L20 9"/><path d="M20 4v5h-5"/><path d="M20 12a8 8 0 0 1-14 5.3L4 15"/><path d="M4 20v-5h5"/>"#
            }
            Icon::Plus => r#"<path d="M12 5v14M5 12h14"/>"#,
            Icon::Minus => r#"<path d="M5 12h14"/>"#,
            Icon::Pencil => r#"<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="m13.5 6.5 4 4"/>"#,
            Icon::Check => r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#,
            Icon::Commit => r#"<circle cx="12" cy="12" r="3.5"/><path d="M3 12h5.5M15.5 12H21"/>"#,
            Icon::Filter => r#"<path d="M4 5h16l-6 7.5V19l-4 1.5v-8z"/>"#,
            Icon::Clock => r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3 2"/>"#,
            Icon::Settings => {
                r#"<circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>"#
            }
            Icon::Trash => r#"<path d="M4 7h16"/><path d="M9 7V4h6v3"/><path d="M6 7l1 13h10l1-13"/>"#,
            Icon::Sort => r#"<path d="M7 4v16"/><path d="m3 16 4 4 4-4"/><path d="M14 6h7M14 11h5M14 16h3"/>"#,
            Icon::Unified => r#"<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M8 9h8M8 12h8M8 15h5"/>"#,
            Icon::Split => {
                r#"<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M12 4v16"/><path d="M7 9h2.5M7 12h2.5M14.5 9H17M14.5 12H17"/>"#
            }
            Icon::Alert => r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5v5.5"/><path d="M12 16.2v.3"/>"#,
            Icon::Sun => {
                r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>"#
            }
            Icon::Moon => r#"<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/>"#,
            Icon::Eyedropper => {
                r#"<path d="m14 7 3 3"/><path d="M4 20l1-3 9-9 2 2-9 9z"/><path d="m13 6 3.5-3.5a2.1 2.1 0 0 1 3 3L16 9"/>"#
            }
            Icon::Conflict => r#"<path d="m4 6 6 6-6 6"/><path d="m20 6-6 6 6 6"/>"#,
            Icon::More => r#"<path d="M5.5 12h.01M12 12h.01M18.5 12h.01" stroke-width="2.6"/>"#,
            Icon::External => {
                r#"<path d="M14 4h6v6"/><path d="M20 4 11 13"/><path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>"#
            }
            Icon::Running => r#"<circle cx="12" cy="12" r="5" stroke-width="2.4"/>"#,
            Icon::Copy => {
                r#"<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5.5A1.5 1.5 0 0 0 14.5 4h-9A1.5 1.5 0 0 0 4 5.5v9A1.5 1.5 0 0 0 5.5 16H8"/>"#
            }
            Icon::Options => r#"<path d="M4 8h9M17 8h3M4 16h3M11 16h9"/><circle cx="15" cy="8" r="2"/><circle cx="9" cy="16" r="2"/>"#,
            Icon::Insights => r#"<path d="M6 20v-7M12 20V5M18 20v-11"/>"#,
            Icon::Keyboard => {
                r#"<rect x="2.5" y="5.5" width="19" height="13" rx="2"/><path d="M6.5 9.5h.01M10 9.5h.01M14 9.5h.01M17.5 9.5h.01M6.5 12.5h.01M10 12.5h.01M14 12.5h.01M17.5 12.5h.01" stroke-width="2.4"/><path d="M8 15.5h8"/>"#
            }
        }
    }

    fn markup(self) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            self.paths()
        )
    }
}

/// `icon` at `size` points, tinted by the surrounding text color.
pub fn icon(icon: Icon, size: f32) -> Svg {
    svg(ImageSrc::svg_markup(&icon.markup())).size(zpx(size)).flex_shrink_0()
}

/// [`icon`] whose glyph follows `glyph` (a reused list cell's).
pub fn icon_bound(glyph: impl Fn() -> Icon + 'static, size: f32) -> Svg {
    let glyph = computed(glyph);
    svg(move || ImageSrc::svg_markup(&glyph.get().markup())).size(zpx(size)).flex_shrink_0()
}
