//! A file's menu (docs/design/finding-things.md, section 2): File History
//! and Blame, then Open in Editor and Copy Path. On a change row and a
//! commit's file row (a right-click, ⌃↩), after a conflicted file's own
//! items, and on the diff header's [⋯].

use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;

use crate::find;
use crate::keymap::CommandId;
use crate::settings::FileDisplay;
use crate::store::{Lens, Store};

/// Whether `path` has been committed: an untracked or newly added file
/// has no history and no blame yet.
pub fn committed(store: Store, path: &str) -> bool {
    let change = store.snapshot.with_untracked(|s| find::change_of(&s.staged, &s.unstaged, path));
    !find::never_committed(change)
}

/// The four items for `path`. A file never committed says so in its
/// disabled items' words, as a menu item has no tooltip.
pub fn items(store: Store, path: &str, committed: bool) -> Vec<MenuItem> {
    let (history, blame) =
        if committed { ("File History", "Blame") } else { ("File History · not committed yet", "Blame · not committed yet") };
    let (p1, p2, p3, p4) = (path.to_owned(), path.to_owned(), path.to_owned(), path.to_owned());
    vec![
        super::keys::menu_shortcut(MenuItem::new(history), CommandId::FileHistory)
            .disabled(!committed)
            .on_select(move || store.open_file(p1.clone(), Lens::History)),
        super::keys::menu_shortcut(MenuItem::new(blame), CommandId::Blame)
            .disabled(!committed)
            .on_select(move || store.open_file(p2.clone(), Lens::Blame)),
        MenuItem::separator(),
        MenuItem::new("Open in Editor").on_select(move || store.open_in_editor(&p3)),
        MenuItem::new("Copy Path").on_select(move || {
            drop(set_clipboard_text(p4.clone()));
        }),
    ]
}

/// The file view's [⋯] on the History lens: Diff, Full File and File with
/// the chosen one checked and their keys, then the file's own items
/// (docs/design/file-display.md §2.3).
fn file_view_items(store: Store, path: &str) -> Vec<MenuItem> {
    let now = store.file_display();
    let mut items: Vec<MenuItem> = [
        (FileDisplay::Diff, CommandId::DiffDisplayDiff),
        (FileDisplay::Full, CommandId::DiffDisplayFull),
        (FileDisplay::File, CommandId::DiffDisplayFile),
    ]
    .into_iter()
    .map(|(d, id)| {
        super::keys::menu_shortcut(MenuItem::new(d.menu_name()).checked(now == d), id).on_select(move || store.set_file_display(d))
    })
    .collect();
    items.push(MenuItem::separator());
    items.extend(self::items(store, path, committed(store, path)));
    items
}

/// Opens the file view's menu for `path` under the element `under`: the
/// display modes first on the History lens.
pub fn open_under_file(store: Store, path: String, under: ElementRef) {
    let history = store.inspect().open.with_untracked(|o| o.as_ref().is_some_and(|o| o.lens == Lens::History));
    if !history {
        open_under(store, path, under);
        return;
    }
    spawn(async move {
        if let Some(place) = under.measure().await {
            let at = Point::new(place.page.x, place.page.y + place.frame.size.height);
            let menu = popup_menu_at(file_view_items(store, &path), at);
            menu.await;
        }
    });
}

/// Opens `path`'s menu at `at` (the window's coordinates).
pub fn open(store: Store, path: &str, at: Point<Points>) {
    let menu = popup_menu_at(items(store, path, committed(store, path)), at);
    spawn(async move {
        menu.await;
    });
}

/// Opens `path`'s menu under the element `under` (⌃↩, a [⋯] button).
pub fn open_under(store: Store, path: String, under: ElementRef) {
    spawn(async move {
        if let Some(place) = under.measure().await {
            open(store, &path, Point::new(place.page.x, place.page.y + place.frame.size.height));
        }
    });
}
