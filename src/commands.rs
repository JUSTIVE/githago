//! The menu bar as data (docs/design/settings.md, 6.1): every menu, item,
//! shortcut and enabled state, worked out from what the window shows.
//! Plain Rust, so it is tested here; `shell::menu_bar` turns it into the
//! platform's menus and runs the commands.

use crate::git::PullStrategy;
use crate::ui::theme::zoom;

/// A standard item the platform carries out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    About,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Zoom,
    FullScreen,
}

/// What an item of githago's own does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Settings,
    OpenRepository,
    /// File ▸ Open Recent: the `n`th recent repository (from 0).
    OpenRecent(usize),
    /// File ▸ Open Recent ▸ Clear Menu.
    ClearRecent,
    CloseRepository,
    CloseSettings,
    Undo,
    Redo,
    Refresh,
    Fetch,
    Pull,
    Push,
    /// The Push menu's Force push with lease… (A14).
    ForcePush,
    /// The banner's Continue (or Done), Skip commit and Abort… (A11).
    ContinueOp,
    SkipOp,
    AbortOp,
    /// The toolbar's Branch: a new branch at HEAD, checked out.
    NewBranch,
    /// The toolbar's Stash: every change on the stash list.
    StashChanges,
    /// The toolbar's Pop: the newest stash.
    PopStash,
    /// Shows the `n`th tab (from 0).
    ShowTab(usize),
    /// View ▸ Command Palette… (⌘K): opens or closes the palette
    /// (docs/design/finding-things.md, G6).
    Palette,
    /// View ▸ Search History (⌘F): the history's search band.
    SearchHistory,
    /// View ▸ Collapse (or Expand) Repositories (⌃⌘S): the rail folds to
    /// its tabs' marks, or unfolds.
    ToggleRail,
    /// View ▸ Actual Size (⌘0), Zoom In (⌘=, and ⌘+) and Zoom Out (⌘-): the
    /// window's zoom, one step (docs/design/ui-zoom.md).
    ActualSize,
    ZoomIn,
    ZoomOut,
    /// View ▸ File History (⇧⌘H) and Blame (⇧⌘B) of the file in view (A16).
    FileHistory,
    Blame,
    /// View ▸ Insights (⇧⌘I): the repository's commit statistics in the
    /// history's place (docs/design/insights.md).
    Insights,
    GitDocs,
    GhManual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Separator,
    Role(Role),
    Action {
        label: String,
        /// As `nsh/keymap` writes it (`mod+shift+z`).
        shortcut: Option<&'static str>,
        command: Command,
        enabled: bool,
        checked: Option<bool>,
        /// Its shortcut is left to a focused text field.
        not_editing: bool,
    },
    /// A submenu (File ▸ Open Recent).
    Submenu {
        label: String,
        items: Vec<Item>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<Item>,
}

/// The window's zoom (1.0 is 100 %), 100 % by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zoom(pub f32);

impl Default for Zoom {
    fn default() -> Self {
        Self(crate::ui::theme::zoom::DEFAULT)
    }
}

/// What the menus follow.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(clippy::struct_excessive_bools)] // independent facts of the window, not a state machine
pub struct MenuState {
    /// The window's zoom: Zoom In, Zoom Out and Actual Size are dimmed at
    /// their limits.
    pub zoom: Zoom,
    pub settings_shown: bool,
    /// A repository tab is shown (under Settings or not).
    pub repository: bool,
    /// The shown repository runs a git command.
    pub busy: bool,
    /// A dialog of the shown repository is open (Rename branch, Reword,
    /// New branch…): nothing under it acts on the repository.
    pub dialog: bool,
    /// A text field is being edited: Undo and Redo are the field's.
    pub editing: bool,
    /// What githago's Undo and Redo would do ("Undo commit “Fix it”").
    pub undo: Option<String>,
    pub redo: Option<String>,
    /// The tabs' names, and whether each is the one shown.
    pub tabs: Vec<(String, bool)>,
    /// The recent repositories as File ▸ Open Recent lists them, newest
    /// first ([`recent_labels`]).
    pub recent: Vec<String>,
    /// The rail is folded to its tabs' marks.
    pub rail_collapsed: bool,
    pub pull: PullStrategy,
    /// The shown repository's changed files (staged and unstaged).
    pub changes: usize,
    /// The newest stash's message, as its row shows it.
    pub newest_stash: Option<String>,
    /// HEAD's branch has an upstream: Force push can go.
    pub upstream: bool,
    /// An operation in progress (A11).
    pub operation: Option<OpMenu>,
    /// The file the window is about (a single file's diff, the file
    /// view): File History and Blame act on it.
    pub file: Option<FileSubject>,
}

/// The file File History and Blame would show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileSubject {
    pub path: String,
    /// It has been committed: a new or untracked file has no history yet.
    pub committed: bool,
}

/// An operation in progress, as the Repository menu offers it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // independent facts of the banner
pub struct OpMenu {
    /// Its name in title case: "Merge", "Rebase", "Cherry-Pick".
    pub name: String,
    /// Done, not Continue (a stash that stopped).
    pub done: bool,
    /// Continue can go: no conflict is left.
    pub resolved: bool,
    pub skip: bool,
    pub abort: bool,
    /// A rebase: HEAD is detached, so Push waits too.
    pub rebase: bool,
}

fn action(label: impl Into<String>, shortcut: Option<&'static str>, command: Command, enabled: bool) -> Item {
    Item::Action { label: label.into(), shortcut, command, enabled, checked: None, not_editing: false }
}

const TAB_KEYS: [&str; 9] = ["mod+1", "mod+2", "mod+3", "mod+4", "mod+5", "mod+6", "mod+7", "mod+8", "mod+9"];

/// What File ▸ Open Recent lists for `recent` (canonical paths, newest
/// first): each folder's name, with its parent folder (`home` written `~`)
/// after it where two share a name.
pub fn recent_labels(recent: &[std::path::PathBuf], home: Option<&std::path::Path>) -> Vec<String> {
    let name = |p: &std::path::Path| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
    recent
        .iter()
        .map(|p| {
            let n = name(p);
            if recent.iter().filter(|q| name(q) == n).count() < 2 {
                return n;
            }
            let parent = p.parent().unwrap_or(p);
            let shown = match home.and_then(|h| parent.strip_prefix(h).ok()) {
                Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
                Some(rest) => format!("~/{}", rest.display()),
                None => parent.display().to_string(),
            };
            format!("{n} — {shown}")
        })
        .collect()
}

/// File ▸ Open Recent: the recent repositories, then Clear Menu.
fn open_recent(state: &MenuState) -> Item {
    let mut items: Vec<Item> =
        state.recent.iter().enumerate().map(|(n, label)| action(label.clone(), None, Command::OpenRecent(n), true)).collect();
    if !items.is_empty() {
        items.push(Item::Separator);
    }
    items.push(action("Clear Menu", None, Command::ClearRecent, !state.recent.is_empty()));
    Item::Submenu { label: "Open Recent".to_owned(), items }
}

pub const GIT_DOCS: &str = "https://git-scm.com/docs";
pub const GH_MANUAL: &str = "https://cli.github.com/manual";

/// The menu bar for `state`.
pub fn menu_bar(state: &MenuState) -> Vec<Menu> {
    let browsing = state.repository && !state.settings_shown && !state.dialog;
    let remote = browsing && !state.busy;
    // What would fight an operation in progress waits for it to end.
    let free = remote && state.operation.is_none();
    let close = if state.settings_shown {
        action("Close Settings", Some("mod+w"), Command::CloseSettings, true)
    } else {
        action("Close Repository", Some("mod+w"), Command::CloseRepository, state.repository && !state.dialog)
    };
    let history = |label: &Option<String>, plain: &str, shortcut, command| {
        let enabled = browsing && !state.busy && state.operation.is_none() && label.is_some();
        Item::Action {
            label: label.clone().unwrap_or_else(|| plain.to_owned()),
            shortcut: Some(shortcut),
            command,
            enabled,
            checked: None,
            not_editing: true,
        }
    };
    let (undo, redo) = if state.editing {
        (Item::Role(Role::Undo), Item::Role(Role::Redo))
    } else {
        (history(&state.undo, "Undo", "mod+z", Command::Undo), history(&state.redo, "Redo", "mod+shift+z", Command::Redo))
    };
    let mut window = vec![Item::Role(Role::Minimize), Item::Role(Role::Zoom), Item::Role(Role::FullScreen)];
    if !state.tabs.is_empty() {
        window.push(Item::Separator);
    }
    for (n, (name, shown)) in state.tabs.iter().enumerate() {
        window.push(Item::Action {
            label: format!("Show {name}"),
            shortcut: TAB_KEYS.get(n).copied(),
            command: Command::ShowTab(n),
            enabled: true,
            checked: Some(*shown && !state.settings_shown),
            not_editing: false,
        });
    }
    vec![
        Menu {
            title: "githago",
            items: vec![
                Item::Role(Role::About),
                Item::Separator,
                action("Settings…", Some("mod+,"), Command::Settings, true),
                Item::Separator,
                Item::Role(Role::Hide),
                Item::Role(Role::HideOthers),
                Item::Role(Role::ShowAll),
                Item::Separator,
                Item::Role(Role::Quit),
            ],
        },
        Menu {
            title: "File",
            items: vec![
                action("Open Repository…", Some("mod+o"), Command::OpenRepository, true),
                open_recent(state),
                Item::Separator,
                close,
            ],
        },
        Menu {
            title: "Edit",
            items: vec![
                undo,
                redo,
                Item::Separator,
                Item::Role(Role::Cut),
                Item::Role(Role::Copy),
                Item::Role(Role::Paste),
                Item::Role(Role::SelectAll),
            ],
        },
        Menu { title: "View", items: view(state, browsing) },
        Menu { title: "Repository", items: repository(state, remote, free) },
        Menu { title: "Window", items: window },
        Menu {
            title: "Help",
            items: vec![
                action("Git Documentation", None, Command::GitDocs, true),
                action("GitHub CLI Manual", None, Command::GhManual, true),
            ],
        },
    ]
}

/// The View menu: the palette (any time no dialog is up; it works over
/// Settings too), the history's search, a file's history and blame, then
/// Refresh.
fn view(state: &MenuState, browsing: bool) -> Vec<Item> {
    let file = browsing && state.file.as_ref().is_some_and(|f| f.committed);
    let (history, blame) = match &state.file {
        Some(f) if !f.committed => ("File History · not committed yet", "Blame · not committed yet"),
        _ => ("File History", "Blame"),
    };
    vec![
        action("Command Palette…", Some("mod+k"), Command::Palette, !state.dialog),
        action(
            if state.rail_collapsed { "Expand Repositories" } else { "Collapse Repositories" },
            Some("ctrl+cmd+s"),
            Command::ToggleRail,
            true,
        ),
        Item::Separator,
        action("Actual Size", Some("mod+0"), Command::ActualSize, (state.zoom.0 - zoom::DEFAULT).abs() > f32::EPSILON),
        action("Zoom In", Some("mod+="), Command::ZoomIn, zoom::bigger(state.zoom.0).is_some()),
        action("Zoom Out", Some("mod+-"), Command::ZoomOut, zoom::smaller(state.zoom.0).is_some()),
        Item::Separator,
        action("Search History", Some("mod+f"), Command::SearchHistory, browsing),
        action(history, Some("mod+shift+h"), Command::FileHistory, file),
        action(blame, Some("mod+shift+b"), Command::Blame, file),
        action("Insights", Some("mod+shift+i"), Command::Insights, browsing),
        Item::Separator,
        action("Refresh", Some("mod+r"), Command::Refresh, browsing),
    ]
}

/// The Repository menu: remote work, branches, stashes, and while an
/// operation is in progress its Continue, Skip and Abort.
fn repository(state: &MenuState, remote: bool, free: bool) -> Vec<Item> {
    let rebasing = state.operation.as_ref().is_some_and(|o| o.rebase);
    let mut items = vec![
        action("Fetch", Some("mod+shift+f"), Command::Fetch, remote),
        action(format!("Pull{}", state.pull.suffix()), Some("mod+shift+p"), Command::Pull, free),
        action("Push", Some("mod+p"), Command::Push, remote && !rebasing),
        action("Force Push with Lease…", Some("mod+alt+p"), Command::ForcePush, free && state.upstream),
    ];
    if let Some(op) = &state.operation {
        items.push(Item::Separator);
        let name = &op.name;
        // ⌘↩ continues from the window (it commits otherwise), so the item
        // names no shortcut of its own.
        items.push(action(
            if op.done { "Done".to_owned() } else { format!("Continue {name}") },
            None,
            Command::ContinueOp,
            remote && op.resolved,
        ));
        if op.skip {
            items.push(action("Skip Commit", None, Command::SkipOp, remote));
        }
        if op.abort {
            items.push(action(format!("Abort {name}…"), None, Command::AbortOp, remote));
        }
    }
    items.extend([
        Item::Separator,
        action("New Branch…", Some("mod+shift+n"), Command::NewBranch, free),
        Item::Separator,
        action("Stash Changes…", Some("mod+alt+s"), Command::StashChanges, free && state.changes > 0),
        action(
            state.newest_stash.as_ref().map_or_else(|| "Pop Stash".to_owned(), |m| format!("Pop “{m}”")),
            Some("mod+alt+shift+s"),
            Command::PopStash,
            free && state.newest_stash.is_some(),
        ),
    ]);
    items
}

/// The items with a shortcut, and their state: for the platforms that
/// show no menu bar, where the same keys are bound in the window.
pub fn shortcuts(menus: &[Menu]) -> Vec<(&'static str, Command, bool, bool)> {
    menus
        .iter()
        .flat_map(|m| &m.items)
        .filter_map(|item| match item {
            Item::Action { shortcut: Some(keys), command, enabled, not_editing, .. } => Some((*keys, *command, *enabled, *not_editing)),
            _ => None,
        })
        .collect()
}

/// The item of `menu` labelled `label`.
#[cfg(test)]
pub fn find<'a>(menus: &'a [Menu], menu: &str, label: &str) -> Option<&'a Item> {
    menus.iter().find(|m| m.title == menu)?.items.iter().find(|item| match item {
        Item::Action { label: l, .. } => l == label,
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled(menus: &[Menu], menu: &str, label: &str) -> bool {
        match find(menus, menu, label) {
            Some(Item::Action { enabled, .. }) => *enabled,
            other => panic!("{menu} > {label}: {other:?}"),
        }
    }

    fn shown() -> MenuState {
        MenuState {
            repository: true,
            tabs: vec![("open-webui".into(), true), ("githago".into(), false)],
            undo: Some("Undo commit “Fix it”".into()),
            ..MenuState::default()
        }
    }

    #[test]
    fn every_menu_of_the_brief_with_its_shortcuts() {
        let menus = menu_bar(&shown());
        let titles: Vec<&str> = menus.iter().map(|m| m.title).collect();
        assert_eq!(titles, ["githago", "File", "Edit", "View", "Repository", "Window", "Help"]);
        let keys: Vec<(&str, Command)> = shortcuts(&menus).into_iter().map(|(k, c, _, _)| (k, c)).collect();
        for want in [
            ("mod+,", Command::Settings),
            ("mod+o", Command::OpenRepository),
            ("mod+w", Command::CloseRepository),
            ("mod+z", Command::Undo),
            ("mod+shift+z", Command::Redo),
            ("mod+r", Command::Refresh),
            ("mod+shift+f", Command::Fetch),
            ("mod+shift+p", Command::Pull),
            ("mod+p", Command::Push),
            ("mod+alt+p", Command::ForcePush),
            ("mod+shift+n", Command::NewBranch),
            ("mod+alt+s", Command::StashChanges),
            ("mod+alt+shift+s", Command::PopStash),
            ("mod+1", Command::ShowTab(0)),
            ("mod+2", Command::ShowTab(1)),
            ("mod+k", Command::Palette),
            ("mod+f", Command::SearchHistory),
            ("mod+shift+h", Command::FileHistory),
            ("mod+shift+b", Command::Blame),
            ("mod+shift+i", Command::Insights),
            ("ctrl+cmd+s", Command::ToggleRail),
            ("mod+0", Command::ActualSize),
            ("mod+=", Command::ZoomIn),
            ("mod+-", Command::ZoomOut),
        ] {
            assert!(keys.contains(&want), "{want:?} in {keys:?}");
        }
        let roles: Vec<Role> =
            menus.iter().flat_map(|m| &m.items).filter_map(|i| if let Item::Role(r) = i { Some(*r) } else { None }).collect();
        for role in [
            Role::About,
            Role::Quit,
            Role::Hide,
            Role::Cut,
            Role::Copy,
            Role::Paste,
            Role::SelectAll,
            Role::Minimize,
            Role::Zoom,
            Role::FullScreen,
        ] {
            assert!(roles.contains(&role), "{role:?}");
        }
        // Title case and the ellipsis character.
        assert!(find(&menus, "githago", "Settings…").is_some());
        assert!(find(&menus, "File", "Open Repository…").is_some());
        assert!(matches!(find(&menus, "Window", "Show open-webui"), Some(Item::Action { checked: Some(true), .. })));
    }

    /// No two items share a shortcut, nor does one take the sidebar
    /// filter's ⌥⌘F (bound in the window); the palette, search, file
    /// history and blame keys are among them.
    #[test]
    fn no_shortcut_clashes() {
        let op = OpMenu { name: "Rebase".into(), done: false, resolved: true, skip: true, abort: true, rebase: true };
        let file = Some(FileSubject { path: "src/store.rs".into(), committed: true });
        let all = MenuState { tabs: vec![(String::new(), false); 9], upstream: true, operation: Some(op), file, ..shown() };
        let keys: Vec<&str> = shortcuts(&menu_bar(&all)).into_iter().map(|(k, ..)| k).collect();
        for (i, k) in keys.iter().enumerate() {
            assert!(!keys[i + 1..].contains(k), "{k} twice in {keys:?}");
        }
        assert!(!keys.contains(&"mod+alt+f"));
        for k in ["mod+k", "mod+f", "mod+shift+h", "mod+shift+b", "mod+shift+i"] {
            assert!(keys.contains(&k), "{k} in {keys:?}");
        }
    }

    /// File History and Blame act on the file in view, never on one with
    /// no commit yet; the palette waits only for a dialog.
    #[test]
    fn finding_things_follow_the_window() {
        let menus = menu_bar(&shown());
        assert!(enabled(&menus, "View", "Command Palette…"));
        assert!(enabled(&menus, "View", "Search History"));
        assert!(enabled(&menus, "View", "Insights"));
        assert!(!enabled(&menus, "View", "File History"), "no file in view");
        let file = Some(FileSubject { path: "a.txt".into(), committed: true });
        let menus = menu_bar(&MenuState { file, ..shown() });
        assert!(enabled(&menus, "View", "File History"));
        assert!(enabled(&menus, "View", "Blame"));
        let new = Some(FileSubject { path: "new.txt".into(), committed: false });
        let menus = menu_bar(&MenuState { file: new, ..shown() });
        assert!(!enabled(&menus, "View", "File History · not committed yet"));
        assert!(!enabled(&menus, "View", "Blame · not committed yet"));
        let menus = menu_bar(&MenuState { dialog: true, ..shown() });
        assert!(!enabled(&menus, "View", "Command Palette…"));
        let menus = menu_bar(&MenuState { settings_shown: true, ..shown() });
        assert!(enabled(&menus, "View", "Command Palette…"));
        assert!(!enabled(&menus, "View", "Search History"));
        assert!(!enabled(&menus, "View", "Insights"), "not over Settings");
    }

    #[test]
    fn branch_stash_and_pop_follow_the_repository() {
        let menus = menu_bar(&shown());
        assert!(enabled(&menus, "Repository", "New Branch…"));
        assert!(!enabled(&menus, "Repository", "Stash Changes…"), "nothing to stash");
        assert!(!enabled(&menus, "Repository", "Pop Stash"), "no stashes");
        let state = MenuState { changes: 3, newest_stash: Some("try the cache".into()), ..shown() };
        let menus = menu_bar(&state);
        assert!(enabled(&menus, "Repository", "Stash Changes…"));
        assert!(enabled(&menus, "Repository", "Pop “try the cache”"));
        let busy = menu_bar(&MenuState { busy: true, ..state });
        for item in ["New Branch…", "Stash Changes…", "Pop “try the cache”"] {
            assert!(!enabled(&busy, "Repository", item), "{item} while busy");
        }
    }

    #[test]
    fn force_push_needs_an_upstream() {
        let menus = menu_bar(&shown());
        assert!(!enabled(&menus, "Repository", "Force Push with Lease…"), "no upstream");
        let menus = menu_bar(&MenuState { upstream: true, ..shown() });
        assert!(enabled(&menus, "Repository", "Force Push with Lease…"));
        assert!(matches!(find(&menus, "Repository", "Force Push with Lease…"), Some(Item::Action { shortcut: Some("mod+alt+p"), .. })));
    }

    /// While an operation is in progress the menu offers its Continue,
    /// Skip and Abort, with no shortcut clash, and what would fight it
    /// waits (A11).
    #[test]
    fn an_operation_in_progress_has_its_items() {
        let rebase = OpMenu { name: "Rebase".into(), done: false, resolved: false, skip: true, abort: true, rebase: true };
        let state = MenuState { upstream: true, changes: 2, newest_stash: Some("s".into()), operation: Some(rebase.clone()), ..shown() };
        let menus = menu_bar(&state);
        assert!(!enabled(&menus, "Repository", "Continue Rebase"), "conflicts remain");
        assert!(enabled(&menus, "Repository", "Skip Commit"));
        assert!(enabled(&menus, "Repository", "Abort Rebase…"));
        for item in ["Pull", "Push", "Force Push with Lease…", "New Branch…", "Stash Changes…", "Pop “s”"] {
            assert!(!enabled(&menus, "Repository", item), "{item} mid-rebase");
        }
        assert!(enabled(&menus, "Repository", "Fetch"));
        assert!(!enabled(&menus, "Edit", "Undo commit “Fix it”"), "no undo mid-rebase");
        let menus = menu_bar(&MenuState { operation: Some(OpMenu { resolved: true, ..rebase }), ..state.clone() });
        assert!(enabled(&menus, "Repository", "Continue Rebase"));
        let merge = OpMenu { name: "Merge".into(), done: false, resolved: true, skip: false, abort: true, rebase: false };
        let menus = menu_bar(&MenuState { operation: Some(merge), ..state });
        assert!(find(&menus, "Repository", "Skip Commit").is_none(), "a merge has no Skip");
        assert!(enabled(&menus, "Repository", "Push"), "a merge leaves HEAD on its branch");
        let keys: Vec<&str> = shortcuts(&menus).into_iter().map(|(k, ..)| k).collect();
        for (i, k) in keys.iter().enumerate() {
            assert!(!keys[i + 1..].contains(k), "{k} twice in {keys:?}");
        }
    }

    #[test]
    fn edit_undo_is_githagos_unless_a_field_is_edited() {
        let menus = menu_bar(&shown());
        assert!(enabled(&menus, "Edit", "Undo commit “Fix it”"));
        assert!(!enabled(&menus, "Edit", "Redo"), "nothing to redo");
        let editing = menu_bar(&MenuState { editing: true, ..shown() });
        let edit = &editing.iter().find(|m| m.title == "Edit").unwrap().items;
        assert_eq!(edit[0], Item::Role(Role::Undo));
        assert_eq!(edit[1], Item::Role(Role::Redo));
        let busy = menu_bar(&MenuState { busy: true, ..shown() });
        assert!(!enabled(&busy, "Edit", "Undo commit “Fix it”"));
    }

    #[test]
    fn repository_items_wait_while_busy_or_in_settings() {
        let menus = menu_bar(&shown());
        for item in ["Fetch", "Pull", "Push"] {
            assert!(enabled(&menus, "Repository", item));
        }
        for state in [MenuState { busy: true, ..shown() }, MenuState { settings_shown: true, ..shown() }] {
            let menus = menu_bar(&state);
            for item in ["Fetch", "Pull", "Push"] {
                assert!(!enabled(&menus, "Repository", item), "{item} in {state:?}");
            }
        }
        let none = menu_bar(&MenuState::default());
        assert!(!enabled(&none, "View", "Refresh"));
        assert!(!enabled(&none, "File", "Close Repository"));
    }

    #[test]
    fn nothing_acts_on_the_repository_under_a_dialog() {
        let menus = menu_bar(&MenuState { dialog: true, ..shown() });
        assert!(!enabled(&menus, "Edit", "Undo commit “Fix it”"));
        assert!(!enabled(&menus, "View", "Refresh"));
        assert!(!enabled(&menus, "File", "Close Repository"));
        for item in ["Fetch", "Pull", "Push"] {
            assert!(!enabled(&menus, "Repository", item), "{item}");
        }
        assert!(enabled(&menus, "githago", "Settings…"));
    }

    #[test]
    fn close_reads_close_settings_while_settings_is_shown() {
        let menus = menu_bar(&MenuState { settings_shown: true, ..shown() });
        assert!(enabled(&menus, "File", "Close Settings"));
        assert!(find(&menus, "File", "Close Repository").is_none());
        assert!(!enabled(&menus, "Edit", "Undo commit “Fix it”"), "the hidden repository does not undo");
        assert!(!enabled(&menus, "View", "Refresh"));
    }

    /// File ▸ Open Recent lists the recent repositories by name (with the
    /// parent folder where two share one), then Clear Menu, which waits
    /// for something to clear; View's item says which way the rail goes.
    #[test]
    fn open_recent_lists_the_recent_repositories() {
        let home = std::path::Path::new("/Users/me");
        let recent: Vec<std::path::PathBuf> =
            ["/Users/me/git/app", "/Users/me/work/app", "/Users/me/githago", "/opt/tools"].into_iter().map(Into::into).collect();
        let labels = recent_labels(&recent, Some(home));
        assert_eq!(labels, ["app — ~/git", "app — ~/work", "githago", "tools"]);
        let menus = menu_bar(&MenuState { recent: labels, ..shown() });
        let file = &menus.iter().find(|m| m.title == "File").unwrap().items;
        assert!(matches!(&file[0], Item::Action { command: Command::OpenRepository, .. }));
        let Item::Submenu { label, items } = &file[1] else { panic!("Open Recent after Open Repository…: {:?}", file[1]) };
        assert_eq!(label, "Open Recent");
        let names: Vec<(&str, Command, bool)> = items
            .iter()
            .filter_map(|i| match i {
                Item::Action { label, command, enabled, .. } => Some((label.as_str(), *command, *enabled)),
                _ => None,
            })
            .collect();
        assert_eq!(
            names,
            [
                ("app — ~/git", Command::OpenRecent(0), true),
                ("app — ~/work", Command::OpenRecent(1), true),
                ("githago", Command::OpenRecent(2), true),
                ("tools", Command::OpenRecent(3), true),
                ("Clear Menu", Command::ClearRecent, true),
            ]
        );
        let empty = menu_bar(&shown());
        let file = &empty.iter().find(|m| m.title == "File").unwrap().items;
        let Item::Submenu { items, .. } = &file[1] else { panic!("no Open Recent") };
        assert_eq!(items.len(), 1);
        assert!(matches!(&items[0], Item::Action { command: Command::ClearRecent, enabled: false, .. }));
        assert!(enabled(&empty, "View", "Collapse Repositories"));
        let folded = menu_bar(&MenuState { rail_collapsed: true, ..MenuState::default() });
        assert!(enabled(&folded, "View", "Expand Repositories"), "with no repository open too");
    }

    /// View ▸ Actual Size, Zoom In and Zoom Out sit in a group of their own
    /// after Collapse Repositories; each is dimmed at its limit, and Actual
    /// Size at 100 %. They work with no repository open.
    #[test]
    fn the_zoom_items_follow_the_zoom_and_dim_at_their_limits() {
        let view_of = |zoom: f32| {
            let menus = menu_bar(&MenuState { zoom: Zoom(zoom), ..MenuState::default() });
            menus.into_iter().find(|m| m.title == "View").unwrap().items
        };
        let items = view_of(1.0);
        let at = |label: &str| {
            items.iter().position(|i| matches!(i, Item::Action { label: l, .. } if l == label)).unwrap_or_else(|| panic!("no {label}"))
        };
        let collapse = at("Collapse Repositories");
        assert_eq!(items[collapse + 1], Item::Separator);
        assert_eq!(at("Actual Size"), collapse + 2);
        assert_eq!(at("Zoom In"), collapse + 3);
        assert_eq!(at("Zoom Out"), collapse + 4);
        assert_eq!(items[collapse + 5], Item::Separator);
        let state = |zoom: f32| {
            let menus = menu_bar(&MenuState { zoom: Zoom(zoom), ..MenuState::default() });
            ["Actual Size", "Zoom In", "Zoom Out"].map(|l| enabled(&menus, "View", l))
        };
        assert_eq!(state(1.0), [false, true, true], "at 100 %");
        assert_eq!(state(1.5), [true, false, true], "at the largest");
        assert_eq!(state(0.8), [true, true, true], "at 80 %");
        assert_eq!(state(0.67), [true, true, false], "at the smallest");
        let keys: Vec<_> = shortcuts(&menu_bar(&MenuState::default()))
            .into_iter()
            .filter(|(_, c, ..)| matches!(c, Command::ActualSize | Command::ZoomIn | Command::ZoomOut))
            .collect();
        assert_eq!(
            keys,
            [
                ("mod+0", Command::ActualSize, false, false),
                ("mod+=", Command::ZoomIn, true, false),
                ("mod+-", Command::ZoomOut, true, false)
            ],
            "no key waits for a text field to be left"
        );
    }

    #[test]
    fn pull_says_its_strategy_when_not_the_default() {
        let menus = menu_bar(&MenuState { pull: PullStrategy::Rebase, ..shown() });
        assert!(find(&menus, "Repository", "Pull (rebase)").is_some());
        assert!(find(&menu_bar(&shown()), "Repository", "Pull").is_some());
    }
}
