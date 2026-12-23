//! The keymap (docs/design/shortcuts.md): every key binding githago has,
//! as a command id and its keys, in one place; the user's overrides, kept
//! in `keymap.json` beside `settings.json`; the clashes and the keys that
//! cannot be used. Plain Rust: the reactive side is `prefs.rs`.

use std::collections::BTreeMap;
use std::path::Path;

use nsh_core::keymap::{Key, Keystroke, Modifiers};
use nsh_core::platform::Os;

/// A group of the page, as the menu bar names them (and the two window
/// bindings' places).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    File,
    Edit,
    View,
    Repository,
    Window,
    Help,
    History,
    Diff,
}

impl Group {
    pub const ALL: [Group; 8] =
        [Group::File, Group::Edit, Group::View, Group::Repository, Group::Window, Group::Help, Group::History, Group::Diff];

    /// In sentence case (`Repository`); the page writes it upper case.
    pub fn name(self) -> &'static str {
        match self {
            Group::File => "File",
            Group::Edit => "Edit",
            Group::View => "View",
            Group::Repository => "Repository",
            Group::Window => "Window",
            Group::Help => "Help",
            Group::History => "History",
            Group::Diff => "Diff",
        }
    }
}

/// Where a binding is live: what can clash with what.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Global,
    History,
    Diff,
}

impl Scope {
    /// Two bindings of these scopes clash on a shared key when either is
    /// global or both are the same: the history's and the diff's are never
    /// live together.
    pub fn overlaps(self, other: Scope) -> bool {
        self == Scope::Global || other == Scope::Global || self == other
    }
}

/// What the table says of a command.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// The id `keymap.json` uses.
    pub id: &'static str,
    /// The stable name the page shows.
    pub label: &'static str,
    pub group: Group,
    pub scope: Scope,
    /// As `nsh/keymap` writes them.
    pub defaults: &'static [&'static str],
}

macro_rules! commands {
    ($($var:ident => ($id:literal, $label:literal, $group:ident, $scope:ident, [$($key:literal),*])),* $(,)?) => {
        /// A command that has keys. The order is the page's.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum CommandId { $($var),* }

        impl CommandId {
            /// Every command, in the page's order.
            pub const ALL: &'static [CommandId] = &[$(CommandId::$var),*];

            pub fn row(self) -> &'static Row {
                match self {
                    $(CommandId::$var => &Row {
                        id: $id,
                        label: $label,
                        group: Group::$group,
                        scope: Scope::$scope,
                        defaults: &[$($key),*],
                    }),*
                }
            }
        }
    };
}

commands! {
    OpenRepository => ("file.open-repository", "Open Repository…", File, Global, ["mod+o"]),
    Undo => ("edit.undo", "Undo", Edit, Global, ["mod+z"]),
    Redo => ("edit.redo", "Redo", Edit, Global, ["mod+shift+z"]),
    Palette => ("view.command-palette", "Command Palette…", View, Global, ["mod+k"]),
    ToggleRail => ("view.toggle-repositories", "Collapse or Expand Repositories", View, Global, ["ctrl+cmd+s"]),
    ActualSize => ("view.actual-size", "Actual Size", View, Global, ["mod+0"]),
    ZoomIn => ("view.zoom-in", "Zoom In", View, Global, ["mod+=", "mod+shift+="]),
    ZoomOut => ("view.zoom-out", "Zoom Out", View, Global, ["mod+-"]),
    SearchHistory => ("view.search-history", "Search History", View, Global, ["mod+f"]),
    FindNext => ("view.find-next", "Find Next", View, Global, ["mod+g"]),
    FindPrevious => ("view.find-previous", "Find Previous", View, Global, ["shift+mod+g"]),
    FilterBranches => ("view.filter-branches", "Filter Branches", View, Global, ["alt+mod+f"]),
    SidebarBranches => ("view.sidebar-branches", "Show Branches", View, Global, ["alt+mod+1"]),
    SidebarWorktrees => ("view.sidebar-worktrees", "Show Worktrees", View, Global, ["alt+mod+2"]),
    SidebarStashes => ("view.sidebar-stashes", "Show Stashes", View, Global, ["alt+mod+3"]),
    SidebarGithub => ("view.sidebar-github", "Show GitHub", View, Global, ["alt+mod+4"]),
    FileHistory => ("view.file-history", "File History", View, Global, ["mod+shift+h"]),
    Blame => ("view.blame", "Blame", View, Global, ["mod+shift+b"]),
    Insights => ("view.insights", "Insights", View, Global, ["mod+shift+i"]),
    Refresh => ("view.refresh", "Refresh", View, Global, ["mod+r"]),
    Fetch => ("repository.fetch", "Fetch", Repository, Global, ["mod+shift+f"]),
    Pull => ("repository.pull", "Pull", Repository, Global, ["mod+shift+p"]),
    Push => ("repository.push", "Push", Repository, Global, ["mod+p"]),
    ForcePush => ("repository.force-push", "Force Push with Lease…", Repository, Global, ["mod+alt+p"]),
    Commit => ("repository.commit", "Commit, or Continue", Repository, Global, ["mod+enter"]),
    ContinueOp => ("repository.continue", "Continue Operation", Repository, Global, []),
    SkipOp => ("repository.skip", "Skip Commit", Repository, Global, []),
    AbortOp => ("repository.abort", "Abort Operation…", Repository, Global, []),
    NewBranch => ("repository.new-branch", "New Branch…", Repository, Global, ["mod+shift+n"]),
    Stash => ("repository.stash", "Stash Changes…", Repository, Global, ["mod+alt+s"]),
    PopStash => ("repository.pop-stash", "Pop Newest Stash", Repository, Global, ["mod+alt+shift+s"]),
    Tab1 => ("window.tab-1", "Show Tab 1", Window, Global, ["mod+1"]),
    Tab2 => ("window.tab-2", "Show Tab 2", Window, Global, ["mod+2"]),
    Tab3 => ("window.tab-3", "Show Tab 3", Window, Global, ["mod+3"]),
    Tab4 => ("window.tab-4", "Show Tab 4", Window, Global, ["mod+4"]),
    Tab5 => ("window.tab-5", "Show Tab 5", Window, Global, ["mod+5"]),
    Tab6 => ("window.tab-6", "Show Tab 6", Window, Global, ["mod+6"]),
    Tab7 => ("window.tab-7", "Show Tab 7", Window, Global, ["mod+7"]),
    Tab8 => ("window.tab-8", "Show Tab 8", Window, Global, ["mod+8"]),
    Tab9 => ("window.tab-9", "Show Tab 9", Window, Global, ["mod+9"]),
    GitDocs => ("help.git-docs", "Git Documentation", Help, Global, []),
    GhManual => ("help.gh-manual", "GitHub CLI Manual", Help, Global, []),
    HistoryNext => ("history.next", "Next Commit", History, History, ["down"]),
    HistoryPrevious => ("history.previous", "Previous Commit", History, History, ["up"]),
    HistoryPageDown => ("history.page-down", "Page Down", History, History, ["pagedown"]),
    HistoryPageUp => ("history.page-up", "Page Up", History, History, ["pageup"]),
    HistoryFirst => ("history.first", "First Commit", History, History, ["mod+up", "home"]),
    HistoryLast => ("history.last", "Last Commit", History, History, ["mod+down", "end"]),
    HistoryOpenDetails => ("history.open-details", "Open Commit's Files", History, History, ["enter"]),
    HistoryWholeDiff => ("history.whole-diff", "Show Whole Diff", History, History, ["space"]),
    HistoryDropStash => ("history.drop-stash", "Drop Stash…", History, History, ["mod+backspace"]),
    DiffNextHunk => ("diff.next-hunk", "Next Hunk", Diff, Diff, ["alt+down"]),
    DiffPreviousHunk => ("diff.previous-hunk", "Previous Hunk", Diff, Diff, ["alt+up"]),
    DiffStage => ("diff.stage", "Stage Hunk or Lines", Diff, Diff, ["s"]),
    DiffUnstage => ("diff.unstage", "Unstage Hunk or Lines", Diff, Diff, ["u"]),
    DiffDiscard => ("diff.discard", "Discard Hunk or Lines…", Diff, Diff, ["mod+backspace"]),
    DiffDisplayDiff => ("diff.display-diff", "Show Diff", Diff, Diff, ["ctrl+cmd+1"]),
    DiffDisplayFull => ("diff.display-full", "Show Full File", Diff, Diff, ["ctrl+cmd+2"]),
    DiffDisplayFile => ("diff.display-file", "Show File", Diff, Diff, ["ctrl+cmd+3"]),
}

impl CommandId {
    pub fn id(self) -> &'static str {
        self.row().id
    }

    pub fn label(self) -> &'static str {
        self.row().label
    }

    pub fn group(self) -> Group {
        self.row().group
    }

    pub fn scope(self) -> Scope {
        self.row().scope
    }

    pub fn from_id(id: &str) -> Option<CommandId> {
        CommandId::ALL.iter().copied().find(|c| c.id() == id)
    }

    /// Show Tab `n`, from 0; `None` past the ninth.
    pub fn tab(n: usize) -> Option<CommandId> {
        const TABS: [CommandId; 9] = [
            CommandId::Tab1,
            CommandId::Tab2,
            CommandId::Tab3,
            CommandId::Tab4,
            CommandId::Tab5,
            CommandId::Tab6,
            CommandId::Tab7,
            CommandId::Tab8,
            CommandId::Tab9,
        ];
        TABS.get(n).copied()
    }

    /// The keys it has with no override.
    ///
    /// # Panics
    ///
    /// On a default of the table that is not a key (the tests parse them all).
    pub fn defaults(self) -> Vec<Keystroke> {
        self.row().defaults.iter().map(|k| parse_key(k).unwrap_or_else(|e| panic!("{}: {e}", self.id()))).collect()
    }
}

/// A row of the page that cannot be changed: its words, its keys as
/// written, and why.
pub struct Fixed {
    pub label: &'static str,
    pub keys: &'static str,
    pub spoken: &'static str,
    pub reason: &'static str,
}

/// What the keymap leaves alone, shown on the page under FIXED.
pub const FIXED: &[Fixed] = &[
    Fixed { label: "Settings…", keys: "⌘,", spoken: "Command Comma", reason: "macOS" },
    Fixed { label: "Close Repository or Settings", keys: "⌘W", spoken: "Command W", reason: "macOS" },
    Fixed { label: "Quit githago", keys: "⌘Q", spoken: "Command Q", reason: "macOS" },
    Fixed { label: "Hide githago / Hide Others", keys: "⌘H / ⌥⌘H", spoken: "Command H, Option Command H", reason: "macOS" },
    Fixed { label: "Minimize", keys: "⌘M", spoken: "Command M", reason: "macOS" },
    Fixed { label: "Enter Full Screen", keys: "⌃⌘F", spoken: "Control Command F", reason: "macOS" },
    Fixed {
        label: "Cut / Copy / Paste / Select All",
        keys: "⌘X / ⌘C / ⌘V / ⌘A",
        spoken: "Command X, Command C, Command V, Command A",
        reason: "Text editing",
    },
    Fixed { label: "Back, or Close", keys: "⎋", spoken: "Escape", reason: "Navigation" },
    Fixed { label: "Next / Previous Control", keys: "⇥ / ⇧⇥", spoken: "Tab, Shift Tab", reason: "Navigation" },
    Fixed { label: "Open a Row's Menu", keys: "⌃↩", spoken: "Control Return", reason: "Navigation" },
    Fixed { label: "Remove a Sidebar Row", keys: "⌘⌫", spoken: "Command Delete", reason: "Navigation (in the sidebar list)" },
    Fixed {
        label: "Move in a List",
        keys: "↑ ↓ (and ← → in the sidebar divider)",
        spoken: "Up Arrow, Down Arrow",
        reason: "Navigation (lists with the keyboard)",
    },
];

/// A keystroke from its text (any nsh spelling: `mod`, `cmd`, `option`, any
/// case), with Apple's conventions.
///
/// # Errors
///
/// Why the text is not a key.
pub fn parse_key(text: &str) -> Result<Keystroke, String> {
    Keystroke::parse_with(text, true).map_err(|e| e.to_string())
}

/// The key as a binding or a menu item is made from: nsh's text with `mod`
/// for Command alone (Command on a Mac, Control elsewhere, which is how a
/// headless run on another platform presses it), `cmd` when Control is held
/// too.
pub fn binding(k: Keystroke) -> String {
    let text = k.to_string();
    if k.modifiers.cmd && !k.modifiers.ctrl { text.replacen("cmd+", "mod+", 1) } else { text }
}

/// The key as menus and hints show it: `⌃⌥⇧⌘` and the key (`⇧⌘P`, `⌘↑`).
/// Home and End are written out: their arrows read as arrows.
pub fn label(k: Keystroke) -> String {
    match k.key {
        Key::Home | Key::End => {
            let m = Keystroke { modifiers: k.modifiers, key: Key::Escape }.label(Os::MacOs, true);
            let mods = m.trim_end_matches('⎋');
            format!("{mods}{}", if k.key == Key::Home { "Home" } else { "End" })
        }
        _ => k.label(Os::MacOs, true),
    }
}

/// The keys as one label (`⌘↑ Home`), or `None` for no key.
pub fn labels(keys: &[Keystroke]) -> String {
    if keys.is_empty() { "None".to_owned() } else { keys.iter().map(|k| label(*k)).collect::<Vec<_>>().join(" ") }
}

/// How a screen reader says the key (`Shift Command F`).
pub fn spoken(k: Keystroke) -> String {
    let m = k.modifiers;
    let mut words: Vec<String> = Vec::new();
    for (on, name) in [(m.ctrl, "Control"), (m.alt, "Option"), (m.shift, "Shift"), (m.cmd, "Command")] {
        if on {
            words.push(name.to_owned());
        }
    }
    words.push(match k.key {
        Key::Enter => "Return".to_owned(),
        Key::Escape => "Escape".to_owned(),
        Key::Tab => "Tab".to_owned(),
        Key::Backspace => "Delete".to_owned(),
        Key::Delete => "Forward Delete".to_owned(),
        Key::Insert => "Help".to_owned(),
        Key::Up => "Up Arrow".to_owned(),
        Key::Down => "Down Arrow".to_owned(),
        Key::Left => "Left Arrow".to_owned(),
        Key::Right => "Right Arrow".to_owned(),
        Key::Home => "Home".to_owned(),
        Key::End => "End".to_owned(),
        Key::PageUp => "Page Up".to_owned(),
        Key::PageDown => "Page Down".to_owned(),
        Key::F(n) => format!("F{n}"),
        Key::Char(' ') => "Space".to_owned(),
        Key::Char('=') => "Equals".to_owned(),
        Key::Char('-') => "Minus".to_owned(),
        Key::Char(',') => "Comma".to_owned(),
        Key::Char('.') => "Period".to_owned(),
        Key::Char('/') => "Slash".to_owned(),
        Key::Char(c) => c.to_ascii_uppercase().to_string(),
    });
    words.join(" ")
}

/// The keys spoken, `Command K` and `Home`, or `no shortcut`.
pub fn spoken_all(keys: &[Keystroke]) -> String {
    if keys.is_empty() { "no shortcut".to_owned() } else { keys.iter().map(|k| spoken(*k)).collect::<Vec<_>>().join(", ") }
}

/// The key a pressed `code` (the DOM's physical key names, which `KeyEvent`
/// carries) is on the US layout, as a recorder writes it: ⌥P records
/// `alt+p`, not `π`. `None` for a key with no binding (modifiers, Caps Lock).
pub fn key_of_code(code: &str) -> Option<Key> {
    if let Some(letter) = code.strip_prefix("Key").filter(|l| l.len() == 1) {
        return letter.chars().next().map(|c| Key::Char(c.to_ascii_lowercase()));
    }
    if let Some(digit) = code.strip_prefix("Digit").filter(|d| d.len() == 1) {
        return digit.chars().next().map(Key::Char);
    }
    if let Some(digit) = code.strip_prefix("Numpad").filter(|d| d.len() == 1 && d.chars().all(|c| c.is_ascii_digit())) {
        return digit.chars().next().map(Key::Char);
    }
    if let Some(n) = code.strip_prefix('F').and_then(|n| n.parse::<u8>().ok())
        && (1..=24).contains(&n)
    {
        return Some(Key::F(n));
    }
    Some(match code {
        "Minus" => Key::Char('-'),
        "Equal" => Key::Char('='),
        "BracketLeft" => Key::Char('['),
        "BracketRight" => Key::Char(']'),
        "Backslash" => Key::Char('\\'),
        "Semicolon" => Key::Char(';'),
        "Quote" => Key::Char('\''),
        "Comma" => Key::Char(','),
        "Period" => Key::Char('.'),
        "Slash" => Key::Char('/'),
        "Backquote" => Key::Char('`'),
        "Space" => Key::Char(' '),
        "Enter" | "NumpadEnter" => Key::Enter,
        "Escape" => Key::Escape,
        "Tab" => Key::Tab,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Insert" => Key::Insert,
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "ArrowLeft" => Key::Left,
        "ArrowRight" => Key::Right,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        _ => return None,
    })
}

/// The characters Shift types on the US layout, and the key typing each.
const SHIFTED: &[(char, char)] = &[
    ('~', '`'),
    ('!', '1'),
    ('@', '2'),
    ('#', '3'),
    ('$', '4'),
    ('%', '5'),
    ('^', '6'),
    ('&', '7'),
    ('*', '8'),
    ('(', '9'),
    (')', '0'),
    ('_', '-'),
    ('+', '='),
    ('{', '['),
    ('}', ']'),
    ('|', '\\'),
    (':', ';'),
    ('"', '\''),
    ('<', ','),
    ('>', '.'),
    ('?', '/'),
];

/// The key of a key event for the recorder: its physical `code` when it
/// has one, else its `key` (a named key, or the character it types: a
/// capital or a shifted symbol read back to the key that types it, as a
/// synthetic event reports it).
pub fn key_of_event(code: &str, key: &str) -> Option<Key> {
    if let Some(found) = key_of_code(code) {
        return Some(found);
    }
    if let Some(named) = key_of_code(key) {
        return Some(named);
    }
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return None };
    if c == ' ' {
        return Some(Key::Char(' '));
    }
    if !c.is_ascii_graphic() {
        return None;
    }
    let base = SHIFTED.iter().find(|(shifted, _)| *shifted == c).map_or(c.to_ascii_lowercase(), |(_, base)| *base);
    Some(Key::Char(base))
}

/// A key that only holds modifiers down.
pub fn is_modifier_code(code: &str, key: &str) -> bool {
    matches!(
        code,
        "ShiftLeft" | "ShiftRight" | "ControlLeft" | "ControlRight" | "AltLeft" | "AltRight" | "MetaLeft" | "MetaRight" | "CapsLock" | "Fn"
    ) || matches!(key, "Shift" | "Control" | "Alt" | "Meta" | "CapsLock" | "Fn")
}

/// The modifiers held as the recording cell shows them (`⇧⌘`), none empty.
pub fn held(m: Modifiers) -> String {
    let mut s = String::new();
    for (on, glyph) in [(m.ctrl, '⌃'), (m.alt, '⌥'), (m.shift, '⇧'), (m.cmd, '⌘')] {
        if on {
            s.push(glyph);
        }
    }
    s
}

#[allow(clippy::fn_params_excessive_bools)]
fn only(k: Keystroke, ctrl: bool, alt: bool, shift: bool, cmd: bool) -> bool {
    let m = k.modifiers;
    m.ctrl == ctrl && m.alt == alt && m.shift == shift && m.cmd == cmd
}

/// Why `k` cannot be given to a command of `scope`, as the sentence the page
/// shows; one function for the page and the file (docs/design/shortcuts.md
/// 2.5). Keys macOS keeps, the Edit roles' keys, ⌘, and ⌘W, the keys that
/// run the recorder, ⌃↩, and ⌘⌫ for a global command.
pub fn blocked(k: Keystroke, scope: Scope) -> Option<String> {
    let key = label(k);
    let plain = only(k, false, false, false, false);
    let says = |why: &str| Some(format!("{key} can't be used: {why}."));
    let command = only(k, false, false, false, true);
    match k.key {
        Key::Char('q') if command => return says("macOS keeps it to quit apps"),
        Key::Char('h') if command => return says("macOS keeps it to hide apps"),
        Key::Char('h') if only(k, false, true, false, true) => return says("macOS keeps it to hide other apps"),
        Key::Char('m') if command => return says("macOS keeps it to minimize windows"),
        Key::Char('f') if only(k, true, false, false, true) => return says("macOS keeps it for full screen"),
        Key::Char('x') if command => return says("it cuts in every text field"),
        Key::Char('c') if command => return says("it copies in every text field"),
        Key::Char('v') if command => return says("it pastes in every text field"),
        Key::Char('a') if command => return says("it selects all in every text field"),
        Key::Char(',') if command => return Some(format!("{key} opens Settings in every Mac app.")),
        Key::Char('w') if command => return Some(format!("{key} closes the repository or Settings, as in every Mac app.")),
        Key::Enter if only(k, true, false, false, false) => return Some(format!("{key} opens a row's menu everywhere in githago.")),
        Key::Backspace if command && scope == Scope::Global => return Some(format!("{key} removes a row in the sidebar.")),
        Key::Escape | Key::Tab | Key::Backspace | Key::Delete if plain => return says("it is how you leave the recorder"),
        Key::Tab if only(k, false, false, true, false) => return says("it is how you leave the recorder"),
        _ => {}
    }
    // Whatever else the platform keeps.
    k.reserved(Os::MacOs).and_then(|_| says("macOS keeps it"))
}

/// A note for a binding that works, with what to know about it.
pub fn note_for(id: CommandId, k: Keystroke) -> Option<String> {
    let m = k.modifiers;
    // Undo and Redo moved off their keys: the Edit menu still gives those
    // to a text field while it is edited.
    if let Some(was) = match id {
        CommandId::Undo => Some(("undoes", id.defaults())),
        CommandId::Redo => Some(("redoes", id.defaults())),
        _ => None,
    } && let Some(old) = was.1.first().copied()
        && old != k
    {
        return Some(format!("{} still {} typing in text fields.", label(old), was.0));
    }
    if id.scope() == Scope::Global && !m.cmd && !m.ctrl && !matches!(k.key, Key::F(_)) {
        return Some(format!("{} alone works only while you aren't typing in a field.", label(k)));
    }
    None
}

/// The keys of the commands: the defaults, with the user's changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    keys: BTreeMap<CommandId, Vec<Keystroke>>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self { keys: CommandId::ALL.iter().map(|c| (*c, c.defaults())).collect() }
    }
}

/// A key already held by another command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clash {
    pub with: CommandId,
}

impl Keymap {
    pub fn keys_of(&self, id: CommandId) -> &[Keystroke] {
        self.keys.get(&id).map_or(&[], Vec::as_slice)
    }

    /// The key the menu shows.
    pub fn first(&self, id: CommandId) -> Option<Keystroke> {
        self.keys_of(id).first().copied()
    }

    /// The command holding `k` among those that would clash with a binding
    /// of `scope`, other than `except`.
    pub fn owner(&self, k: Keystroke, scope: Scope, except: Option<CommandId>) -> Option<CommandId> {
        CommandId::ALL.iter().copied().find(|c| Some(*c) != except && c.scope().overlaps(scope) && self.keys_of(*c).contains(&k))
    }

    pub fn is_changed(&self, id: CommandId) -> bool {
        self.keys_of(id) != id.defaults().as_slice()
    }

    pub fn changed(&self) -> usize {
        CommandId::ALL.iter().filter(|c| self.is_changed(**c)).count()
    }

    /// Gives `id` the one key `k`.
    ///
    /// # Errors
    ///
    /// A key another command holds is a clash.
    pub fn assign(&mut self, id: CommandId, k: Keystroke) -> Result<(), Clash> {
        if let Some(with) = self.owner(k, id.scope(), Some(id)) {
            return Err(Clash { with });
        }
        self.keys.insert(id, vec![k]);
        Ok(())
    }

    /// Gives `id` the one key `k`, taking it from whichever command holds
    /// it (it keeps its other keys); the commands that lost it.
    pub fn replace(&mut self, id: CommandId, k: Keystroke) -> Vec<CommandId> {
        let mut lost = Vec::new();
        for c in CommandId::ALL {
            if *c != id && c.scope().overlaps(id.scope()) {
                let keys = self.keys.entry(*c).or_default();
                if keys.contains(&k) {
                    keys.retain(|x| *x != k);
                    lost.push(*c);
                }
            }
        }
        self.keys.insert(id, vec![k]);
        lost
    }

    /// Takes every key from `id`.
    pub fn clear(&mut self, id: CommandId) {
        self.keys.insert(id, Vec::new());
    }

    /// Back to the default keys: the default is a clash-free set, but a key
    /// of it another command now holds is taken back.
    pub fn reset(&mut self, id: CommandId) -> Vec<CommandId> {
        let mut lost = Vec::new();
        for k in id.defaults() {
            for c in CommandId::ALL {
                if *c != id && c.scope().overlaps(id.scope()) {
                    let keys = self.keys.entry(*c).or_default();
                    if keys.contains(&k) {
                        keys.retain(|x| *x != k);
                        lost.push(*c);
                    }
                }
            }
        }
        self.keys.insert(id, id.defaults());
        lost
    }

    /// The commands holding a default key of `id` now (what a reset would
    /// take it from).
    pub fn reset_takes(&self, id: CommandId) -> Vec<CommandId> {
        let mut out = Vec::new();
        for k in id.defaults() {
            if let Some(c) = self.owner(k, id.scope(), Some(id))
                && !out.contains(&c)
            {
                out.push(c);
            }
        }
        out
    }

    pub fn reset_all(&mut self) {
        *self = Keymap::default();
    }

    /// `keymap.json`'s text: only what differs from the defaults, ids
    /// sorted, keys in canonical text.
    pub fn to_json(&self) -> String {
        let mut out = BTreeMap::new();
        for c in CommandId::ALL {
            if !self.is_changed(*c) {
                continue;
            }
            let keys: Vec<String> = self.keys_of(*c).iter().map(ToString::to_string).collect();
            let value = match keys.len() {
                0 => serde_json::Value::Null,
                1 => serde_json::Value::String(keys[0].clone()),
                _ => serde_json::Value::Array(keys.into_iter().map(serde_json::Value::String).collect()),
            };
            out.insert(c.id(), value);
        }
        let mut text = serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".to_owned());
        text.push('\n');
        text
    }
}

/// What reading a keymap text found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    /// The keymap, and what the file said that was left out.
    Keys { keymap: Keymap, skipped: Vec<String> },
    /// Not JSON of the right shape: why.
    Broken(String),
}

/// Reads `text`: a flat object of command id to a key, a list of keys, or
/// null. Unknown ids and keys that do not parse, cannot be used or are
/// already claimed by an earlier entry (the page's order decides) are
/// listed and left out; the defaults stay for them.
pub fn parse(text: &str) -> Parsed {
    if text.trim().is_empty() {
        return Parsed::Keys { keymap: Keymap::default(), skipped: Vec::new() };
    }
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return Parsed::Broken(format!("line {}, column {}: {}", e.line(), e.column(), reason(&e.to_string()))),
    };
    let Some(map) = value.as_object() else { return Parsed::Broken("expected an object of commands and keys".to_owned()) };
    let mut skipped = Vec::new();
    let mut entries: Vec<(CommandId, &serde_json::Value)> = Vec::new();
    for (id, v) in map {
        match CommandId::from_id(id) {
            Some(c) => entries.push((c, v)),
            None => skipped.push(format!("“{id}” isn't a command")),
        }
    }
    entries.sort_by_key(|(c, _)| *c);
    let mut keymap = Keymap::default();
    let mut claimed: Vec<(Keystroke, CommandId)> = Vec::new();
    for (id, v) in entries {
        let name = id.label();
        let texts: Option<Vec<String>> = match v {
            serde_json::Value::Null => Some(Vec::new()),
            serde_json::Value::String(s) => Some(vec![s.clone()]),
            serde_json::Value::Array(a) => a.iter().map(|x| x.as_str().map(str::to_owned)).collect(),
            _ => None,
        };
        let Some(texts) = texts else {
            skipped.push(format!("the value for {name} isn't a key"));
            continue;
        };
        let explicit_none = texts.is_empty();
        let mut keys: Vec<Keystroke> = Vec::new();
        for t in texts {
            let Ok(k) = parse_key(&t) else {
                skipped.push(format!("“{t}” for {name} isn't a key"));
                continue;
            };
            if blocked(k, id.scope()).is_some() {
                skipped.push(format!("{} for {name} can't be used", label(k)));
                continue;
            }
            if let Some((_, other)) = claimed.iter().find(|(c, o)| *c == k && o.scope().overlaps(id.scope())) {
                skipped.push(format!("{} for {name} is already {}'s", label(k), other.label()));
                continue;
            }
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        if keys.is_empty() && !explicit_none {
            continue;
        }
        for k in &keys {
            for c in CommandId::ALL {
                if *c != id && c.scope().overlaps(id.scope()) {
                    keymap.keys.entry(*c).or_default().retain(|x| x != k);
                }
            }
            claimed.push((*k, id));
        }
        keymap.keys.insert(id, keys);
    }
    Parsed::Keys { keymap, skipped }
}

/// serde's message without its own position.
fn reason(message: &str) -> String {
    let cut = message.rfind(" at line ").map_or(message, |at| &message[..at]);
    cut.to_owned()
}

/// The note under the page's title for skipped entries.
pub fn skipped_note(skipped: &[String]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let n = skipped.len();
    let head = if n == 1 { "1 entry was skipped".to_owned() } else { format!("{n} entries were skipped") };
    let mut listed: Vec<String> = skipped.iter().take(3).cloned().collect();
    if n > 3 {
        listed.push(format!("and {} more", n - 3));
    }
    Some(format!("keymap.json: {head}: {}.", listed.join("; ")))
}

/// A line under the page's title about the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// Entries left out (the note of [`skipped_note`]).
    Skipped(String),
    /// The file is not JSON of the right shape; the last keys read stay.
    Broken(String),
    /// The broken file was kept as `keymap.json.bak`, and a fresh one written.
    Backup,
    /// The last change could not be written.
    SaveFailed(String),
}

impl Note {
    pub fn message(&self) -> String {
        match self {
            Note::Skipped(text) => text.clone(),
            Note::Broken(why) => format!("keymap.json couldn't be read ({why}). The last shortcuts read are in use."),
            Note::Backup => "Your keymap.json had an error, so it was kept as keymap.json.bak.".to_owned(),
            Note::SaveFailed(reason) => format!("Couldn't save shortcuts: {reason}."),
        }
    }

    /// In the destructive tone.
    pub fn is_error(&self) -> bool {
        matches!(self, Note::SaveFailed(_))
    }
}

/// What reading the file found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// There is no file.
    Missing,
    /// Its text, and what it makes.
    Text { text: String, parsed: Parsed },
}

/// Reads `file`.
pub fn read(file: &Path) -> Read {
    match std::fs::read_to_string(file) {
        Ok(text) => {
            let parsed = parse(&text);
            Read::Text { text, parsed }
        }
        Err(_) => Read::Missing,
    }
}

/// Writes the keymap to `file`: a temporary file first, renamed over the
/// old one. The text written.
///
/// # Errors
///
/// Why it could not be written.
pub fn save(file: &Path, keymap: &Keymap) -> Result<String, String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = keymap.to_json();
    let temp = file.with_extension("json.tmp");
    crate::workspace::write_synced(&temp, text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, file).map_err(|e| e.to_string())?;
    Ok(text)
}

/// Where the keymap lives, beside `settings.json`.
pub fn file_beside(settings: &Path) -> std::path::PathBuf {
    settings.with_file_name("keymap.json")
}

/// Whether the group's rows or the fixed row match `query` (a space
/// separates words, all of which must match): the label, the group, the keys'
/// glyphs, their canonical text, or a modifier word the keys hold.
pub fn matches(query: &str, label_text: &str, group: &str, keys: &[Keystroke]) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    q.split_whitespace().all(|word| {
        if label_text.to_lowercase().contains(word) || group.to_lowercase().contains(word) {
            return true;
        }
        keys.iter().any(|k| {
            let m = k.modifiers;
            let by_modifier = match word {
                "cmd" | "command" => m.cmd,
                "shift" => m.shift,
                "option" | "alt" => m.alt,
                "ctrl" | "control" => m.ctrl,
                _ => false,
            };
            by_modifier || label(*k).to_lowercase().contains(word) || k.to_string().contains(word)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Keystroke {
        parse_key(s).unwrap()
    }

    #[test]
    fn every_default_parses_is_not_blocked_and_clashes_nowhere_in_its_scope() {
        let km = Keymap::default();
        for c in CommandId::ALL {
            for k in km.keys_of(*c) {
                assert_eq!(blocked(*k, c.scope()), None, "{} {}", c.id(), label(*k));
                assert_eq!(km.owner(*k, c.scope(), Some(*c)), None, "{} clashes on {}", c.id(), label(*k));
            }
        }
        let ids: std::collections::HashSet<_> = CommandId::ALL.iter().map(|c| c.id()).collect();
        assert_eq!(ids.len(), CommandId::ALL.len(), "ids are unique");
    }

    #[test]
    fn history_and_diff_may_share_a_key_but_global_may_not() {
        let km = Keymap::default();
        assert_eq!(km.keys_of(CommandId::HistoryDropStash), km.keys_of(CommandId::DiffDiscard));
        let mut km = Keymap::default();
        assert_eq!(km.assign(CommandId::Fetch, key("cmd+shift+p")), Err(Clash { with: CommandId::Pull }));
        assert_eq!(km.assign(CommandId::Fetch, key("cmd+j")), Ok(()));
        assert_eq!(km.first(CommandId::Fetch), Some(key("cmd+j")));
        // A global key clashes with a history one of the same key.
        assert_eq!(km.assign(CommandId::Fetch, key("down")), Err(Clash { with: CommandId::HistoryNext }));
    }

    #[test]
    fn labels_and_spoken_keys() {
        assert_eq!(label(key("mod+shift+f")), "⇧⌘F");
        assert_eq!(label(key("ctrl+alt+shift+cmd+f12")), "⌃⌥⇧⌘F12");
        assert_eq!(label(key("alt+mod+f")), "⌥⌘F");
        assert_eq!(label(key("mod+home")), "⌘Home");
        assert_eq!(labels(&[]), "None");
        assert_eq!(labels(&CommandId::HistoryFirst.defaults()), "⌘↑ Home");
        assert_eq!(spoken(key("mod+shift+f")), "Shift Command F");
        assert_eq!(spoken(key("ctrl+alt+shift+cmd+p")), "Control Option Shift Command P");
        assert_eq!(spoken(key("mod+backspace")), "Command Delete");
        assert_eq!(spoken(key("mod+=")), "Command Equals");
    }

    #[test]
    fn bindings_say_mod_for_command_alone() {
        assert_eq!(binding(key("cmd+shift+p")), "shift+mod+p");
        assert_eq!(binding(key("alt+cmd+f")), "alt+mod+f");
        assert_eq!(binding(key("ctrl+cmd+s")), "ctrl+cmd+s");
        assert_eq!(binding(key("cmd+=")), "mod+=");
        assert_eq!(binding(key("f5")), "f5");
        for c in CommandId::ALL {
            for k in c.defaults() {
                assert!(nsh_core::keymap::Keystroke::parse_with(&binding(k), true).is_ok_and(|p| p == k), "{}", c.id());
            }
        }
    }

    #[test]
    fn the_recorder_reads_physical_keys() {
        assert_eq!(key_of_code("KeyP"), Some(Key::Char('p')));
        assert_eq!(key_of_code("Digit1"), Some(Key::Char('1')));
        assert_eq!(key_of_code("Equal"), Some(Key::Char('=')));
        assert_eq!(key_of_code("ArrowUp"), Some(Key::Up));
        assert_eq!(key_of_code("F5"), Some(Key::F(5)));
        assert_eq!(key_of_code("ShiftLeft"), None);
        assert!(is_modifier_code("MetaLeft", ""));
        assert!(is_modifier_code("", "Shift"));
        assert_eq!(key_of_event("", "P"), Some(Key::Char('p')));
        assert_eq!(key_of_event("", "+"), Some(Key::Char('=')));
        assert_eq!(key_of_event("", "?"), Some(Key::Char('/')));
        assert_eq!(key_of_event("", "ArrowDown"), Some(Key::Down));
        assert_eq!(key_of_event("", " "), Some(Key::Char(' ')));
        assert_eq!(key_of_event("KeyP", "π"), Some(Key::Char('p')));
        assert_eq!(key_of_event("", "π"), None);
    }

    #[test]
    fn blocked_keys_say_why() {
        assert_eq!(blocked(key("cmd+q"), Scope::Global).as_deref(), Some("⌘Q can't be used: macOS keeps it to quit apps."));
        assert_eq!(blocked(key("cmd+c"), Scope::Global).as_deref(), Some("⌘C can't be used: it copies in every text field."));
        assert!(blocked(key("cmd+,"), Scope::Global).is_some());
        assert!(blocked(key("cmd+w"), Scope::Global).is_some());
        assert!(blocked(key("ctrl+enter"), Scope::Global).is_some());
        assert!(blocked(key("cmd+backspace"), Scope::Global).is_some(), "the sidebar's row removal");
        assert!(blocked(key("cmd+backspace"), Scope::History).is_none());
        assert!(blocked(key("escape"), Scope::Global).is_some());
        assert!(blocked(key("cmd+shift+p"), Scope::Global).is_none());
    }

    #[test]
    fn notes_for_keys_that_work_with_a_catch() {
        assert_eq!(note_for(CommandId::Fetch, key("k")).as_deref(), Some("K alone works only while you aren't typing in a field."));
        assert_eq!(note_for(CommandId::Fetch, key("f5")), None);
        assert_eq!(note_for(CommandId::Undo, key("cmd+u")).as_deref(), Some("⌘Z still undoes typing in text fields."));
        assert_eq!(note_for(CommandId::Redo, key("cmd+y")).as_deref(), Some("⇧⌘Z still redoes typing in text fields."));
        assert_eq!(note_for(CommandId::Undo, key("cmd+z")), None);
        assert_eq!(note_for(CommandId::DiffStage, key("s")), None, "a diff key is not global");
    }

    #[test]
    fn replace_takes_the_key_from_its_owner_and_reset_takes_it_back() {
        let mut km = Keymap::default();
        let lost = km.replace(CommandId::Palette, key("cmd+shift+p"));
        assert_eq!(lost, [CommandId::Pull]);
        assert!(km.keys_of(CommandId::Pull).is_empty());
        assert_eq!(km.changed(), 2);
        assert_eq!(km.reset_takes(CommandId::Pull), [CommandId::Palette]);
        km.reset(CommandId::Palette);
        km.reset(CommandId::Pull);
        assert_eq!(km, Keymap::default());
    }

    #[test]
    fn the_file_holds_only_what_differs_and_round_trips() {
        assert_eq!(Keymap::default().to_json(), "{}\n");
        let mut km = Keymap::default();
        km.replace(CommandId::Palette, key("cmd+shift+p"));
        km.assign(CommandId::Fetch, key("cmd+j")).unwrap();
        km.clear(CommandId::HistoryLast);
        let text = km.to_json();
        assert!(text.contains("\"view.command-palette\": \"shift+cmd+p\""), "{text}");
        assert!(text.contains("\"repository.pull\": null"), "{text}");
        assert!(text.contains("\"history.last\": null"), "{text}");
        let Parsed::Keys { keymap, skipped } = parse(&text) else { panic!("{text}") };
        assert_eq!(skipped, Vec::<String>::new());
        assert_eq!(keymap, km);
        let two = "{ \"history.first\": [\"cmd+up\", \"home\"], \"view.zoom-in\": \"Mod+Plus\" }";
        let Parsed::Keys { keymap, skipped } = parse(two) else { panic!() };
        assert!(skipped.is_empty());
        assert_eq!(keymap.keys_of(CommandId::ZoomIn), [key("cmd+=")]);
    }

    #[test]
    fn unknown_ids_and_bad_keys_are_listed_and_ignored() {
        let text = r#"{
            "view.palete": "cmd+j",
            "repository.fetch": "cmd+shft+f",
            "repository.push": "cmd+q",
            "repository.new-branch": "cmd+j",
            "repository.stash": ["cmd+j", "cmd+u"],
            "view.refresh": 7
        }"#;
        let Parsed::Keys { keymap, skipped } = parse(text) else { panic!() };
        assert_eq!(skipped.len(), 5, "{skipped:?}");
        assert!(skipped.iter().any(|s| s == "“view.palete” isn't a command"));
        assert!(skipped.iter().any(|s| s == "“cmd+shft+f” for Fetch isn't a key"));
        assert!(skipped.iter().any(|s| s == "⌘Q for Push can't be used"));
        // The earlier entry (the page's order) keeps ⌘J; the later is skipped.
        assert!(skipped.iter().any(|s| s == "⌘J for Stash Changes… is already New Branch…'s"), "{skipped:?}");
        assert_eq!(keymap.keys_of(CommandId::Fetch), CommandId::Fetch.defaults(), "default kept");
        assert_eq!(keymap.keys_of(CommandId::Push), CommandId::Push.defaults());
        assert_eq!(keymap.keys_of(CommandId::NewBranch), [key("cmd+j")]);
        assert_eq!(keymap.keys_of(CommandId::Stash), [key("cmd+u")]);
    }

    #[test]
    fn a_user_entry_takes_a_key_from_a_default() {
        let Parsed::Keys { keymap, skipped } = parse(r#"{ "view.command-palette": "shift+cmd+p" }"#) else { panic!() };
        assert!(skipped.is_empty());
        assert!(keymap.keys_of(CommandId::Pull).is_empty());
        assert_eq!(keymap.first(CommandId::Palette), Some(key("cmd+shift+p")));
    }

    #[test]
    fn broken_json_and_other_shapes_are_broken_not_defaults() {
        let Parsed::Broken(why) = parse("{\n  \"a\": 1\n  \"b\": 2\n}") else { panic!() };
        assert!(why.starts_with("line 3, column"), "{why}");
        assert!(matches!(parse("[1]"), Parsed::Broken(_)));
        assert!(matches!(parse("  "), Parsed::Keys { .. }), "an empty file is the defaults");
    }

    #[test]
    fn the_skipped_note_lists_three_then_counts() {
        assert_eq!(skipped_note(&[]), None);
        assert_eq!(skipped_note(&["a".into()]).as_deref(), Some("keymap.json: 1 entry was skipped: a."));
        let many: Vec<String> = (1..=7).map(|n| n.to_string()).collect();
        assert_eq!(skipped_note(&many).as_deref(), Some("keymap.json: 7 entries were skipped: 1; 2; 3; and 4 more."));
    }

    #[test]
    fn search_finds_by_name_group_glyphs_and_modifier_words() {
        let pull = [key("cmd+shift+p")];
        assert!(matches("pull", "Pull", "Repository", &pull));
        assert!(matches("repository", "Pull", "Repository", &pull));
        assert!(matches("⇧⌘P", "Pull", "Repository", &pull));
        assert!(matches("shift+cmd+p", "Pull", "Repository", &pull));
        assert!(matches("shift p", "Pull", "Repository", &pull));
        assert!(matches("cmd p", "Pull", "Repository", &pull));
        assert!(!matches("option", "Pull", "Repository", &pull));
        assert!(!matches("zz", "Pull", "Repository", &pull));
        assert!(matches("", "Pull", "Repository", &pull));
        assert!(!matches("push", "Pull", "Repository", &pull));
    }

    #[test]
    fn the_file_is_read_and_written_by_path() {
        let dir = std::env::temp_dir().join(format!("githago-keymap-{}", std::process::id()));
        let file = dir.join("keymap.json");
        assert_eq!(read(&file), Read::Missing);
        let mut km = Keymap::default();
        km.assign(CommandId::Fetch, key("cmd+j")).unwrap();
        let text = save(&file, &km).unwrap();
        let Read::Text { text: found, parsed: Parsed::Keys { keymap, .. } } = read(&file) else { panic!() };
        assert_eq!(found, text);
        assert_eq!(keymap, km);
        std::fs::remove_dir_all(&dir).ok();
    }
}
