//! A list of changed files as a folder tree (the Changes pane's Tree
//! view, a commit's CHANGED FILES): folders first, then files, each by
//! name; a folder whose only child is one folder is one row
//! (`src/shell`). Plain Rust: the rows come out flat, for a virtual list.

use std::collections::{BTreeMap, HashSet};
use std::hash::BuildHasher;

/// One row of the flattened tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeRow {
    Folder {
        /// The folder's path from the root (`src/shell`), its key.
        path: String,
        /// What the row shows: the folders it stands for (`src/shell`
        /// when `src` holds only `shell`).
        name: String,
        depth: usize,
        /// Changed files under it, at any depth.
        count: usize,
        open: bool,
    },
    File {
        /// Its place in the list the tree was made from.
        at: usize,
        depth: usize,
    },
}

impl TreeRow {
    pub fn depth(&self) -> usize {
        match self {
            TreeRow::Folder { depth, .. } | TreeRow::File { depth, .. } => *depth,
        }
    }

    /// The row's key in its list: `d:` and the folder's path, `f:` and
    /// the file's (`paths` is the list the tree was made from).
    pub fn key(&self, paths: &[&str]) -> String {
        match self {
            TreeRow::Folder { path, .. } => format!("d:{path}"),
            TreeRow::File { at, .. } => format!("f:{}", paths.get(*at).copied().unwrap_or_default()),
        }
    }
}

#[derive(Default)]
struct Node<'a> {
    dirs: BTreeMap<Name<'a>, Node<'a>>,
    files: Vec<(Name<'a>, usize)>,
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
        self.files.len() + self.dirs.values().map(Node::count).sum::<usize>()
    }
}

/// The rows of `paths` as a tree; the folders in `closed` (by path) show
/// their row and nothing under it.
pub fn rows<S: BuildHasher>(paths: &[&str], closed: &HashSet<String, S>) -> Vec<TreeRow> {
    let mut root = Node::default();
    for (at, path) in paths.iter().enumerate() {
        let mut node = &mut root;
        let mut parts = path.split('/').filter(|p| !p.is_empty()).peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                node.files.push((Name(part), at));
            } else {
                node = node.dirs.entry(Name(part)).or_default();
            }
        }
    }
    let mut out = Vec::with_capacity(paths.len());
    emit(&root, "", 0, closed, &mut out);
    out
}

fn emit<S: BuildHasher>(node: &Node<'_>, prefix: &str, depth: usize, closed: &HashSet<String, S>, out: &mut Vec<TreeRow>) {
    for (name, child) in &node.dirs {
        let mut label = name.0.to_owned();
        let mut path = if prefix.is_empty() { name.0.to_owned() } else { format!("{prefix}/{}", name.0) };
        let mut child = child;
        while child.files.is_empty() && child.dirs.len() == 1 {
            let Some((next, inner)) = child.dirs.iter().next() else { break };
            label = format!("{label}/{}", next.0);
            path = format!("{path}/{}", next.0);
            child = inner;
        }
        let open = !closed.contains(&path);
        out.push(TreeRow::Folder { path: path.clone(), name: label, depth, count: child.count(), open });
        if open {
            emit(child, &path, depth + 1, closed, out);
        }
    }
    let mut files = node.files.clone();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    out.extend(files.into_iter().map(|(_, at)| TreeRow::File { at, depth }));
}

/// The places in `paths` of the files under folder `folder`.
pub fn under<'a>(paths: impl IntoIterator<Item = &'a str>, folder: &str) -> Vec<usize> {
    let prefix = format!("{folder}/");
    paths.into_iter().enumerate().filter(|(_, p)| p.starts_with(&prefix)).map(|(i, _)| i).collect()
}

/// Where the row a `←` on row `at` goes: its folder's row (the nearest
/// row above it, less deep), if any.
pub fn parent(rows: &[TreeRow], at: usize) -> Option<usize> {
    let depth = rows.get(at)?.depth();
    rows[..at].iter().rposition(|r| r.depth() < depth)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(paths: &[&str], closed: &[&str]) -> Vec<String> {
        let closed: HashSet<String> = closed.iter().map(|s| (*s).to_owned()).collect();
        rows(paths, &closed)
            .iter()
            .map(|r| match r {
                TreeRow::Folder { name, depth, count, open, .. } => {
                    format!("{}{}{name} ({count})", "  ".repeat(*depth), if *open { "v " } else { "> " })
                }
                TreeRow::File { at, depth } => format!("{}{}", "  ".repeat(*depth), paths[*at].rsplit('/').next().unwrap()),
            })
            .collect()
    }

    #[test]
    fn folders_first_then_files_by_name() {
        let paths = ["z.txt", "src/b.rs", "A.md", "src/a.rs", "docs/x.md"];
        assert_eq!(shown(&paths, &[]), ["v docs (1)", "  x.md", "v src (2)", "  a.rs", "  b.rs", "A.md", "z.txt"]);
    }

    #[test]
    fn single_child_chains_are_one_row() {
        let paths = ["src/shell/changes.rs", "src/shell/ui/row.rs", "a/b/c/d.txt"];
        assert_eq!(shown(&paths, &[]), ["v a/b/c (1)", "  d.txt", "v src/shell (2)", "  v ui (1)", "    row.rs", "  changes.rs"]);
    }

    #[test]
    fn a_closed_folder_hides_what_is_under_it() {
        let paths = ["src/shell/changes.rs", "src/shell/ui/row.rs", "top.txt"];
        assert_eq!(shown(&paths, &["src/shell"]), ["> src/shell (2)", "top.txt"]);
        assert_eq!(shown(&paths, &["src/shell/ui"]), ["v src/shell (2)", "  > ui (1)", "  changes.rs", "top.txt"]);
    }

    #[test]
    fn a_new_file_keeps_a_closed_folder_closed() {
        // `a/b` closed; a change appears in `a`: `a` is its own row, open,
        // and `a/b` under it stays closed.
        let paths = ["a/b/one.txt", "a/new.txt"];
        assert_eq!(shown(&paths, &["a/b"]), ["v a (2)", "  > b (1)", "  new.txt"]);
    }

    #[test]
    fn keys_parents_and_files_under() {
        let paths = ["src/a.rs", "src/ui/b.rs", "c.txt"];
        let rows = rows(&paths, &HashSet::new());
        let keys: Vec<String> = rows.iter().map(|r| r.key(&paths)).collect();
        assert_eq!(keys, ["d:src", "d:src/ui", "f:src/ui/b.rs", "f:src/a.rs", "f:c.txt"]);
        assert_eq!(parent(&rows, 2), Some(1));
        assert_eq!(parent(&rows, 3), Some(0));
        assert_eq!(parent(&rows, 0), None);
        assert_eq!(parent(&rows, 4), None);
        assert_eq!(under(paths, "src"), [0, 1]);
        assert_eq!(under(paths, "src/ui"), [1]);
        assert_eq!(under(paths, "sr"), Vec::<usize>::new());
    }
}
