//! The sidebar's lists of refs (branches, remote branches, tags,
//! worktrees) as a folder tree by the `/` in their names (docs/design/
//! sidebar-tree-and-accent-selection.md, 2.2). Plain Rust: the rows come
//! out flat, for a virtual list.
//!
//! Rules, in order: a folder exists only where it groups two or more
//! refs (a lone ref shows in its parent's place with its folder part as
//! a prefix); a chain of single folders is one row (`a/b/c`); folders
//! come before loose refs, each by name; the pinned ref (the checked-out
//! branch) is outside the tree, first, and is not counted.

use std::collections::BTreeMap;

/// Which list a tree is of: the key of its folders' open state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RefTree {
    Local,
    Remote,
    Tags,
    Worktrees,
}

impl RefTree {
    /// The lists under `Store::filter` (Worktrees has its own query).
    pub const BRANCHES: [RefTree; 3] = [RefTree::Local, RefTree::Remote, RefTree::Tags];

    /// Its place in a per-list array (`SidebarState::folders`).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// One row of the flattened tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefRow {
    Folder {
        /// The folder's path from the root, with a trailing `/`
        /// (`feature/`, `origin/feature/`): its key. A chain is one path.
        path: String,
        /// What the row shows: the folders it stands for (`a/b/c`).
        name: String,
        depth: usize,
        /// The refs under it at any depth (the pinned one aside).
        count: usize,
        open: bool,
    },
    Ref {
        /// The ref's place in the names the tree was made from.
        at: usize,
        depth: usize,
        /// The byte of its name where what its row shows starts: after
        /// its folder row's path (0 at the top level and when pinned).
        shown_from: usize,
    },
}

impl RefRow {
    pub fn depth(&self) -> usize {
        match self {
            RefRow::Folder { depth, .. } | RefRow::Ref { depth, .. } => *depth,
        }
    }

    /// The row's key in its list: a ref's own name, a folder's path (it
    /// ends in `/`, which git forbids in a ref's name: no two collide).
    pub fn key(&self, names: &[&str]) -> String {
        match self {
            RefRow::Folder { path, .. } => path.clone(),
            RefRow::Ref { at, .. } => names.get(*at).copied().unwrap_or_default().to_owned(),
        }
    }
}

#[derive(Default)]
struct Node<'a> {
    dirs: BTreeMap<Name<'a>, Node<'a>>,
    refs: Vec<(Name<'a>, usize)>,
}

/// A name, ordered without regard to case, then as written.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Name<'a>(&'a str);

impl Ord for Name<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let a = self.0.chars().flat_map(char::to_lowercase);
        let b = other.0.chars().flat_map(char::to_lowercase);
        a.cmp(b).then_with(|| self.0.cmp(other.0))
    }
}

impl PartialOrd for Name<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Node<'_> {
    fn count(&self) -> usize {
        self.refs.len() + self.dirs.values().map(Node::count).sum::<usize>()
    }

    /// The place of the one ref under this node, when it holds one only.
    fn lone(&self) -> Option<usize> {
        match (self.refs.as_slice(), self.dirs.len()) {
            ([(_, at)], 0) => Some(*at),
            ([], 1) => self.dirs.values().next().and_then(Node::lone),
            _ => None,
        }
    }
}

/// The rows of `names` as a tree. `pinned` (a place in `names`) is the
/// first row, whole, and out of the tree. `open(path, depth)` says whether
/// a folder shows its children.
pub fn ref_rows(names: &[&str], pinned: Option<usize>, open: impl Fn(&str, usize) -> bool) -> Vec<RefRow> {
    let mut root = Node::default();
    for (at, name) in names.iter().enumerate() {
        if Some(at) == pinned {
            continue;
        }
        let mut node = &mut root;
        let mut parts = name.split('/').filter(|p| !p.is_empty()).peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                node.refs.push((Name(part), at));
            } else {
                node = node.dirs.entry(Name(part)).or_default();
            }
        }
    }
    let mut out = Vec::with_capacity(names.len() + 1);
    if let Some(at) = pinned {
        out.push(RefRow::Ref { at, depth: 0, shown_from: 0 });
    }
    emit(&root, names, "", 0, &open, &mut out);
    out
}

fn emit(node: &Node<'_>, names: &[&str], prefix: &str, depth: usize, open: &impl Fn(&str, usize) -> bool, out: &mut Vec<RefRow>) {
    // Loose refs of this level: its own, and the lone refs of folders that
    // would hold one only; by what they show.
    let mut loose: Vec<(Name<'_>, usize)> = node.refs.iter().map(|(n, at)| (*n, *at)).collect();
    for child in node.dirs.values() {
        if let Some(at) = child.lone() {
            let shown = names.get(at).map_or("", |n| n.get(prefix.len()..).unwrap_or(n));
            loose.push((Name(shown), at));
        }
    }
    for (name, child) in &node.dirs {
        if child.lone().is_some() {
            continue;
        }
        let mut label = name.0.to_owned();
        let mut path = format!("{prefix}{}/", name.0);
        let mut child = child;
        // A chain of folders that each hold only the next is one row.
        while child.refs.is_empty() && child.dirs.len() == 1 {
            let Some((next, inner)) = child.dirs.iter().next() else { break };
            label = format!("{label}/{}", next.0);
            path = format!("{path}{}/", next.0);
            child = inner;
        }
        let shown = open(&path, depth);
        out.push(RefRow::Folder { path: path.clone(), name: label, depth, count: child.count(), open: shown });
        if shown {
            emit(child, names, &path, depth + 1, open, out);
        }
    }
    loose.sort_by(|a, b| a.0.cmp(&b.0));
    out.extend(loose.into_iter().map(|(_, at)| RefRow::Ref { at, depth, shown_from: prefix.len() }));
}

/// Where a `←` on row `at` goes: its folder's row (the nearest row above
/// it, less deep), if any. The pinned row (the first, when `pinned`) is
/// at depth 0 and has no folder.
pub fn parent(rows: &[RefRow], at: usize) -> Option<usize> {
    let depth = rows.get(at)?.depth();
    rows[..at].iter().rposition(|r| r.depth() < depth)
}

/// A folder's default state when the user has made no choice: open when
/// `on_path` (the checked-out branch's name, or its upstream) lies under
/// it.
pub fn on_path(path: &str, name: Option<&str>) -> bool {
    name.is_some_and(|n| n.starts_with(path))
}

/// How the row of the ref `name` shows it, when its tree shows it from
/// byte `from`: the muted prefix (to its last `/`, with it) and the name.
pub fn split_shown(name: &str, from: usize) -> (&str, &str) {
    let shown = name.get(from..).unwrap_or(name);
    let at = shown.rfind('/').map_or(0, |i| i + 1);
    shown.split_at(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(names: &[&str], pinned: Option<usize>, closed: &[&str]) -> Vec<String> {
        ref_rows(names, pinned, |p, _| !closed.contains(&p))
            .iter()
            .map(|r| match r {
                RefRow::Folder { name, depth, count, open, .. } => {
                    format!("{}{}{name} ({count})", "  ".repeat(*depth), if *open { "v " } else { "> " })
                }
                RefRow::Ref { at, depth, shown_from } => format!("{}{}", "  ".repeat(*depth), &names[*at][*shown_from..]),
            })
            .collect()
    }

    #[test]
    fn folders_first_then_loose_refs_by_name() {
        let names = ["z", "feature/login", "A", "feature/search", "fix/a", "fix/b"];
        assert_eq!(shown(&names, None, &[]), ["v feature (2)", "  login", "  search", "v fix (2)", "  a", "  b", "A", "z"]);
    }

    #[test]
    fn a_folder_of_one_ref_is_that_ref_flat_with_its_prefix() {
        let names = ["appversion/1.0.3", "fix/one", "main", "chore/a/b", "chore/c"];
        assert_eq!(shown(&names, None, &[]), ["v chore (2)", "  a/b", "  c", "appversion/1.0.3", "fix/one", "main"]);
    }

    #[test]
    fn a_chain_of_single_folders_is_one_row() {
        let names = ["a/b/c/d", "a/b/c/e", "x/y/z"];
        assert_eq!(shown(&names, None, &[]), ["v a/b/c (2)", "  d", "  e", "x/y/z"]);
        let rows = ref_rows(&names, None, |_, _| false);
        assert_eq!(rows[0], RefRow::Folder { path: "a/b/c/".into(), name: "a/b/c".into(), depth: 0, count: 2, open: false });
    }

    #[test]
    fn the_pinned_ref_is_first_whole_and_not_counted() {
        let names = ["main", "feature/search", "feature/login", "feature/deep/a", "feature/deep/b"];
        assert_eq!(shown(&names, Some(1), &["feature/deep/"]), ["feature/search", "v feature (3)", "  > deep (2)", "  login", "main"]);
        // The pinned ref alone in its folder: the other is flat.
        let names = ["feature/search", "feature/login"];
        assert_eq!(shown(&names, Some(0), &[]), ["feature/search", "feature/login"]);
    }

    #[test]
    fn a_closed_folder_hides_what_is_under_it() {
        let names = ["feature/a", "feature/b", "feature/deep/x", "feature/deep/y"];
        assert_eq!(shown(&names, None, &["feature/"]), ["> feature (4)"]);
        assert_eq!(shown(&names, None, &["feature/deep/"]), ["v feature (4)", "  > deep (2)", "  a", "  b"]);
    }

    #[test]
    fn a_remote_is_the_first_level() {
        let names = ["origin/main", "origin/feature/x", "origin/feature/y", "upstream/main"];
        assert_eq!(shown(&names, None, &["origin/feature/"]), ["v origin (3)", "  > feature (2)", "  main", "upstream/main"]);
    }

    #[test]
    fn keys_and_parents() {
        let names = ["a/b", "a/c", "d"];
        let rows = ref_rows(&names, None, |_, _| true);
        let keys: Vec<String> = rows.iter().map(|r| r.key(&names)).collect();
        assert_eq!(keys, ["a/", "a/b", "a/c", "d"]);
        assert_eq!(parent(&rows, 1), Some(0));
        assert_eq!(parent(&rows, 0), None);
        assert_eq!(parent(&rows, 3), None);
    }

    #[test]
    fn what_a_row_shows_of_a_name() {
        assert_eq!(split_shown("feature/search", 0), ("feature/", "search"));
        assert_eq!(split_shown("feature/search", 8), ("", "search"));
        assert_eq!(split_shown("appversion/1.0.3", 0), ("appversion/", "1.0.3"));
        assert_eq!(split_shown("main", 0), ("", "main"));
        assert!(on_path("feature/", Some("feature/x")) && !on_path("feat/", Some("feature/x")) && !on_path("a/", None));
    }
}

/// Where the keyboard goes after `name`'s row is deleted: the first key
/// after it in `before` (the rows as they were) that `now` still shows,
/// else the last of `now`; none when nothing is shown (the header).
pub fn key_after(before: &[String], name: &str, now: &[String]) -> Option<String> {
    let from = before.iter().position(|k| k == name).map_or(0, |i| i + 1);
    before[from.min(before.len())..]
        .iter()
        .find(|k| k.as_str() != name && now.contains(k))
        .or_else(|| now.last())
        .cloned()
}

#[cfg(test)]
mod key_after_tests {
    use super::key_after;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn takes_the_row_after_on_screen_not_in_git_order() {
        let before = v(&["b/", "b/x", "b/y", "b/z", "a", "z"]);
        let now = v(&["b/", "b/x", "b/y", "b/z", "z"]);
        assert_eq!(key_after(&before, "a", &now).as_deref(), Some("z"));
    }

    #[test]
    fn last_then_none() {
        let before = v(&["a", "z"]);
        assert_eq!(key_after(&before, "z", &v(&["a"])).as_deref(), Some("a"));
        assert_eq!(key_after(&before, "z", &[]), None);
    }
}
