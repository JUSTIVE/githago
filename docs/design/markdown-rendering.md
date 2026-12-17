# Markdown in the right pane and the file view

Text people write in Markdown is shown rendered: a commit message that
was written in Markdown, a pull request's description, and a Markdown
file in the file view. Everything else reads exactly as before.

## 1. Where text was plain, and what renders now

| Where | Text | Before | Now |
|---|---|---|---|
| Details pane (`shell/details.rs` `body`), also the file view's Commit pane | commit summary (first line) | Title, plain | unchanged: a summary is one line of plain text, never Markdown |
| same | commit body | Body, plain, line breaks kept | rendered **only when it reads as Markdown** (§2); else unchanged |
| same | trailers (`Co-Authored-By:`, `Signed-off-by:`) | part of the plain body | split off a Markdown body and shown under it as written, in Body; a plain body keeps them inline as before |
| PR pane (`shell/pull.rs`) | description | Body, plain | always rendered: it is GitHub Markdown by definition |
| PR pane | title, commit headlines | plain | unchanged |
| Sidebar ISSUES | issue rows | open the browser | unchanged: there is no issue body in the app |
| File view (`shell/file_view.rs`), Blame lens, a `.md` / `.markdown` / `.mdown` / `.mkd` file | the file at the blame's revision | blame lines | **Rendered** (default) or **Source** (the blame), §4 |
| Stash pane, diff, check rows | — | plain / diff | unchanged (no prose there) |

## 2. Commit bodies: when a message is Markdown

Most commit bodies are plain, hard-wrapped at 72 columns, often with
hand-made structure (`Changes:` then indented `file.c: what` lines). Read
as CommonMark those lines would flow into one paragraph, and indented
output would turn into code blocks. So a body is rendered only when it
carries markup that only Markdown gives a meaning to
(`crate::markdown::reads_as_markdown`), outside lines indented by four
spaces or a tab:

- a fence (```` ``` ````, `~~~`), an ATX heading (`## Why`), a table's
  delimiter row (`| --- | :-: |`), a task item (`- [ ] …`);
- in a line: a code span (`` `parse()` ``), a link (`[text](url)`), an
  image (`![alt](src)`), strong emphasis (`**word**`).

Bullets (`- `, `* `), numbered lines and `>` quotes alone do **not** count:
plain bodies use them too, and they read well as written. `#123`, `$5`,
`2 * 3`, `Vec<String>` and `a_b_c` stay plain.

A Markdown body is rendered with **its line breaks kept**
(`preserve_line_breaks`): a hard-wrapped line still ends where the author
ended it, so the body reads as it did, with the markup drawn. HTML is not
read (`Vec<T>` stays text), formulas are off (`$5 and $10` stays text).

Trailers (`crate::markdown::split_trailers`): when the body's last
paragraph is all `Token: value` lines (continuations indented), it is cut
off the Markdown and shown under it as written, in Body, as before —
Markdown would otherwise fold the lines into one.

## 3. Typography (`src/ui/markdown.rs`)

nsh-base 0.9's `TextView` (`text_view()`: CommonMark + GFM tables, task
lists, alerts, footnotes, `<details>`) renders; githago styles it through
`TextViewParts` (a context of each document's own scope, so two scales
never mix), all in theme tokens, following the zoom (`sized`, `zpx`; the
document is made again when the zoom changes):

| Part | Pane (commit, PR) | Page (file view) |
|---|---|---|
| Body | 14/20 regular `foreground` (= `Type::Body`) | 14/22 |
| Block gap | 8 | 12 |
| H1 / H2 / H3 | 16/24, 15/22, 14/20 semibold: below the pane's 18 Title | 24/32, 18/28, 16/24 semibold |
| H4 / H5 / H6 | 13/20, 13/20, 12/16 | 14/20, 13/20, 12/16 |
| Inline code, `<kbd>` | mono 12/16 on `secondary`, `radius-sm` | same |
| Code block | mono 12/18 `foreground` on `secondary`, `radius` (md), no border, 12 × 10 padding, **no wrap: scrolls sideways**; a Copy code button on hover | same |
| Link | `primary` (the repository's accent), nsh's 40 % underline, pointer cursor | same |
| Quote | `muted-foreground`, nsh's side line in `border` | same |
| List marker | `muted-foreground`; task boxes nsh's (checked on `primary`) | same |
| Table | cells 13/18, header semibold, nsh's rules in `border`, scrolls sideways when too wide | same |
| Rule | `border` | same |
| Alerts (`> [!NOTE]`) | nsh's GitHub tints | same |

Flat: no shadow anywhere; the only fills are `secondary` (code, chips).
The page scale is a column of at most 760 pt centred in the middle pane,
24 pt side padding, the dock's clearance at its end. Dark and light come
from the tokens alone (no raw colour in githago's code; nsh's alert tints
are its own).

## 4. A Markdown file in the file view

The file view's lenses are History (the commit's diff) and Blame (the file
at a revision). Blame is the lens that shows the file, so a Markdown file's
Blame gets a **Rendered / Source** pair of word segments in the header
(`segments("Markdown", …)`, a radio group; hidden on History and for other
files). Rendered (the default) shows the document at the blame's revision,
from the blame's own lines (no second git read). Source is the blame as
before. The choice is one for the app, saved in Settings
(`markdown_source`, default false), so someone who wants blame on their
READMEs picks Source once.

History stays the diff: a diff of Markdown is not rendered.

## 5. Links

A press on a link opens it with the system when it is `https:`, `http:` or
`mailto:` (`ui::markdown::open_link`, through nsh's `open_url`, which the
headless tests record). An anchor (`#install`) or a relative path
(`docs/guide.md`) does nothing for now (open: §9). Links take the pointer
cursor; hovering shows the destination (nsh's link hint); the right-click
menu has Open Link and Copy Link. Keyboard: nsh makes each link of a text
a Tab stop after its text (`TextLink::focus_stop`: a span that takes
presses is one unless it says otherwise) and Return presses it; its focus
ring is the platform's. VoiceOver hears each as a link. (The Tab order was
read from nsh's source, not checked by a test.)

## 6. Images

- **Remote images are not fetched.** A commit or PR body is shown on
  selection, often of someone else's repository: loading `https://` images
  would tell their hosts the user read it, and GitHub's own attachments of
  a private repository need a login anyway. An image shows as a chip —
  External glyph and `Image · <alt>` (else its file name) in Meta on
  `secondary`, `radius-sm` — that opens the URL in the browser.
- **Local images in a repository's `.md`** (file view) load from the work
  tree: the `src` resolved against the file's folder (a leading `/` against
  the root, `?…`/`#…` dropped), never climbing out of the repository
  (`crate::markdown::local_image`), read as the image diff reads a work-tree
  picture (`image_diff::read`, under 32 MB, a `data:` URI: nsh's macOS
  loader does not open bare file paths for the app). Fitted to the column,
  at most 480 pt tall. A path that is not a picture in the work tree is a
  chip. At an older
  revision the picture is the work tree's: good enough for docs, noted.

## 7. Selection and copy

The documents are `selectable`: a drag selects across blocks, ⌘C copies
the text. Code blocks have a Copy code button (nsh's, ghost, on hover).

## 8. Long documents

nsh's `TextView` is not virtualized: it lays every block out, keyed by
position (a long list's items are deferred in runs of 16 until shown).
Measured in a real window (`perf-markdown` scene, §8.1). The commit and PR
panes hold small documents; only the file view meets large ones.

### 8.1 Numbers

A real window, `NSH_FPS=hidden GITHAGO_SCENE=perf-markdown
GITHAGO_SCENE_FILE=<file> target/debug/githago <repo>` (debug profile: the
app at opt-level 1, nsh at 3). The scene opens the file's Blame rendered,
logs the time from the open to the document's first layout (blame read +
parse + build + layout), then scrolls the document 40 pt every 16 ms for
3 s down and 3 s up. Load average 20 to 90 during the runs (other builds on
the machine), so the frame tails are pessimistic.

| Document | First layout after open | Biggest commit (`core` max, items) | Scroll: `frame` p95 per second / max, `over` |
|---|---|---|---|
| Generated, 5,012 lines (264 sections: H2, three paragraphs with code spans and links, a list, a fenced block; a table every fifth) | 97, 140, 134 ms (3 runs) | 42–44 ms, 182–193 items | 1.5–1.9 ms, max 2.5 ms, 0 % (run 1); 4.8–9.9 ms, max 35 ms, 1–7 % (run 2, heavier load) |
| crepe `docs/superpowers/plans/2026-04-29-backend-golden-rules-harness.md`, 2,426 lines, in a one-commit repository | 187 ms | 45 ms, 153 items | 1.9–10 ms, max 51 ms, 0–8 % |
| the same file in crepe itself (blame over its history: 50 ms warm, 0.5–0.7 s cold) | 138, 222 ms | 50–52 ms | not taken: crepe's refresh made the document again after its first layout, which cancels the scene's scroll |

So a 5,000-line document shows in about 0.1–0.2 s after its blame, its
build is one ~45 ms commit on the engine thread of about 190 mount items
(few for 5,000 lines: nsh appears to mount each block as one text; not
checked further), and it scrolls within a 120 Hz frame at p95 on a lightly
loaded machine.
No virtualization of our own is needed. Blame as the source costs 30–50 ms
warm (`git show` would be 17 ms): not worth a second read path.

nsh 0.10 (0.1.30): the `perf-markdown` numbers above are from 0.9 and were
not re-measured for the migration (the machine's load average was 25 to 400
for the whole session, which makes a 100 ms first layout meaningless).
nsh's 0.10 notes say `TextView` got faster (quadratic paths removed, search in
one pass). Selection and rendering were re-checked in a shot (docs/design/nsh-0.10.md, 15).

## 9. Open

- Relative links (`docs/guide.md`) and anchors could open the file in the
  file view / scroll to the heading.
- A Markdown file with no blame (untracked, new in the work tree) shows
  its blame notice, not the document.
- Syntax highlighting in code blocks is nsh's built-in one where it knows
  the language.

## 10. Tests

- `markdown::tests` (unit): Markdown paths; trailers; Markdown bodies told
  by their markup and plain ones (lists, indents, `#123`, `Vec<String>`)
  left plain; local image paths (no escape from the root, URLs refused);
  what opens outside.
- `tests/markdown.rs` (headless): a plain message is one text as written
  and nothing is rendered; a Markdown message shows `## Why` as a header,
  its list item and code block as texts, its trailers as one text; a link
  press opens its URL; README.md's Blame is rendered by default (headers
  Demo project, Install), Source shows the blame and is saved in Settings,
  Rendered brings the document back.
- `tests/github_checks.rs`: the PR description is now two paragraphs.
