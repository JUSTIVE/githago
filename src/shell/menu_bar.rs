//! The macOS menu bar (`commands::menu_bar`), set in an effect so its
//! labels and enabled states follow the window. Each shortcut has one
//! owner: the menu. Where no menu bar shows (headless runs), the same keys
//! are bound in the window, with the same enabled states.

use nsh_core::desktop::MenuRole;
use nsh_core::element::desktop::{MenuItem, set_application_menu};
use nsh_core::prelude::*;

use crate::commands::{self, Command, FileSubject, Item, MenuState, OpMenu, Role};
use crate::git::Remote;
use crate::prefs::{Prefs, prefs};
use crate::ui::controls::editing;
use crate::ui::theme::zoom;
use crate::workspace::{Workspace, workspace};

/// The file File History and Blame would act on (tracked): the file view's,
/// else a single file's diff.
pub(super) fn file_subject(store: crate::store::Store) -> Option<FileSubject> {
    if let Some(open) = store.inspect().open.get() {
        return Some(FileSubject { path: open.path, committed: true });
    }
    let source = store.diff.get()?;
    let path = source.path()?.to_owned();
    let committed = match source {
        crate::git::DiffSource::Unstaged(_) | crate::git::DiffSource::Staged(_) | crate::git::DiffSource::Untracked(_) => {
            let change = store.snapshot.with(|s| crate::find::change_of(&s.staged, &s.unstaged, &path));
            !crate::find::never_committed(change)
        }
        _ => true,
    };
    Some(FileSubject { path, committed })
}

/// What the menus follow, now (tracked).
pub(super) fn state(ws: Workspace, prefs: Prefs) -> MenuState {
    let store = ws.current().map(|r| r.store);
    let active = ws.active.get();
    MenuState {
        settings_shown: prefs.shown.get(),
        repository: store.is_some(),
        // Not read yet counts as busy: nothing may act on it (Store::run_then).
        busy: store.is_some_and(|s| s.busy.get() || !s.loaded.get()),
        dialog: store.is_some_and(|s| s.prompt.with(Option::is_some)),
        editing: editing(),
        undo: store.and_then(|s| s.undo_label()),
        redo: store.and_then(|s| s.redo_label()),
        tabs: ws.repos.with(|r| {
            r.iter()
                .map(|r| {
                    (
                        r.store.dir.with(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
                        Some(r.id) == active,
                    )
                })
                .collect()
        }),
        recent: ws.recent.with(|r| commands::recent_labels(r, std::env::var_os("HOME").map(std::path::PathBuf::from).as_deref())),
        rail_collapsed: prefs.get(|s| s.rail_collapsed),
        zoom: commands::Zoom(prefs.get(|s| s.zoom)),
        pull: prefs.get(|s| s.pull),
        changes: store.map_or(0, |s| s.change_count()),
        newest_stash: store.and_then(|s| s.newest_stash()).map(|s| s.label()),
        upstream: store.is_some_and(|s| s.snapshot.with(|s| s.local.iter().any(|r| r.is_head && r.upstream.is_some() && !r.track.gone))),
        operation: store.and_then(|s| {
            let op = s.operation()?;
            let name = match op.kind {
                crate::operation::Kind::Merge => "Merge",
                crate::operation::Kind::Rebase => "Rebase",
                crate::operation::Kind::CherryPick => "Cherry-Pick",
                crate::operation::Kind::Revert => "Revert",
                crate::operation::Kind::Am => "Patch Series",
                crate::operation::Kind::Stash => "Stash Apply",
                crate::operation::Kind::Conflicts => return None,
            };
            Some(OpMenu {
                name: name.to_owned(),
                done: op.done_only(),
                resolved: s.conflicted() == 0,
                skip: op.skippable(),
                abort: op.abortable(),
                rebase: op.kind == crate::operation::Kind::Rebase,
            })
        }),
        file: store.and_then(file_subject),
    }
}

/// Carries out `command`.
pub fn run(ws: Workspace, prefs: Prefs, command: Command) {
    let store = ws.current().map(|r| r.store);
    match command {
        Command::Settings => prefs.open(),
        Command::OpenRepository => ws.ask_open(),
        Command::OpenRecent(n) => {
            if let Some(dir) = ws.recent.with_untracked(|r| r.get(n).cloned()) {
                prefs.leave();
                ws.open_recent(dir);
            }
        }
        Command::ClearRecent => ws.clear_recent(),
        Command::ToggleRail => prefs.update(|s| s.rail_collapsed = !s.rail_collapsed),
        Command::ZoomIn => prefs.zoom_by(zoom::bigger),
        Command::ZoomOut => prefs.zoom_by(zoom::smaller),
        Command::ActualSize => prefs.zoom_to(zoom::DEFAULT),
        Command::CloseRepository => {
            if let Some(id) = ws.active.get_untracked() {
                ws.close(id);
            }
        }
        Command::CloseSettings => prefs.close(),
        Command::Undo => store.into_iter().for_each(|s| s.undo()),
        Command::Redo => store.into_iter().for_each(|s| s.redo()),
        Command::Refresh => {
            if let Some(s) = store {
                s.refresh();
                s.refresh_hub();
            }
        }
        Command::Fetch => store.into_iter().for_each(|s| s.sync(Remote::Fetch)),
        Command::Pull => store.into_iter().for_each(|s| s.sync(Remote::Pull(prefs.values.with_untracked(|v| v.pull)))),
        Command::Push => store.into_iter().for_each(|s| s.sync(Remote::Push)),
        Command::ForcePush => store.into_iter().for_each(super::dock::confirm_force_push),
        Command::ContinueOp => store.into_iter().for_each(|s| s.continue_op()),
        Command::SkipOp => store.into_iter().for_each(super::confirm_skip),
        Command::AbortOp => store.into_iter().for_each(super::confirm_abort),
        Command::NewBranch => store.into_iter().for_each(super::branch_menu::ask_new_branch),
        Command::StashChanges => store.into_iter().for_each(super::stash::ask_stash),
        Command::PopStash => store.into_iter().for_each(super::stash::pop_newest),
        Command::ShowTab(n) => {
            prefs.leave();
            ws.show_nth(n);
        }
        Command::Palette => super::palette::toggle(),
        Command::SearchHistory => {
            if let Some(s) = store {
                if s.search().open.get_untracked() && s.search().field_focused.with(|f| *f) {
                    s.close_search();
                } else {
                    s.open_search();
                }
            }
        }
        Command::FileHistory | Command::Blame => {
            let lens = if command == Command::Blame { crate::store::Lens::Blame } else { crate::store::Lens::History };
            if let Some(s) = store
                && let Some(file) = untracked(|| file_subject(s)).filter(|f| f.committed)
            {
                s.open_file(file.path, lens);
            }
        }
        Command::Insights => store.into_iter().for_each(|s| {
            if s.insights().open.get_untracked() {
                s.close_insights();
            } else {
                s.open_insights();
            }
        }),
        Command::GitDocs => drop(open_url(commands::GIT_DOCS)),
        Command::GhManual => drop(open_url(commands::GH_MANUAL)),
    }
}

fn role(role: Role) -> MenuRole {
    match role {
        Role::About => MenuRole::About,
        Role::Hide => MenuRole::Hide,
        Role::HideOthers => MenuRole::HideOthers,
        Role::ShowAll => MenuRole::ShowAll,
        Role::Quit => MenuRole::Quit,
        Role::Undo => MenuRole::Undo,
        Role::Redo => MenuRole::Redo,
        Role::Cut => MenuRole::Cut,
        Role::Copy => MenuRole::Copy,
        Role::Paste => MenuRole::Paste,
        Role::SelectAll => MenuRole::SelectAll,
        Role::Minimize => MenuRole::Minimize,
        Role::Zoom => MenuRole::Zoom,
        Role::FullScreen => MenuRole::ToggleFullScreen,
    }
}

fn item(ws: Workspace, prefs: Prefs, entry: Item) -> MenuItem {
    match entry {
        Item::Separator => MenuItem::separator(),
        Item::Role(r) => MenuItem::role(role(r)),
        Item::Submenu { label, items } => MenuItem::submenu(label, items.into_iter().map(|i| item(ws, prefs, i)).collect::<Vec<_>>()),
        Item::Action { label, shortcut, command, enabled, checked, not_editing } => {
            let mut m = MenuItem::new(label).disabled(!enabled).on_select(move || run(ws, prefs, command));
            if let Some(keys) = shortcut {
                m = m.shortcut(keys);
            }
            if not_editing {
                m = m.shortcut_when(nsh_core::keymap::When::NotEditing);
            }
            if let Some(c) = checked {
                m = m.checked(c);
            }
            m
        }
    }
}

/// Sets the menu bar, and binds its keys where there is none.
pub fn menu_bar() {
    let ws = workspace();
    let prefs = prefs();
    // ⌘+ is ⇧⌘=, which the Zoom In item's ⌘= does not match. Like the
    // items, it acts in a text field too, and with a dialog up: the zoom is
    // the window's.
    on_key_with("mod+shift+=", KeyOptions { when: nsh_core::keymap::When::Always, ..KeyOptions::default() }, move |_| {
        run(ws, prefs, Command::ZoomIn);
    });
    if is_desktop() {
        effect(move || {
            let menus = commands::menu_bar(&state(ws, prefs));
            set_application_menu(
                menus
                    .into_iter()
                    .map(|m| MenuItem::submenu(m.title, m.items.into_iter().map(|i| item(ws, prefs, i)).collect::<Vec<_>>()))
                    .collect::<Vec<_>>(),
            );
        });
        return;
    }
    // Every key the menus can have (nine tabs), each looked up again when
    // pressed: it acts only while its item is enabled.
    let all = MenuState { tabs: vec![(String::new(), false); 9], ..MenuState::default() };
    let mut keys: Vec<(&'static str, bool)> = Vec::new();
    for (k, _, _, not_editing) in commands::shortcuts(&commands::menu_bar(&all)) {
        if !keys.iter().any(|(seen, _)| *seen == k) {
            keys.push((k, not_editing));
        }
    }
    for (k, not_editing) in keys {
        // The zoom keys are not editing keys: they work in a text field.
        let zoom_key = matches!(k, "mod+0" | "mod+=" | "mod+-");
        let when = if not_editing {
            nsh_core::keymap::When::NotEditing
        } else if zoom_key {
            nsh_core::keymap::When::Always
        } else {
            nsh_core::keymap::When::Auto
        };
        on_key_with(k, KeyOptions { when, ..KeyOptions::default() }, move |_| {
            let menus = untracked(|| commands::menu_bar(&state(ws, prefs)));
            let found = commands::shortcuts(&menus).into_iter().find(|(key, ..)| *key == k);
            if let Some((_, command, true, _)) = found {
                run(ws, prefs, command);
            }
        });
    }
}
