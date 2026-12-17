//! Shared element flights (docs/design/shared-element-transitions.md): the
//! keys that pair a view that leaves with a view that comes in the same
//! commit, so nsh moves the new one from where the old one showed.
//!
//! The rules (the design's R1 to R5, modelled in `specs/SharedFlight.tla`):
//!
//! - Only between views: a view is keyed so it can *leave* as another is
//!   made, never to be moved within the pane that stays.
//! - Keys carry the repository: `{repo}/lead/{path}` for the header's
//!   leading group, `{repo}/open/{path}` for a file's name.
//! - A view that flies is unkeyed from the next frame, so released
//!   mid-flight it pairs with nothing and the new view appears at rest
//!   (one snap, never a flight from a stale frame). The leading group is
//!   keyed again once settled; the name never is.
//! - Nothing is keyed under reduced motion.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use nsh_core::time::{Instant, now};

use nsh_core::prelude::*;

use crate::git::DiffSource;
use crate::store::Store;
use crate::ui::theme::motion;

/// Debug builds: `GITHAGO_FLIGHT=off` makes no keys and no twins, the
/// baseline of the measurements.
pub fn off() -> bool {
    cfg!(debug_assertions) && std::env::var("GITHAGO_FLIGHT").is_ok_and(|v| v == "off")
}

/// Whether views fly at all now: not under reduced motion, not switched
/// off. Read as a view is made.
pub fn on() -> bool {
    !off() && !reduce_motion()
}

/// The repository's name in keys: its folder.
pub fn repo_id(store: Store) -> String {
    store.dir.with(|d| d.display().to_string())
}

/// The key of the leading group (Back, folder, name, origin) of `path`'s
/// header in `repo`.
pub fn lead_key(repo: &str, path: &str) -> Arc<str> {
    Arc::from(format!("{repo}/lead/{path}"))
}

/// The key of a file's name: `path` in `repo`, with what kind of diff it
/// opens when the file may be listed on two sides of the index.
pub fn open_key(repo: &str, path: &str, side: &str) -> Arc<str> {
    Arc::from(format!("{repo}/open/{path}{side}"))
}

/// What a diff's name key adds to the path: the work tree's lists show a
/// file on each side it changed on, and the row pressed is the one that
/// flies.
pub fn side_of(source: &DiffSource) -> &'static str {
    match source {
        DiffSource::Unstaged(_) => "@unstaged",
        DiffSource::Staged(_) => "@staged",
        DiffSource::Untracked(_) => "@untracked",
        DiffSource::Conflict(_) => "@conflict",
        DiffSource::Commit { .. } | DiffSource::Stash { .. } | DiffSource::AgainstWorkTree(_) => "",
    }
}

/// The name key a diff of `source` is the destination of.
pub fn name_key_of(repo: &str, source: &DiffSource) -> Option<Arc<str>> {
    source.path().map(|p| open_key(repo, p, side_of(source)))
}

/// What the probe reads of the panes a flying view is in, once it is laid
/// out: awaited in a task.
pub type Reading = std::pin::Pin<Box<dyn std::future::Future<Output = String>>>;

/// How long a view that is gone still counts as shown, in milliseconds.
pub const GRACE_MS: f64 = 100.0;

/// A view in the registry: its id, key and, once gone, when it went.
type Shown = (u64, Arc<str>, Option<Instant>);

thread_local! {
    /// The keyed views at rest, laid out: what a pane being made can count
    /// on to pair with. (id, key, when it went.)
    static SHOWN: RefCell<Vec<Shown>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// Whether a keyed view rests under `key` now (a twin in a row, the
/// leading group of a header): a flight will run if the pane that comes
/// in is keyed the same.
pub fn shown(key: &str) -> bool {
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        purge(&mut s);
        s.iter().any(|(_, k, _)| &**k == key)
    })
}

/// Drops the views gone longer than [`GRACE_MS`] ago, so the registry holds
/// only what may still be paired with however rarely [`shown`] is asked.
fn purge(s: &mut Vec<Shown>) {
    let at = now();
    s.retain(|e| e.2.is_none_or(|gone| at.saturating_duration_since(gone).as_secs_f64() * 1000.0 <= GRACE_MS));
}

/// One keyed view's place in the registry and in the probe.
#[derive(Clone, Copy)]
pub struct Site {
    id: u64,
    me: ElementRef,
}

impl Site {
    pub fn new() -> Self {
        Self { id: NEXT.with(|n| n.replace(n.get() + 1)), me: element_ref() }
    }

    /// The view's handle: put it on the keyed view.
    pub fn me(self) -> ElementRef {
        self.me
    }

    /// The view is keyed and laid out (`Some`) or not.
    fn show(self, key: Option<Arc<str>>) {
        SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            s.retain(|e| e.0 != self.id);
            if let Some(key) = key {
                s.push((self.id, key, None));
            }
        });
        #[cfg(debug_assertions)]
        if !SHOWN.with(|s| s.borrow().iter().any(|e| e.0 == self.id)) {
            crate::flight_probe::unrest(self.id);
        }
    }

    /// A keyed view was made (debug: the probe notes the move nsh makes).
    /// `ancestors` reads the motion every view it is in plays, once the
    /// view is laid out.
    #[allow(unused_variables)]
    pub fn arrive(self, kind: &'static str, key: Option<Arc<str>>, ancestors: impl FnOnce() -> Reading + 'static) {
        #[cfg(debug_assertions)]
        if let Some(key) = key {
            use crate::flight_probe as probe;
            let Some(start) = probe::source(self.id, &key) else {
                return;
            };
            let (t0, me) = (probe::ms(), self.me);
            spawn(async move {
                // The view is in the tree after the commit that makes it.
                next_frame().await;
                let Some(m) = me.measure().await else {
                    return;
                };
                let ancestors = ancestors().await;
                let target = probe::Frame { x: m.page.x.0, y: m.page.y.0, w: m.frame.size.width.0, h: m.frame.size.height.0 };
                if start != target {
                    probe::moved(probe::Move { key: key.to_string(), kind, start, target, t0, settle_ms: motion::flight_ms(), ancestors });
                }
            });
        }
    }

    /// The view was laid out at rest under `key` (debug: its frame is what
    /// a view made with the same key would start from).
    #[allow(unused_variables)]
    fn laid(self, key: Option<Arc<str>>) {
        #[cfg(debug_assertions)]
        if let Some(key) = key {
            use crate::flight_probe as probe;
            let (id, me) = (self.id, self.me);
            spawn(async move {
                let Some(m) = me.measure().await else {
                    return;
                };
                probe::rest(id, key, probe::Frame { x: m.page.x.0, y: m.page.y.0, w: m.frame.size.width.0, h: m.frame.size.height.0 });
            });
        }
    }

    /// The view goes. It still counts for a moment ([`GRACE_MS`]): the pane
    /// that comes in as it leaves checks for it in the same flush, whichever
    /// of the two the flush handles first.
    fn gone(self) {
        SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            purge(&mut s);
            for e in s.iter_mut().filter(|e| e.0 == self.id) {
                e.2.get_or_insert_with(now);
            }
        });
        #[cfg(debug_assertions)]
        crate::flight_probe::gone(self.id);
    }
}

/// Keeps `site` in the registry while `key` is `Some`, the view is laid out
/// and `rested` (it is not flying: a view that flies is no source, R4), and
/// out of it otherwise; returns what to give the view's `on_layout`.
pub fn track(site: Site, key: Memo<Option<Arc<str>>>, rested: Signal<bool>) -> impl Fn(&Bounds<Points>) + 'static {
    let laid = signal(false);
    effect(move || {
        let key = key.get();
        let shown = laid.get() && rested.get();
        site.show(if shown { key.clone() } else { None });
        if shown {
            site.laid(key);
        }
    });
    cleanup(move || site.gone());
    move |_: &Bounds<Points>| {
        if !laid.get_untracked() {
            laid.set(true);
        }
        if rested.get_untracked() {
            site.laid(key.get_untracked());
        }
    }
}

/// A shared element's key over its life: `keyed` is `true` as it is made
/// (so it pairs with the view that leaves in that commit), `false` from the
/// next frame while it flies, and with `settle` `true` again once the flight
/// is over. `rested` is `true` only once it has settled. Neither is ever
/// `true` when nothing flies.
#[derive(Clone, Copy)]
pub struct Life {
    pub keyed: Signal<bool>,
    pub rested: Signal<bool>,
}

pub fn life(settle: bool) -> Life {
    let life = Life { keyed: signal(on()), rested: signal(false) };
    if life.keyed.get_untracked() {
        spawn(async move {
            next_frame().await;
            life.keyed.set(false);
            if settle {
                // The flight is over a moment after nsh settles it.
                set_timeout(Duration::from_secs_f32((motion::flight_ms() + 60.0) / 1000.0), move || {
                    life.rested.set(true);
                    life.keyed.set(true);
                });
            }
        });
    }
    life
}

/// The header's leading group: Back, the path and its origin, one view
/// that moves as one (T7, T8, T16). `path` is the file it shows, `fold`
/// whether the header is folded (its gap is 4, else 8), `ancestors` what
/// the probe says of the motion above it.
pub fn lead(
    store: Store,
    path: impl Fn() -> Option<String> + 'static,
    fold: impl Fn() -> bool + 'static,
    ancestors: impl FnOnce() -> Reading + 'static,
) -> View {
    let enabled = on();
    let repo = repo_id(store);
    let life = life(true);
    let key = computed(move || {
        if !enabled || !life.keyed.get() {
            return None;
        }
        path().map(|p| lead_key(&repo, &p))
    });
    let site = Site::new();
    let laid = track(site, key, life.rested);
    site.arrive("lead", key.get_untracked(), ancestors);
    view()
        .flex_row()
        .items_center()
        .flex_shrink(1.0)
        .min_w(px(0.0))
        .style_with(move |s| s.gap(crate::ui::theme::zpx(if fold() { 4.0 } else { 8.0 })))
        .element_ref(&site.me())
        .on_layout(laid)
        .shared_element(move || key.get())
        .shared_transition(Some(motion::flight()))
}

/// A file's name that flies (T4, T5, T6, T11): the key it carries in the
/// commit its header is made, if a twin of the file's row is on show.
#[derive(Clone)]
pub struct NameFlight {
    pub key: Arc<str>,
    pub ancestors: Rc<dyn Fn() -> Reading>,
}

impl NameFlight {
    /// The flight of `key` if a twin keyed so is mounted and laid out, and
    /// nothing is switched off. Taken as a header is made.
    pub fn of(key: Option<Arc<str>>, ancestors: impl Fn() -> Reading + 'static) -> Option<Self> {
        let key = key.filter(|k| on() && shown(k))?;
        Some(Self { key, ancestors: Rc::new(ancestors) })
    }

    /// `name`, the file's name in Heading, as a view that carries the key
    /// for one commit only.
    pub fn wrap(&self, name: impl IntoElement) -> View {
        let life = life(false);
        let first = Some(self.key.clone());
        let key = computed(move || if life.keyed.get() { first.clone() } else { None });
        let site = Site::new();
        let laid = track(site, key, life.rested);
        let ancestors = self.ancestors.clone();
        site.arrive("name", key.get_untracked(), move || ancestors());
        view()
            .flex_shrink_0()
            .element_ref(&site.me())
            .on_layout(laid)
            .shared_element(move || key.get())
            .shared_transition(Some(motion::flight()))
            .child(name)
    }
}

/// How a pane comes in, now that a view of it may fly in
/// (docs/design/shared-element-transitions.md, 4 and 7.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry {
    /// Nothing flies (reduced motion, `GITHAGO_FLIGHT=off`): the entrance
    /// the app had before, whatever it was.
    Today,
    /// Flights are on but none runs here: the pane slides in from the
    /// trailing edge, as it always did.
    Slide,
    /// A file's name flies in from its row (T4 to T6, T11): the pane's root
    /// plays nothing, and its parts and body fade where they are.
    Fly,
    /// The leading group flies (T7, T8), or the same diff comes back: the
    /// pane's root plays nothing, its body stays still.
    Rest,
    /// As `Rest`, its body fading in place (a work-tree diff, which may
    /// have changed).
    RestFade,
}

impl Entry {
    /// Whether the header's other parts (Back, folder, origin, tail) fade in.
    pub fn fades_parts(self) -> bool {
        self == Self::Fly
    }

    /// Whether the body fades in place.
    pub fn fades_body(self) -> bool {
        matches!(self, Self::Fly | Self::RestFade)
    }

    /// What a view of the pane is under at its first frame, for the probe:
    /// the pane's own opacity and translation. A flying view must have none.
    pub fn ancestors(self, pane: &str, today: (f32, f32)) -> String {
        let (opacity, translate) = match self {
            Self::Today => today,
            Self::Slide => (0.0, motion::travel()),
            Self::Fly | Self::Rest | Self::RestFade => (1.0, 0.0),
        };
        format!("{pane} opacity={opacity:.2} translate={translate:.1}")
    }
}

/// The pane's own motion as it is at the first frame, read from its values
/// (not from what the entry intends): what a view in it would be carried by.
pub fn read(pane: &'static str, m: Motion) -> Reading {
    Box::pin(async move {
        let opacity = m.value(MotionChannel::Opacity).value().await;
        let translate = m.value(MotionChannel::TranslateX).value().await;
        format!("{pane} opacity={opacity:.2} translate={translate:.1} (read)")
    })
}

/// What the probe says of a pane it cannot read (its entrance is a motion
/// that plays, with no value of its own to ask): what the entry makes it.
pub fn intended(entry: Entry, pane: &'static str, today: (f32, f32)) -> Reading {
    let line = entry.ancestors(pane, today);
    Box::pin(async move { format!("{line} (by construction)") })
}

/// The view a pane's part is, fading in on its own when the pane flies
/// (its root plays nothing, so nothing carries the flying element).
pub fn fade_in<T: Element>(v: T, on: bool) -> T {
    if on { v.bind_motion(&motion().entering(motion::fade())) } else { v }
}

/// Whether the keyboard's focus is in the row `row` (made with the cell):
/// with the pointer on the row (which the row hears itself), what its twin
/// is mounted on. The caller's `row` is the element ref the row carries.
/// Its own signal, apart from the pointer's: the pointer leaving a focused
/// row must not take its twin away, nor the focus leaving a hovered one.
pub fn arming(row: ElementRef) -> Signal<bool> {
    let focused = signal(false);
    row.on_focus_in(move || focused.set(true));
    row.on_focus_out(move || focused.set(false));
    focused
}

/// Whether a list of `files` is too long for its names to fly: nsh lifts
/// the destination's views above the panes beside it as a flight starts,
/// and on a changeset of thousands of files (crepe's 1,610) that costs a
/// frame of main-thread work, which a press must never cost. Such a diff
/// comes in as a slide.
pub fn crowded(files: usize) -> bool {
    files > CROWDED
}

/// The most files a list may hold and still fly. Provisional: crepe's
/// 179-file commit read its first frame about 60 ms later with flights on
/// (median of five pairs, but at a load average of 12 to 44), so the cut
/// sits well under it until a quiet machine says otherwise
/// (docs/design/shared-element-transitions.md, Results).
pub const CROWDED: usize = 100;

/// A twin of a file's name (docs/design/shared-element-transitions.md, 3.2,
/// 4): where a row of a list is a source for the diff header's name. It is
/// mounted only while nothing is open over the history (so opening a diff
/// releases it in the commit that makes the header) and the list is not
/// `crowded`.
///
/// It is a source only: its key is set a frame after it is made and again
/// a frame after every change of it, never in the commit that makes it, so
/// a twin that is made or re-keyed as another is released (the commit pane
/// made again for the next commit, Insights opening) pairs with nothing and
/// nothing is moved or lifted (specs/SharedFlightTwins.tla).
pub fn twin(
    store: Store,
    key: impl Fn() -> Option<Arc<str>> + 'static,
    name: Rc<dyn Fn() -> SharedString>,
    insights: bool,
    crowd: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    let enabled = on();
    let idle = computed(move || {
        enabled
            && !crowd()
            && store.diff.with(Option::is_none)
            && store.inspect().open.with(Option::is_none)
            && (insights || !store.insights().open.get())
    });
    let key = Rc::new(key);
    when(
        move || idle.get(),
        move || {
            let key = key.clone();
            let raw = computed(move || key());
            // `keyed` is false in the commit the twin is made or re-keyed in.
            let keyed = signal(false);
            let turn = Rc::new(Cell::new(0u32));
            effect(move || {
                raw.get();
                keyed.set(false);
                let at = turn.get().wrapping_add(1);
                turn.set(at);
                let turn = turn.clone();
                spawn(async move {
                    next_frame().await;
                    if turn.get() == at {
                        keyed.set(true);
                    }
                });
            });
            let key = computed(move || if keyed.get() { raw.get() } else { None });
            let site = Site::new();
            let laid = track(site, key, signal(true));
            crate::ui::controls::flight_twin(move || key.get(), name.clone(), site.me(), laid)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_past_the_cut_is_crowded() {
        assert!(!crowded(CROWDED) && crowded(CROWDED + 1) && crowded(179) && crowded(1610), "crepe's big commits slide in");
    }

    #[test]
    fn keys_carry_the_repository_and_the_file() {
        assert_ne!(lead_key("/a", "x.rs"), lead_key("/b", "x.rs"), "another tab's file never pairs");
        assert_ne!(lead_key("/a", "x.rs"), lead_key("/a", "y.rs"));
        assert_ne!(open_key("/a", "x.rs", ""), lead_key("/a", "x.rs"), "a name and a leading group are two elements");
        assert_eq!(&*open_key("/a", "src/x.rs", ""), "/a/open/src/x.rs");
    }

    #[test]
    fn a_file_listed_on_two_sides_of_the_index_has_a_key_for_each() {
        let side = |s: &DiffSource| name_key_of("/a", s).map(|k| k.to_string());
        let unstaged = side(&DiffSource::Unstaged("x.rs".into()));
        let staged = side(&DiffSource::Staged("x.rs".into()));
        assert_ne!(unstaged, staged, "the row pressed is the one that flies");
        let commit = side(&DiffSource::Commit { id: "1".into(), parent: None, path: Some("x.rs".into()) });
        let stash = side(&DiffSource::Stash { id: "1".into(), path: Some("x.rs".into()) });
        assert_eq!(commit, stash, "a commit's and a stash's rows share the plain name");
        assert_eq!(commit.as_deref(), Some("/a/open/x.rs"), "the file view's key from Insights is the same");
    }

    #[test]
    fn a_whole_diff_has_no_name_to_fly() {
        assert!(name_key_of("/a", &DiffSource::Commit { id: "1".into(), parent: None, path: None }).is_none());
        assert!(name_key_of("/a", &DiffSource::AgainstWorkTree("1".into())).is_none());
    }

    #[test]
    fn only_the_fly_entry_fades_the_header_parts_and_none_but_slides_carry_the_pane() {
        use Entry::*;
        assert!([Fly].iter().all(|e| e.fades_parts()) && ![Today, Slide, Rest, RestFade].iter().any(|e| e.fades_parts()));
        assert!([Fly, RestFade].iter().all(|e| e.fades_body()) && ![Today, Slide, Rest].iter().any(|e| e.fades_body()));
        for e in [Fly, Rest, RestFade] {
            assert!(e.ancestors("pane", (0.0, 9.0)).contains("opacity=1.00 translate=0.0"), "{e:?}: a flying view has no moving ancestor");
        }
        assert!(Today.ancestors("pane", (0.0, 9.0)).contains("opacity=0.00 translate=9.0"), "today's entrance is whatever it was");
    }
}
