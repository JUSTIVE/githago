//! What the user set in Settings, and the file it is kept in
//! (`~/Library/Application Support/githago/settings.json`, beside the
//! workspace file and separate from it). Plain Rust: the reactive side is
//! `prefs.rs`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::diff_options::DiffOptions;
use crate::git::PullStrategy;
use crate::ui::theme::Accent;

/// Light, dark, or whatever macOS shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    /// In the order Settings shows them.
    pub const ALL: [Appearance; 3] = [Appearance::Light, Appearance::Dark, Appearance::System];

    pub fn name(self) -> &'static str {
        match self {
            Appearance::System => "System",
            Appearance::Light => "Light",
            Appearance::Dark => "Dark",
        }
    }
}

/// How the changed files are listed (the Changes pane's Path / Tree, a
/// commit's CHANGED FILES).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileView {
    /// One row per file, its full path.
    #[default]
    Path,
    /// A folder tree.
    Tree,
}

/// How the author column in the commit history is displayed (3 levels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorDisplay {
    /// Round color avatar badge only.
    #[default]
    Avatar,
    /// Single first character of the author's name only.
    Initial,
    /// Round color avatar badge followed by the first character.
    AvatarAndInitial,
}

impl AuthorDisplay {
    pub const ALL: [AuthorDisplay; 3] = [AuthorDisplay::Avatar, AuthorDisplay::Initial, AuthorDisplay::AvatarAndInitial];

    pub fn name(self) -> &'static str {
        match self {
            AuthorDisplay::Avatar => "Avatar",
            AuthorDisplay::Initial => "First letter",
            AuthorDisplay::AvatarAndInitial => "Avatar + letter",
        }
    }

    /// Default width of the author column for this display mode.
    pub fn default_width(self) -> f32 {
        match self {
            AuthorDisplay::Avatar | AuthorDisplay::Initial => 32.0,
            AuthorDisplay::AvatarAndInitial => 52.0,
        }
    }
}

/// How much of a file the file view's History lens shows
/// (docs/design/file-display.md): the changed lines and their context, the
/// whole file with the commit's changes marked, or the file as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileDisplay {
    /// The diff: changed lines and their context.
    #[default]
    Diff,
    /// The whole file, the commit's added and removed lines marked.
    Full,
    /// The file's text at the commit, no change marks.
    File,
}

impl FileDisplay {
    /// In the order the segments list them.
    pub const ALL: [FileDisplay; 3] = [FileDisplay::Diff, FileDisplay::Full, FileDisplay::File];

    /// The segment's word.
    pub fn name(self) -> &'static str {
        match self {
            FileDisplay::Diff => "Diff",
            FileDisplay::Full => "Full",
            FileDisplay::File => "File",
        }
    }

    /// The [⋯] menu item's words.
    pub fn menu_name(self) -> &'static str {
        match self {
            FileDisplay::Diff => "Diff",
            FileDisplay::Full => "Full File",
            FileDisplay::File => "File",
        }
    }
}

/// A settings file's `file_display`: Diff for a value this build does not
/// know.
fn file_display_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<FileDisplay, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// What a colour in the commit graph follows (docs/design/graph-colors.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphColors {
    /// The lane a commit sits in.
    #[default]
    Depth,
    /// The branch a commit belongs to.
    Branch,
    /// The person who wrote it.
    Author,
}

impl GraphColors {
    pub const ALL: [GraphColors; 3] = [GraphColors::Depth, GraphColors::Branch, GraphColors::Author];

    pub fn name(self) -> &'static str {
        match self {
            GraphColors::Depth => "Depth",
            GraphColors::Branch => "Branch",
            GraphColors::Author => "Author",
        }
    }

    /// The segment's accessible name.
    pub fn hint(self) -> &'static str {
        match self {
            GraphColors::Depth => "Color by lane depth",
            GraphColors::Branch => "Color by branch",
            GraphColors::Author => "Color by author",
        }
    }
}

/// User-adjusted column widths for the history table.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HistoryColumns {
    /// Fixed width of the refs (branches/tags) column.
    pub refs: f32,
    /// Optional user-pinned width of the graph column (`None`: auto from lanes).
    pub graph: Option<f32>,
    /// Optional user-pinned width of the author column (`None`: mode default).
    pub author: Option<f32>,
    /// Width of the date column.
    pub date: f32,
    /// Width of the commit id column (excluding the GitHub check mark).
    pub id: f32,
}

impl Default for HistoryColumns {
    fn default() -> Self {
        Self { refs: history_cols::REFS_DEFAULT, graph: None, author: None, date: history_cols::DATE_DEFAULT, id: history_cols::ID_DEFAULT }
    }
}

pub mod history_cols {
    pub const REFS_DEFAULT: f32 = 148.0;
    pub const REFS_MIN: f32 = 64.0;
    pub const REFS_MAX: f32 = 360.0;

    pub const GRAPH_MIN: f32 = 64.0;
    /// Wide enough to bring the node of the last lane (`graph::MAX_LANES`)
    /// into view: inset + lanes x pitch + tail + bar (1960 before 0.1.53).
    pub const GRAPH_MAX: f32 = 1448.0;

    pub const AUTHOR_MIN: f32 = 28.0;
    pub const AUTHOR_MAX: f32 = 160.0;

    pub const DATE_DEFAULT: f32 = 84.0;
    pub const DATE_MIN: f32 = 64.0;
    pub const DATE_MAX: f32 = 160.0;

    pub const ID_DEFAULT: f32 = 68.0;
    pub const ID_MIN: f32 = 54.0;
    pub const ID_MAX: f32 = 140.0;

    pub fn clamp(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
        if v.is_finite() { v.clamp(min, max) } else { fallback }
    }
}

/// A page of Settings, in the list on its leading side. More pages go
/// into `ALL`; the list and the keys follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Appearance,
    Repositories,
    Git,
    GitHub,
    Shortcuts,
}

impl Page {
    /// In the order the list shows them.
    pub const ALL: [Page; 5] = [Page::Appearance, Page::Repositories, Page::Git, Page::GitHub, Page::Shortcuts];

    /// The page's name in the list, and its title.
    pub fn title(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance",
            Page::Repositories => "Repositories",
            Page::Git => "Git",
            Page::GitHub => "GitHub",
            Page::Shortcuts => "Shortcuts",
        }
    }

    /// Where in `ALL` it is.
    pub fn index(self) -> usize {
        Page::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// How often the shown repository is fetched in the background, in
/// minutes: Off, or one of these.
pub const AUTO_FETCH_MINUTES: [Option<u32>; 4] = [None, Some(5), Some(15), Some(30)];

/// Every value Settings keeps. Each field has a default, and unknown
/// fields are ignored, so newer and older builds share one file.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
// A flat file of independent toggles, one per Settings switch.
#[allow(clippy::struct_excessive_bools)]
pub struct Settings {
    pub appearance: Appearance,
    /// Each repository's accent, by the path its tab keeps (`store.dir`); a
    /// repository with no entry is on Auto (its name's colour). An entry
    /// of a hue this build does not know is dropped on load. A custom
    /// colour is saved as `"#rrggbb"`, beside the hues' keys. A file's old
    /// global `accent` is ignored, and not written back
    /// (docs/design/repo-accent-and-sidebar-width.md §3.6).
    #[serde(deserialize_with = "repo_accents_or_default")]
    pub repo_accents: BTreeMap<String, Accent>,
    /// Each repository's highlighted authors, by the path its tab keeps
    /// (`store.dir`): their e-mails, lower case
    /// (docs/design/author-highlight.md §4). A repository with none picked
    /// has no entry; a value that is not a list of strings is dropped.
    #[serde(deserialize_with = "repo_authors_or_default")]
    pub repo_authors: BTreeMap<String, Vec<String>>,
    /// The sidebar's width in points at 100 %, set by dragging its trailing
    /// edge: [`sidebar::MIN`] to [`sidebar::MAX`]. One for every
    /// repository.
    #[serde(deserialize_with = "sidebar_width_or_default")]
    pub sidebar_width: f32,
    /// Whether the tabs open at the last quit come back at launch.
    pub reopen_at_launch: bool,
    pub pull: PullStrategy,
    /// `None` is Off; else 5, 15 or 30.
    pub auto_fetch_minutes: Option<u32>,
    /// The right pane's width in points (the changes, a commit's details,
    /// the stash pane, a file's history), set by dragging its leading
    /// edge: [`side_pane::MIN`] to [`side_pane::MAX`].
    pub side_pane_width: f32,
    /// The diff viewer's layout, whitespace and context (D1, D3), chosen
    /// in its header.
    pub diff: DiffOptions,
    /// The repository rail is folded to its tabs' marks (View ▸ Collapse
    /// Repositories, the rail's chevron).
    pub rail_collapsed: bool,
    /// Path or Tree, chosen in the Changes pane's header.
    pub file_view: FileView,
    /// How the author column in the commit history is displayed.
    pub author_display: AuthorDisplay,
    /// What the commit graph's colors follow. An unknown value reads as Depth.
    #[serde(deserialize_with = "graph_colors_or_default")]
    pub graph_colors: GraphColors,
    /// User-resizable history column widths.
    pub history_columns: HistoryColumns,
    /// Each stash on the stash list is a row of the history, off the
    /// commit it was made on (docs/design/stash-graph.md).
    pub history_stashes: bool,
    /// Other worktrees' uncommitted changes are rows of the history, off
    /// the commit each worktree is on (docs/design/worktree-wip.md).
    pub history_worktrees: bool,
    /// A Markdown file in the file view's Blame shows its blame (Source)
    /// rather than the document rendered (docs/design/markdown-rendering.md
    /// §4). Off by default: Rendered.
    pub markdown_source: bool,
    /// What the file view's History lens shows of the file: Diff, Full or
    /// File (docs/design/file-display.md). An unknown value reads as Diff.
    #[serde(deserialize_with = "file_display_or_default")]
    pub file_display: FileDisplay,
    /// The window's zoom (View ▸ Zoom In, ⌘=; docs/design/ui-zoom.md): one
    /// of [`crate::ui::theme::zoom::STEPS`], 1.0 for 100 %. A value that
    /// is not a number reads as 100 %, any other as the nearest step.
    #[serde(deserialize_with = "zoom_or_default")]
    pub zoom: f32,
}

/// A settings file's `graph_colors`: Depth for a value Settings does not know.
fn graph_colors_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<GraphColors, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// A settings file's `repo_accents`: the entries whose accent is known,
/// so one hue from a newer build reads as Auto and never breaks the file.
fn repo_accents_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Accent>, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
    let Some(map) = value.as_object() else { return Ok(BTreeMap::new()) };
    Ok(map.iter().filter_map(|(k, v)| serde_json::from_value::<Accent>(v.clone()).ok().map(|a| (k.clone(), a))).collect())
}

/// A settings file's `repo_authors`: the entries that are lists of
/// strings, so one bad entry never breaks the file.
fn repo_authors_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Vec<String>>, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
    let Some(map) = value.as_object() else { return Ok(BTreeMap::new()) };
    Ok(map.iter().filter_map(|(k, v)| serde_json::from_value::<Vec<String>>(v.clone()).ok().map(|a| (k.clone(), a))).collect())
}

/// A settings file's `sidebar_width`: the default for anything that is not
/// a number.
fn sidebar_width_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
    Ok(value.as_f64().map_or(sidebar::DEFAULT, |n| n as f32))
}

/// A settings file's `zoom`: the nearest step of a number, 100 % for
/// anything else (a string, null), so one bad value never makes the whole
/// file broken.
fn zoom_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
    Ok(crate::ui::theme::zoom::snap(value.as_f64().map_or(crate::ui::theme::zoom::DEFAULT, |n| n as f32)))
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            repo_accents: BTreeMap::new(),
            repo_authors: BTreeMap::new(),
            sidebar_width: sidebar::DEFAULT,
            reopen_at_launch: true,
            pull: PullStrategy::FastForward,
            auto_fetch_minutes: None,
            side_pane_width: side_pane::DEFAULT,
            diff: DiffOptions::default(),
            rail_collapsed: false,
            file_view: FileView::Path,
            author_display: AuthorDisplay::default(),
            graph_colors: GraphColors::default(),
            history_columns: HistoryColumns::default(),
            history_stashes: true,
            history_worktrees: true,
            markdown_source: false,
            file_display: FileDisplay::Diff,
            zoom: crate::ui::theme::zoom::DEFAULT,
        }
    }
}

/// The sidebar's width, set by dragging the edge on its trailing side
/// (docs/design/repo-accent-and-sidebar-width.md §2.2). In points at 100 %.
pub mod sidebar {
    use super::side_pane;

    /// Its width at first, and after a double-click on the edge
    /// (`ui::theme::SIDEBAR_W`).
    pub const DEFAULT: f32 = crate::ui::theme::SIDEBAR_W;
    /// Never narrower: the Filter field, "LOCAL 337" and a row with an
    /// 8-character name and its meta.
    pub const MIN: f32 = 180.0;
    /// Never wider.
    pub const MAX: f32 = 400.0;
    /// ← / → on the edge; with ⌥, [`STEP_LARGE`].
    pub const STEP: f32 = 16.0;
    pub const STEP_LARGE: f32 = 64.0;

    /// The width shown for a saved `w` when the panes row is `row` points
    /// wide at 100 % (`None`: not measured yet): `w` held between [`MIN`]
    /// and [`MAX`], and no wider than leaves the side pane and the history
    /// their least (never under [`MIN`]). A `w` that is not a number is
    /// [`DEFAULT`].
    pub fn clamp(w: f32, row: Option<f32>) -> f32 {
        let w = if w.is_finite() { w } else { DEFAULT };
        let cap = row.filter(|r| r.is_finite()).map_or(MAX, |r| (r - side_pane::MIN - side_pane::HISTORY_MIN).clamp(MIN, MAX));
        w.clamp(MIN, cap)
    }
}

/// The right pane's width, set by the divider on its leading edge.
pub mod side_pane {
    /// Its width at first, and after a double-click on the divider.
    pub const DEFAULT: f32 = 360.0;
    /// Never narrower.
    pub const MIN: f32 = 280.0;
    /// Never wider, however wide the window.
    pub const MAX: f32 = 720.0;
    /// The history keeps at least this much beside it.
    pub const HISTORY_MIN: f32 = 420.0;
    /// ← / → on the divider; with ⌥, [`STEP_LARGE`].
    pub const STEP: f32 = 16.0;
    pub const STEP_LARGE: f32 = 64.0;

    /// The pane's floor in a window too narrow for [`MIN`] and
    /// [`HISTORY_MIN`] together: what its header needs with the title
    /// truncated and the Path / Tree segments as glyphs (the Discard button
    /// stays inside the pane).
    pub const FLOOR: f32 = 200.0;

    /// The widest it may be when the history and the pane share `room`
    /// points (`None`: not measured yet): what leaves the history
    /// [`HISTORY_MIN`], at most [`MAX`]. Where the room holds [`MIN`] and
    /// [`HISTORY_MIN`] both, never under [`MIN`]; where it cannot, the pane
    /// gives way to the history and takes only [`MIN`]'s share of the room
    /// ([`MIN`] / ([`MIN`] + [`HISTORY_MIN`])), never under [`FLOOR`], so
    /// the history keeps the larger part and can drop its columns in order.
    pub fn max(room: Option<f32>) -> f32 {
        match room.filter(|r| r.is_finite()) {
            None => MAX,
            Some(r) if r >= MIN + HISTORY_MIN => (r - HISTORY_MIN).min(MAX),
            Some(r) => (r * MIN / (MIN + HISTORY_MIN)).max(FLOOR),
        }
    }

    /// The narrowest it may be for `room`: [`MIN`], or less where
    /// [`max`] is.
    pub fn min(room: Option<f32>) -> f32 {
        MIN.min(max(room))
    }

    /// The Commit pane's bounds while the file view is open, when it and
    /// the diff share `room` points (the window less the rail, the sidebar
    /// and the FILE HISTORY column; `None`: not measured yet): the pane may
    /// narrow down to [`FLOOR`] to keep the diff at `diff_min`, and is not
    /// shown (`None`) when even [`FLOOR`] would leave the diff under it.
    pub fn file_range(room: Option<f32>, diff_min: f32) -> Option<(f32, f32)> {
        match room.filter(|r| r.is_finite()) {
            None => Some((FLOOR, MAX)),
            Some(r) if r - diff_min >= FLOOR => Some((FLOOR, (r - diff_min).min(MAX))),
            Some(_) => None,
        }
    }

    /// `width` held between [`min`] and [`max`]`(room)`; a width that is
    /// not a number is [`DEFAULT`].
    pub fn clamp(width: f32, room: Option<f32>) -> f32 {
        let width = if width.is_finite() { width } else { DEFAULT };
        width.clamp(min(room), max(room))
    }
}

/// Why the file is not what is in memory, for the line under Settings'
/// title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// It could not be read; it was kept as `settings.json.bak`.
    Broken,
    /// The last change could not be written.
    SaveFailed(String),
}

impl Note {
    pub fn message(&self) -> String {
        match self {
            Note::Broken => {
                "Your settings file couldn't be read, so defaults are in use. The old file is saved as settings.json.bak.".to_owned()
            }
            Note::SaveFailed(reason) => format!("Couldn't save settings: {reason}."),
        }
    }
}

impl Settings {
    /// The settings in `file`: the defaults when there is none; when it
    /// cannot be read, the defaults and [`Note::Broken`], with the file
    /// moved to `settings.json.bak` (replacing an older one) so nothing is
    /// lost.
    pub fn load(file: &Path) -> (Self, Option<Note>) {
        let Ok(text) = std::fs::read_to_string(file) else { return (Self::default(), None) };
        if let Ok(settings) = serde_json::from_str::<Self>(&text) {
            (settings.checked(), None)
        } else {
            let _ = std::fs::rename(file, backup(file));
            (Self::default(), Some(Note::Broken))
        }
    }

    /// Writes the whole file: a temporary file first, renamed over the old
    /// one, so a crash never leaves half a file.
    pub fn save(&self, file: &Path) -> Result<(), String> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let temp = file.with_extension("json.tmp");
        crate::workspace::write_synced(&temp, json.as_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&temp, file).map_err(|e| e.to_string())
    }

    /// An interval Settings does not offer is Off; a pane width out of
    /// range is held in it.
    fn checked(mut self) -> Self {
        if !AUTO_FETCH_MINUTES.contains(&self.auto_fetch_minutes) {
            self.auto_fetch_minutes = None;
        }
        self.side_pane_width = side_pane::clamp(self.side_pane_width, None);
        self.sidebar_width = sidebar::clamp(self.sidebar_width, None);
        self.zoom = crate::ui::theme::zoom::snap(self.zoom);
        self.history_columns.refs =
            history_cols::clamp(self.history_columns.refs, history_cols::REFS_MIN, history_cols::REFS_MAX, history_cols::REFS_DEFAULT);
        self.history_columns.graph = self
            .history_columns
            .graph
            .map(|w| history_cols::clamp(w, history_cols::GRAPH_MIN, history_cols::GRAPH_MAX, history_cols::GRAPH_MIN));
        self.history_columns.author = self
            .history_columns
            .author
            .map(|w| history_cols::clamp(w, history_cols::AUTHOR_MIN, history_cols::AUTHOR_MAX, self.author_display.default_width()));
        self.history_columns.date =
            history_cols::clamp(self.history_columns.date, history_cols::DATE_MIN, history_cols::DATE_MAX, history_cols::DATE_DEFAULT);
        self.history_columns.id =
            history_cols::clamp(self.history_columns.id, history_cols::ID_MIN, history_cols::ID_MAX, history_cols::ID_DEFAULT);
        self
    }

    pub fn auto_fetch_interval(&self) -> Option<Duration> {
        self.auto_fetch_minutes.map(|m| Duration::from_secs(u64::from(m) * 60))
    }
}

/// `settings.json.bak` beside `file`.
pub fn backup(file: &Path) -> PathBuf {
    file.with_extension("json.bak")
}

/// The settings file in the user's Application Support folder.
pub fn default_file() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support/githago/settings.json"))
}

/// Where this run keeps its settings: `given` (a test's temporary file)
/// if any; else nowhere (in memory) for a throwaway run
/// (`GITHAGO_EPHEMERAL`) or a test's (`open_repository`); else
/// `default`.
pub fn file_for(given: Option<PathBuf>, ephemeral: bool, testing: bool, default: Option<PathBuf>) -> Option<PathBuf> {
    if given.is_some() {
        return given;
    }
    if ephemeral || testing { None } else { default }
}

/// Whether the background fetch of a repository last fetched (or opened)
/// at `since` is due at `now`, fetching every `every` (`None`: Off).
pub fn fetch_due(every: Option<Duration>, since: Instant, now: Instant) -> bool {
    every.is_some_and(|every| now.saturating_duration_since(since) >= every)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("githago-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn pages_start_at_appearance_and_know_their_place() {
        assert_eq!(Page::default(), Page::Appearance);
        for (i, p) in Page::ALL.into_iter().enumerate() {
            assert_eq!(p.index(), i);
        }
    }

    #[test]
    fn settings_round_trip_and_a_missing_file_is_the_defaults() {
        let file = temp("round");
        assert_eq!(Settings::load(&file), (Settings::default(), None));
        let settings = Settings {
            appearance: Appearance::Dark,
            repo_accents: BTreeMap::from([
                ("/work/alpha".to_owned(), Accent::Teal),
                ("/work/beta".to_owned(), Accent::Custom([0xe0, 0x59, 0x2a])),
            ]),
            repo_authors: BTreeMap::from([("/work/alpha".to_owned(), vec!["ann@example.com".to_owned()])]),
            sidebar_width: 300.0,
            reopen_at_launch: false,
            pull: PullStrategy::Rebase,
            auto_fetch_minutes: Some(15),
            side_pane_width: 512.0,
            diff: DiffOptions {
                layout: crate::diff_options::Layout::Split,
                whitespace: crate::diff_options::Whitespace::All,
                context: crate::diff_options::Context::Ten,
            },
            rail_collapsed: true,
            file_view: FileView::Tree,
            author_display: AuthorDisplay::AvatarAndInitial,
            graph_colors: GraphColors::Author,
            history_columns: HistoryColumns::default(),
            history_stashes: false,
            history_worktrees: false,
            markdown_source: true,
            file_display: FileDisplay::File,
            zoom: 1.25,
        };
        settings.save(&file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(r#""rail_collapsed": true"#), "{text}");
        assert!(text.contains(r#""layout": "split""#) && text.contains(r#""whitespace": "all""#), "{text}");
        assert!(text.contains(r#""pull": "rebase""#), "{text}");
        assert!(text.contains(r#""repo_accents": {"#) && text.contains(r#""/work/alpha": "teal""#), "{text}");
        assert!(text.contains(r##""/work/beta": "#e0592a""##), "a custom colour saves as #rrggbb: {text}");
        assert!(text.contains(r#""sidebar_width": 300.0"#), "{text}");
        assert!(text.contains(r#""appearance": "dark""#), "{text}");
        assert!(text.contains(r#""side_pane_width": 512.0"#), "{text}");
        assert!(text.contains(r#""zoom": 1.25"#), "{text}");
        assert!(text.contains(r#""graph_colors": "author""#), "{text}");
        assert!(text.contains(r#""file_display": "file""#), "{text}");
        assert_eq!(Settings::load(&file), (settings, None));
        assert!(!file.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let file = temp("unknown");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"pull":"merge","future_setting":[1,2],"auto_fetch_minutes":7}"#).unwrap();
        let (settings, note) = Settings::load(&file);
        assert_eq!(note, None);
        assert_eq!(settings.pull, PullStrategy::Merge);
        assert!(settings.reopen_at_launch, "a missing field is its default");
        assert_eq!(settings.auto_fetch_minutes, None, "an interval Settings does not offer is Off");
        assert_eq!(settings.side_pane_width, side_pane::DEFAULT, "a missing width is the default");
        assert_eq!(settings.file_view, FileView::Path, "a missing file view is Path");
        assert_eq!(settings.graph_colors, GraphColors::Depth, "a missing graph color rule is Depth");
        std::fs::write(&file, r#"{"graph_colors":"rainbow"}"#).unwrap();
        assert_eq!(Settings::load(&file), (Settings::default(), None), "an unknown rule is Depth");
        std::fs::write(&file, r#"{"graph_colors":"branch"}"#).unwrap();
        assert_eq!(Settings::load(&file).0.graph_colors, GraphColors::Branch);
        std::fs::write(&file, r#"{"pull":"merge","future_setting":[1,2],"auto_fetch_minutes":7}"#).unwrap();
        assert!(settings.history_stashes, "stashes show in the history unless turned off");
        assert!(settings.history_worktrees, "worktree changes show in the history unless turned off");
        assert!((settings.zoom - 1.0).abs() < f32::EPSILON, "an old file without a zoom opens at 100 %");
        // A zoom off the steps is the nearest step; one that is no number
        // is 100 %, and never breaks the file.
        for (written, read) in [("1.25", 1.25), ("1.17", 1.1), ("7", 1.5), ("0.1", 0.67), (r#""big""#, 1.0), ("null", 1.0)] {
            std::fs::write(&file, format!(r#"{{"zoom":{written}}}"#)).unwrap();
            assert_eq!(Settings::load(&file), (Settings { zoom: read, ..Settings::default() }, None), "{written}");
        }
        for (written, read) in [("100", side_pane::MIN), ("5000", side_pane::MAX), ("-3.5", side_pane::MIN), ("400.5", 400.5)] {
            std::fs::write(&file, format!(r#"{{"side_pane_width":{written}}}"#)).unwrap();
            assert_eq!(Settings::load(&file).0.side_pane_width, read, "{written}");
        }
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn an_unknown_hue_or_a_broken_colour_reads_as_auto_and_the_rest_of_the_file_is_kept() {
        let file = temp("hues");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            r##"{"pull":"rebase","repo_accents":{"/a":"teal","/b":"chartreuse","/c":7,"/d":"graphite","/e":"#E0592A","/f":"#e0592","/g":"#zzzzzz"}}"##,
        )
        .unwrap();
        let (settings, note) = Settings::load(&file);
        assert_eq!(note, None, "one bad value never breaks the file");
        assert_eq!(settings.pull, PullStrategy::Rebase);
        assert_eq!(
            settings.repo_accents,
            BTreeMap::from([
                ("/a".to_owned(), Accent::Teal),
                ("/d".to_owned(), Accent::Graphite),
                ("/e".to_owned(), Accent::Custom([0xe0, 0x59, 0x2a])),
            ]),
            "hue keys as before, a colour as #rrggbb in either case; a broken colour reads as Auto"
        );
        std::fs::write(&file, r#"{"repo_accents":["teal"]}"#).unwrap();
        assert_eq!(Settings::load(&file), (Settings::default(), None), "not a map: every repository on Auto");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn a_bad_repo_authors_entry_is_dropped_alone() {
        let file = temp("bad-authors");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"pull":"rebase","repo_authors":{"/a":["ann@e","bo@e"],"/b":"ann@e","/c":[1,2]}}"#).unwrap();
        let (settings, note) = Settings::load(&file);
        assert_eq!(note, None);
        assert_eq!(settings.pull, PullStrategy::Rebase);
        assert_eq!(settings.repo_authors, BTreeMap::from([("/a".to_owned(), vec!["ann@e".to_owned(), "bo@e".to_owned()])]));
        std::fs::write(&file, r#"{"repo_authors":["ann@e"]}"#).unwrap();
        assert!(Settings::load(&file).0.repo_authors.is_empty());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn the_old_global_accent_is_ignored_and_not_written_back() {
        let file = temp("old-accent");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"accent":"pink","pull":"merge"}"#).unwrap();
        let (settings, note) = Settings::load(&file);
        assert_eq!(note, None);
        assert!(settings.repo_accents.is_empty(), "every repository is on Auto");
        settings.save(&file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains(r#""accent""#), "{text}");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    #[allow(clippy::float_cmp)] // steps and limits are exact constants
    fn the_sidebar_width_defaults_is_clamped_and_a_non_number_is_236() {
        let file = temp("sidebar");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        assert_eq!(Settings::default().sidebar_width, sidebar::DEFAULT);
        for (written, read) in
            [("100", sidebar::MIN), ("5000", sidebar::MAX), ("-3.5", sidebar::MIN), ("301.5", 301.5), (r#""wide""#, 236.0), ("null", 236.0)]
        {
            std::fs::write(&file, format!(r#"{{"sidebar_width":{written}}}"#)).unwrap();
            assert_eq!(Settings::load(&file).0.sidebar_width, read, "{written}");
        }
        std::fs::write(&file, "{}").unwrap();
        assert_eq!(Settings::load(&file).0.sidebar_width, sidebar::DEFAULT, "a missing width is the default");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    #[allow(clippy::float_cmp)] // steps and limits are exact constants
    fn the_sidebar_gives_way_to_a_narrow_window() {
        use sidebar::{DEFAULT, MAX, MIN, clamp};
        // 1440 wide, less the 184 rail at 100 %: room for the widest.
        assert_eq!(clamp(MAX, Some(1256.0)), MAX);
        assert_eq!(clamp(DEFAULT, Some(1256.0)), DEFAULT);
        // 900 wide: the side pane and the history keep their least.
        assert_eq!(clamp(MAX, Some(716.0)), MIN);
        assert_eq!(clamp(DEFAULT, Some(716.0)), MIN);
        // In between it takes what is left.
        assert_eq!(clamp(MAX, Some(900.0)), 200.0);
        assert_eq!(clamp(100.0, None), MIN);
        assert_eq!(clamp(900.0, None), MAX);
        assert_eq!(clamp(f32::NAN, None), DEFAULT);
        assert_eq!(clamp(f32::INFINITY, Some(1256.0)), DEFAULT);
    }

    #[test]
    fn a_broken_file_falls_back_to_the_defaults_and_is_kept() {
        let file = temp("broken");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "{ not json").unwrap();
        let (settings, note) = Settings::load(&file);
        assert_eq!(settings, Settings::default());
        assert_eq!(note, Some(Note::Broken));
        assert_eq!(std::fs::read_to_string(backup(&file)).unwrap(), "{ not json");
        assert!(!file.exists());
        // A second broken file replaces the older copy.
        std::fs::write(&file, "[]]").unwrap();
        assert_eq!(Settings::load(&file).1, Some(Note::Broken));
        assert_eq!(std::fs::read_to_string(backup(&file)).unwrap(), "[]]");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn throwaway_and_test_runs_keep_settings_in_memory() {
        let default = Some(PathBuf::from("/home/settings.json"));
        assert_eq!(file_for(None, true, false, default.clone()), None, "GITHAGO_EPHEMERAL writes nothing");
        assert_eq!(file_for(None, false, true, default.clone()), None, "open_repository's tests write nothing");
        assert_eq!(file_for(None, false, false, default.clone()), default);
        let given = Some(PathBuf::from("/tmp/x/settings.json"));
        assert_eq!(file_for(given.clone(), true, true, default), given, "a test's own file wins");
    }

    #[test]
    fn the_side_pane_leaves_the_history_its_room() {
        use side_pane::{DEFAULT, HISTORY_MIN, MAX, MIN, clamp, max};
        assert_eq!(max(None), MAX, "unmeasured, only the cap");
        assert_eq!(max(Some(1020.0)), 600.0, "the history keeps 420");
        assert_eq!(max(Some(2000.0)), MAX, "never more than 720");
        assert_eq!(max(Some(MIN + HISTORY_MIN)), MIN, "just room for both");
        assert_eq!(clamp(100.0, Some(1020.0)), MIN);
        assert_eq!(clamp(900.0, Some(1020.0)), 600.0);
        assert_eq!(clamp(450.0, Some(1020.0)), 450.0);
        assert_eq!(clamp(f32::NAN, None), DEFAULT);
        assert_eq!(clamp(f32::INFINITY, None), DEFAULT);
    }

    #[test]
    fn the_commit_pane_narrows_then_hides_to_keep_the_file_views_diff() {
        use side_pane::{FLOOR, MAX, file_range};
        // 1920 x 1080: 1244 shared; the diff keeps 480, the pane may be 720.
        assert_eq!(file_range(Some(1244.0), 480.0), Some((FLOOR, MAX)));
        // 1440 x 900: 764 shared, so at most 284.
        assert_eq!(file_range(Some(764.0), 480.0), Some((FLOOR, 284.0)));
        // 1280 x 800: 604 shared, 124 would be left: not shown.
        assert_eq!(file_range(Some(604.0), 480.0), None);
        assert_eq!(file_range(Some(480.0 + FLOOR), 480.0), Some((FLOOR, FLOOR)));
        assert_eq!(file_range(None, 480.0), Some((FLOOR, MAX)));
    }

    #[test]
    fn a_narrow_room_makes_the_pane_give_way_to_the_history() {
        use side_pane::{DEFAULT, FLOOR, HISTORY_MIN, MIN, clamp, max, min};
        for width in [200.0_f32, 300.0, 313.0, 400.0, 497.0, 600.0, 699.0] {
            let room = Some(width);
            let pane = clamp(DEFAULT, room);
            assert!(pane <= max(room) && pane >= min(room));
            let history = width - pane;
            assert!(pane >= FLOOR.min(width), "the pane keeps its floor at {room:?}");
            if width >= 497.0 {
                assert!(history > pane, "the history keeps the larger part at {room:?}: {history} vs {pane}");
            }
        }
        // A 1100 wide window at 150 %: the room is 497 at 100 %.
        let pane = clamp(DEFAULT, Some(497.0));
        assert!(497.0 - pane >= 290.0, "about 300 left for the history, not 77");
        assert!(pane >= FLOOR, "the pane keeps what its header needs");
        assert!(pane < MIN, "it goes below the minimum to leave the history its room");
        assert!((min(Some(497.0)) - pane).abs() < 1e-3, "the divider's range ends where it stands");
        assert!((max(Some(MIN + HISTORY_MIN)) - MIN).abs() < 1e-3);
        assert!(max(Some(MIN + HISTORY_MIN - 0.01)) <= MIN + 0.01, "no jump at the seam");
        assert!((max(Some(10.0)) - FLOOR).abs() < 1e-3);
    }

    #[test]
    fn a_fetch_is_due_once_the_interval_has_passed() {
        let start = Instant::now();
        let five = Some(Duration::from_secs(300));
        assert!(!fetch_due(None, start, start + Duration::from_secs(10_000)), "Off never fetches");
        assert!(!fetch_due(five, start, start + Duration::from_secs(299)));
        assert!(fetch_due(five, start, start + Duration::from_secs(300)));
        assert!(!fetch_due(five, start + Duration::from_secs(10), start), "a clock behind is not due");
    }
}
