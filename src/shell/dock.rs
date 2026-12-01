//! The open repository's actions, in a floating dock at the bottom centre
//! of the window (docs/design/dock.md): `[Undo Redo] [Fetch Pull Push]
//! [Branch Stash Pop] [Terminal GitHub] [Refresh]`, the toolbar the title
//! bar held before.

use nsh_core::prelude::*;

use crate::git::Remote;
use crate::prefs::prefs;
use crate::store::{Store, store};
use crate::ui::controls::{IconSize, busy_icon_button, dock_bar, dock_separator, hint_bound, tool_button, tool_button_why, with_hint};
use crate::ui::icons::Icon;
use crate::ui::theme::{dock as d, motion};

/// Where the dock sits along the bottom of the repository's area (the
/// window less the rail).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// Centred over the area; `over_pane` when it reaches over the side
    /// pane's divider (there is no room left of it).
    Centre { over_pane: bool },
    /// Its trailing edge `MARGIN` short of the side pane's divider, which
    /// is `right` from the area's trailing edge less the margin: centred,
    /// it would cover the divider.
    BeforeDivider { right: f32 },
}

impl Place {
    /// Whether the dock covers part of the side pane, whose lists then
    /// leave room under their last rows.
    pub fn over_pane(self) -> bool {
        matches!(self, Place::Centre { over_pane: true })
    }
}

/// The dock's place in an area `area` wide whose side pane's divider is
/// `divider` from its leading edge, the dock `dock` wide: centred while it
/// ends `MARGIN` short of the divider, else moved left to end there while
/// it starts `MARGIN` in, else centred over it all.
pub fn place(area: f32, divider: f32, dock: f32) -> Place {
    let end = f32::midpoint(area, dock);
    if end <= divider - d::MARGIN {
        Place::Centre { over_pane: false }
    } else if dock + 2.0 * d::MARGIN <= divider {
        Place::BeforeDivider { right: area - divider + d::MARGIN }
    } else {
        Place::Centre { over_pane: end > divider }
    }
}

/// The dock's place, shared with the panes under it: `area` and `pane`
/// are the repository area's width (once laid out) and the side pane's.
#[derive(Clone, Copy)]
pub struct Placement {
    width: Signal<Option<f32>>,
    pub place: Memo<Place>,
}

impl Placement {
    pub fn new(area: impl Fn() -> Option<f32> + 'static, pane: impl Fn() -> f32 + 'static) -> Self {
        let width = signal(None::<f32>);
        let place = computed(move || match (area(), width.get()) {
            (Some(a), Some(w)) => place(a, a - pane(), w),
            _ => Place::Centre { over_pane: false },
        });
        Self { width, place }
    }
}

/// The room a side pane's list leaves under its last row: the dock's
/// clearance while the dock covers the pane, else `rest`.
pub fn pane_clearance(rest: f32) -> impl Fn() -> Points + Copy + 'static {
    let place = use_context::<Placement>().map(|p| p.place);
    move || px(if place.is_some_and(|p| p.get().over_pane()) { d::CLEARANCE } else { rest })
}

/// A group of the dock's actions, 4 pt apart.
fn group(items: impl IntoIterator<Item = View>) -> View {
    view().flex_row().items_center().gap_1().children(items)
}

/// Whether HEAD's branch has an upstream (a force push needs one).
fn has_upstream(store: Store) -> bool {
    store.snapshot.with(|s| {
        let head = s.head.as_deref();
        s.local.iter().any(|r| Some(r.name.as_str()) == head && r.upstream.is_some() && !r.track.gone)
    })
}

/// Force push with lease (A14): counted from the last fetch, then a red
/// alert naming the branch, its upstream and the commits replaced; with
/// nothing to replace, a plain one for an ordinary push.
pub fn confirm_force_push(store: Store) {
    if store.busy.get_untracked() || !store.loaded.get_untracked() {
        return;
    }
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    spawn(async move {
        let counted = blocking(move || crate::operation::PushPlan::count(&root)).await.unwrap_or_else(|e| Err(e.to_string()));
        let plan = match counted {
            Ok(plan) => plan,
            Err(e) => {
                store.error.set(Some(e.into()));
                return;
            }
        };
        let commits = |n: usize| if n == 1 { "1 commit".to_owned() } else { format!("{n} commits") };
        let (branch, upstream) = (plan.branch.clone(), plan.upstream.clone());
        if plan.replaced == 0 {
            let alert = nsh_base::alert_dialog()
                .title(format!("Push {branch} to {upstream}?"))
                .description(format!("Nothing on {upstream} would be replaced: this is an ordinary push."))
                .cancel("cancel", "Cancel")
                .action("ok", "Push");
            if matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok")) {
                store.sync(Remote::Push);
            }
            return;
        }
        let alert = nsh_base::alert_dialog()
            .title(format!("Force push {branch} to {upstream}?"))
            .description(format!(
                "{upstream} has {} that {branch} doesn't. They are replaced by {branch}'s {}. If anyone pushed to {upstream} since your last fetch, the push is refused and nothing is lost.",
                commits(plan.replaced),
                plan.pushed
            ))
            .cancel("cancel", "Cancel")
            .destructive("ok", "Force push");
        if matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok")) {
            store.force_push(plan);
        }
    });
}

/// The Push button's menu (a right-click, ⌃↩): Push, and Force push with
/// lease….
fn push_menu(store: Store, at: Point<Points>) {
    use nsh_core::element::desktop::{MenuItem, popup_menu_at};
    let busy = store.busy.get_untracked() || !store.loaded.get_untracked();
    let rebasing = store.operation_untracked().is_some_and(|o| o.kind == crate::operation::Kind::Rebase);
    let waits = store.operation_untracked().map(|o| format!(" · finish or abort the {} first", o.noun()));
    let in_progress = waits.is_some();
    let upstream = untracked(|| has_upstream(store));
    let (head, up) = store.snapshot.with_untracked(|s| {
        let head = s.head.clone().unwrap_or_else(|| "HEAD".to_owned());
        let up = s.local.iter().find(|r| r.name == head).and_then(|r| r.upstream.clone());
        (head, up)
    });
    let push = match up {
        Some(up) => format!("Push {head} to {up}"),
        None => format!("Push {head}"),
    };
    // A menu item has no tooltip: a disabled one's reason is in its words.
    let push = if rebasing { format!("{push}{}", waits.clone().unwrap_or_default()) } else { push };
    let force = match &waits {
        Some(waits) => format!("Force push with lease{waits}"),
        None => "Force push with lease…".to_owned(),
    };
    let items = vec![
        MenuItem::new(push).shortcut("mod+p").disabled(busy || rebasing).on_select(move || store.sync(Remote::Push)),
        MenuItem::new(force).shortcut("mod+alt+p").disabled(busy || in_progress || !upstream).on_select(move || confirm_force_push(store)),
    ];
    let menu = popup_menu_at(items, at);
    spawn(async move {
        menu.await;
    });
}

/// The dock over the repository's area, `placement` saying where along
/// its bottom; `refresh` is put on its Refresh button, for the error bar's
/// Dismiss to give it the focus. It rises in as it is made (at once under
/// reduced motion), and takes no pointer outside its pill.
pub fn dock(refresh: ElementRef, placement: Placement) -> impl IntoElement {
    let place = placement.place;
    let width = placement.width;
    let right = move || match place.get() {
        Place::BeforeDivider { right } => right,
        Place::Centre { .. } => 0.0,
    };
    let arrive = motion().entering(motion::rise());
    view()
        .absolute()
        .left(px(0.0))
        .right(move || px(right()))
        .bottom(px(d::MARGIN))
        .flex_row()
        .justify_center()
        .style_when(move || matches!(place.get(), Place::BeforeDivider { .. }), Styled::justify_end)
        .pointer_events(nsh_core::PointerEvents::BoxNone)
        .child(actions(refresh).test_id("dock").bind_motion(&arrive).on_layout(move |b: &Bounds<Points>| {
            let w = Some(b.size.width.0);
            if width.get_untracked() != w {
                width.set(w);
            }
        }))
}

/// The dock's pill: the actions in their groups, the toolbar "Repository
/// actions" for screen readers.
fn actions(refresh: ElementRef) -> View {
    let store = store();
    let prefs = prefs();
    // A repository not read yet takes no action (Store::run_then).
    let busy = move || store.busy.get() || !store.loaded.get();
    // What would fight an operation in progress waits for it (A11): Pull,
    // New branch, Stash, Pop, Undo, Redo; Push during a rebase (HEAD is
    // detached).
    let in_progress = move || store.operation().is_some();
    let rebasing = move || store.operation().is_some_and(|o| o.kind == crate::operation::Kind::Rebase);
    // Their tooltips say why while one is: "· finish or abort the merge first".
    let waits = move || store.operation().map(|o| format!("finish or abort the {} first", o.noun()));
    // Actions with no handler yet are disabled, not presses that do nothing.
    let later = |glyph: Icon, label: &'static str| with_hint(tool_button(glyph, label, || {}).disabled(true), label);
    let tool = |glyph: Icon, label: &'static str, tip: &'static str, f: Box<dyn Fn()>, busy: Box<dyn Fn() -> bool>| {
        with_hint(tool_button(glyph, label, f).disabled(busy), tip)
    };
    let do_refresh = move || {
        store.refresh();
        store.refresh_hub();
    };
    // ⌘R, ⌘Z and ⇧⌘Z are the menu bar's (shell::menu_bar).
    let pull = move || prefs.get(|s| s.pull);
    let pull_tip = move || {
        SharedString::from(match waits() {
            Some(why) => format!("Pull{} (⇧⌘P) · {why}", pull().suffix()),
            None => format!("Pull{} (⇧⌘P)", pull().suffix()),
        })
    };
    let undo_label = move || SharedString::from(store.undo_label().unwrap_or_else(|| "Nothing to undo".to_owned()));
    let redo_label = move || SharedString::from(store.redo_label().unwrap_or_else(|| "Nothing to redo".to_owned()));
    let undo = tool_button_why(
        Icon::Undo,
        undo_label,
        "⌘Z",
        waits,
        move || busy() || in_progress() || store.undo_label().is_none(),
        move || store.undo(),
    );
    let redo = tool_button_why(
        Icon::Redo,
        redo_label,
        "⇧⌘Z",
        waits,
        move || busy() || in_progress() || store.redo_label().is_none(),
        move || store.redo(),
    );
    // Push, with its menu on a right-click or ⌃↩.
    let push_at = element_ref();
    let push_tip = move || {
        if rebasing() {
            return SharedString::from(format!("Push (⌘P) · {}", waits().unwrap_or_default()));
        }
        SharedString::from(if has_upstream(store) {
            "Push (⌘P) · right-click for Force push"
        } else {
            "Push (⌘P) · Force push needs an upstream"
        })
    };
    let push = view()
        .element_ref(&push_at)
        .tooltip(hint_bound(push_tip))
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key == "Enter" && m.ctrl && !m.cmd && !m.alt && !m.shift {
                spawn(async move {
                    if let Some(place) = push_at.measure().await {
                        push_menu(store, Point::new(place.page.x, place.page.y + place.frame.size.height));
                    }
                });
            }
        })
        .child(
            tool_button(Icon::Push, "Push", move || store.sync(Remote::Push))
                .disabled(move || busy() || rebasing())
                .on_context_menu(move |e: &ContextMenuEvent| push_menu(store, e.page_position)),
        );
    dock_bar(
        "Repository actions",
        [
            group([undo, redo]),
            dock_separator(),
            group([
                tool(Icon::Fetch, "Fetch", "Fetch (⇧⌘F)", Box::new(move || store.sync(Remote::Fetch)), Box::new(busy)),
                view().tooltip(hint_bound(pull_tip)).child(
                    tool_button(Icon::Pull, "Pull", move || store.sync(Remote::Pull(untracked(pull))))
                        .disabled(move || busy() || in_progress()),
                ),
                push,
            ]),
            dock_separator(),
            group([
                // ⇧⌘N, ⌥⌘S and ⇧⌥⌘S are the menu bar's (shell::menu_bar).
                tool_button_why(
                    Icon::Branch,
                    || SharedString::from("New branch"),
                    "⇧⌘N",
                    waits,
                    move || busy() || in_progress(),
                    move || {
                        super::branch_menu::ask_new_branch(store);
                    },
                ),
                tool_button_why(
                    Icon::Stash,
                    move || super::stash::stash_label(store),
                    "⌥⌘S",
                    waits,
                    move || busy() || in_progress() || store.change_count() == 0,
                    move || super::stash::ask_stash(store),
                ),
                tool_button_why(
                    Icon::Pop,
                    move || super::stash::pop_label(store),
                    "⇧⌥⌘S",
                    waits,
                    move || busy() || in_progress() || store.newest_stash().is_none(),
                    move || super::stash::pop_newest(store),
                ),
            ]),
            dock_separator(),
            group([
                later(Icon::Terminal, "Terminal"),
                tool(Icon::Github, "GitHub", "GitHub", Box::new(move || store.browse_github()), Box::new(|| false)),
            ]),
            dock_separator(),
            // Turns while a read the user or an operation started is in
            // flight (`Store.refreshing`): a watcher read plays nothing (A2).
            group([with_hint(
                busy_icon_button(Icon::Fetch, "Refresh", "Refreshing", IconSize::Md, move || store.refreshing.get(), do_refresh)
                    .element_ref(&refresh),
                "Refresh (⌘R)",
            )]),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::{Place, place};
    use crate::ui::theme::dock::MARGIN;

    #[test]
    fn the_dock_is_centred_while_it_clears_the_divider() {
        // 1440 less the rail: 1256 wide, the side pane 360 (divider at 896).
        assert_eq!(place(1256.0, 896.0, 430.0), Place::Centre { over_pane: false });
    }

    #[test]
    fn the_dock_moves_left_of_the_divider_rather_than_cover_it() {
        // 900 wide, the divider at 540: centred it would end at 665.
        let at = place(900.0, 540.0, 430.0);
        assert_eq!(at, Place::BeforeDivider { right: 900.0 - 540.0 + MARGIN });
        assert!(!at.over_pane());
    }

    #[test]
    fn without_room_left_of_the_divider_it_is_centred_over_everything() {
        let at = place(700.0, 400.0, 430.0);
        assert_eq!(at, Place::Centre { over_pane: true });
        assert!(at.over_pane());
    }
}
