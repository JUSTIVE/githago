//! A file's menu (docs/design/finding-things.md, section 2): File History
//! and Blame, then Open in Editor and Copy Path. On a change row and a
//! commit's file row (a right-click, ⌃↩), after a conflicted file's own
//! items, and on the diff header's [⋯].

use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;

use crate::find;
use crate::keymap::CommandId;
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
