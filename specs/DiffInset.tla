---------------------------- MODULE DiffInset ----------------------------
(***************************************************************************)
(* The diff's bottom inset under the floating dock (0.1.11,               *)
(* docs/design/diff-dock-inset.md).                                        *)
(*                                                                         *)
(* Promise: once the window and the dock have laid out, the diff leaves    *)
(* room under its last line exactly while the dock, where it is actually   *)
(* drawn, stands over the diff; elsewhere none.                            *)
(*                                                                         *)
(* The inset is derived by memos (`Placement::new`'s `geometry`, `place`,  *)
(* `over_diff`; `dock::diff_clearance`; the DiffView's `content_inset`     *)
(* binding), which run in the same turn as their inputs change. What can   *)
(* interleave is the two measured inputs those memos read: the area's     *)
(* width (`room`, set by the row's `on_layout` in `repository()`) and the  *)
(* dock's width (`Placement.width`, set by the dock pill's `on_layout`),   *)
(* each a layout behind the window, the zoom, the side pane and the file   *)
(* view, which change at once.                                             *)
(*                                                                         *)
(* Lengths are integers at zoom 1, multiplied by `zoom`; positions are     *)
(* doubled (x2) so centring needs no halves.                               *)
(***************************************************************************)
EXTENDS Integers

CONSTANTS
    Wins,        \* window widths the user can resize to (less the rail)
    Panes,       \* side pane widths (dragged; not zoomed)
    Zooms,       \* zoom factors
    Sidebar,     \* the sidebar's width shown at zoom 1 (settings::sidebar::DEFAULT; the user's width is another value of it)
    Column,      \* theme::FILE_HISTORY_W at zoom 1
    Margin,      \* dock::MARGIN at zoom 1
    DockW,       \* the dock pill's width at zoom 1
    Room,        \* dock::CLEARANCE + dock::DIFF_AIR at zoom 1
    SettingsOff, \* TRUE: diff_clearance answers 0 while Settings is shown (brief 2.3)
    Mutation     \* "none" | "always": room whatever the dock (HEAD's constant .pb(CLEARANCE)) | "unzoomed": room not through zf

VARIABLES
    win,       \* the area's real width now
    room,      \* the area's width as last laid out (0 = not yet: `area()` is None)
    pane,      \* pane_w
    zoom,      \* theme::z()
    fileOpen,  \* the file view (its FILE HISTORY column left of the diff)
    settings,  \* prefs.shown: the dock is not mounted
    dockW      \* Placement.width (0 = None, not measured yet)

vars == <<win, room, pane, zoom, fileOpen, settings, dockW>>

mounted == ~settings

col == IF fileOpen THEN Column * zoom ELSE 0

(* place_with / place_over_diff (dock.rs), for an area `a`, sidebar `s`,  *)
(* column `c`, divider `d`, dock `w`, margin `m`.                          *)
PlaceWith(a, s, d, w, m) ==
    IF (a + w) <= 2 * (d - m) /\ (a - w) >= 2 * (s + m)
        THEN [kind |-> "Centre", left |-> 0, right |-> 0]
    ELSE IF w + 2 * m <= d - s
        THEN [kind |-> "Between", left |-> s + m, right |-> a - d + m]
    ELSE IF w + 2 * m <= d
        THEN [kind |-> "Between", left |-> 0, right |-> a - d + m]
    ELSE [kind |-> "Centre", left |-> 0, right |-> 0]

PlaceOverDiff(a, s, c, d, w, m) ==
    IF c > 0 /\ w + 2 * m <= d - s - c
        THEN [kind |-> "Between", left |-> s + c + m, right |-> a - d + m]
    ELSE PlaceWith(a, s + c, d, w, m)

(* Placement.place: Centre until both the area and the dock are measured. *)
MemoPlace ==
    IF room > 0 /\ dockW > 0
        THEN PlaceOverDiff(room, Sidebar * zoom, col, room - pane, dockW, Margin * zoom)
    ELSE [kind |-> "Centre", left |-> 0, right |-> 0]

(* The dock's span x2 at place `p` in an area `a` wide, the pill `w` wide, *)
(* as `dock()` lays it out: centred in [left, a - right], or justified to *)
(* its end when left = 0 (Between).                                        *)
Span2(p, a, w) ==
    IF p.kind = "Centre"
        THEN <<a - w, a + w>>
    ELSE IF p.left > 0
        THEN <<p.left + a - p.right - w, p.left + a - p.right + w>>
    ELSE <<2 * (a - p.right - w), 2 * (a - p.right)>>

Overlap(sp, start, end) == sp[1] < 2 * end /\ sp[2] > 2 * start

(* dock::over_diff, as the memo computes it from what was measured. *)
MemoOver ==
    IF room = 0 THEN TRUE
    ELSE IF dockW = 0 THEN TRUE
    ELSE Overlap(Span2(MemoPlace, room, dockW), Sidebar * zoom + col, room - pane)

(* dock::diff_clearance(): the content_inset's bottom. *)
Inset ==
    IF Mutation = "always" THEN Room * zoom
    ELSE IF Mutation = "unzoomed" THEN (IF MemoOver THEN Room ELSE 0)
    ELSE IF SettingsOff /\ settings THEN 0
    ELSE IF MemoOver THEN Room * zoom ELSE 0

(* Where the dock really is: the memo's place, laid out in the real area *)
(* with the pill's real width.                                            *)
RealOver ==
    Overlap(Span2(MemoPlace, win, DockW * zoom), Sidebar * zoom + col, win - pane)

Settled == room = win /\ (mounted => dockW = DockW * zoom)

(* The diff has some width (side_pane keeps it at least FILE_DIFF_MIN). *)
DiffShown == Sidebar * zoom + col < win - pane

---------------------------------------------------------------------------

Init ==
    /\ win \in Wins
    /\ room = 0
    /\ pane \in Panes
    /\ zoom \in Zooms
    /\ fileOpen \in BOOLEAN
    /\ settings = FALSE
    /\ dockW = 0

(* The window resized: the area's width changes; `room` follows on layout. *)
Resize == \E w \in Wins \ {win} : win' = w /\ UNCHANGED <<room, pane, zoom, fileOpen, settings, dockW>>

(* repository()'s row on_layout: row.set(its width), which is the dock's area (the side pane's room is that less the sidebar shown). *)
RowLayout == room # win /\ room' = win /\ UNCHANGED <<win, pane, zoom, fileOpen, settings, dockW>>

(* dock()'s pill on_layout: width.set(measured). Only while mounted. *)
DockLayout ==
    /\ mounted /\ dockW # DockW * zoom
    /\ dockW' = DockW * zoom
    /\ UNCHANGED <<win, room, pane, zoom, fileOpen, settings>>

(* ⌘+ / ⌘- / ⌘0: z() changes; every zf in the memos follows at once. *)
Zoom == \E z \in Zooms \ {zoom} : zoom' = z /\ UNCHANGED <<win, room, pane, fileOpen, settings, dockW>>

(* side_pane's divider drag: pane_w.set. *)
Drag == \E p \in Panes \ {pane} : pane' = p /\ UNCHANGED <<win, room, zoom, fileOpen, settings, dockW>>

(* Store::open_file / close_file: file_open() flips the column. *)
ToggleFile == fileOpen' = ~fileOpen /\ UNCHANGED <<win, room, pane, zoom, settings, dockW>>

(* prefs.open() / close: mod.rs's `when(!prefs.shown, dock)` unmounts the *)
(* dock; Placement.width keeps its last value.                             *)
ToggleSettings == settings' = ~settings /\ UNCHANGED <<win, room, pane, zoom, fileOpen, dockW>>

Next == Resize \/ RowLayout \/ DockLayout \/ Zoom \/ Drag \/ ToggleFile \/ ToggleSettings

Spec == Init /\ [][Next]_vars

---------------------------------------------------------------------------

TypeOK ==
    /\ win \in Wins /\ room \in Wins \cup {0} /\ pane \in Panes /\ zoom \in Zooms
    /\ fileOpen \in BOOLEAN /\ settings \in BOOLEAN
    /\ dockW \in {0} \cup {DockW * z : z \in Zooms}

(* Laid out, the dock over the diff: the last line ends above it. *)
ClearWhenSettled == DiffShown /\ Settled /\ mounted /\ RealOver => Inset = Room * zoom

(* Laid out, the dock clear of the diff: no extra room. *)
NoRoomWhenClear == DiffShown /\ Settled /\ mounted /\ ~RealOver => Inset = 0

(* Brief 2.3: with the dock not mounted (Settings), the helper answers 0. *)
NoRoomWithoutDock == ~mounted => Inset = 0

(* The same as ClearWhenSettled in every state, before layouts catch up. *)
ClearAlways == DiffShown /\ mounted /\ RealOver => Inset = Room * zoom

(* Witness: a state where the dock is really clear of the diff is reachable *)
(* (so NoRoomWhenClear is not vacuous); expected to be violated.            *)
NeverClear == ~(DiffShown /\ Settled /\ mounted /\ ~RealOver)
=============================================================================
