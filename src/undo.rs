//! Undo and Redo of githago's own operations, from where HEAD was before
//! and after each one (what the reflog records). Plain Rust with no nsh in
//! it: `Store::run` reads the positions around an operation that moves
//! HEAD and keeps the steps (specs/UndoRun.tla).

use std::path::Path;

use crate::git::git;

/// Where HEAD is: the commit, and the branch checked out (`None`: detached).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub commit: String,
    pub branch: Option<String>,
}

impl Position {
    /// HEAD's position now; `None` on a branch with no commits yet (or
    /// when git cannot say).
    pub fn read(root: &Path) -> Option<Self> {
        let commit = git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).ok()?;
        let branch = git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok().map(|b| b.trim().to_owned());
        Some(Self { commit: commit.trim().to_owned(), branch })
    }

    fn short(&self) -> &str {
        &self.commit[..self.commit.len().min(7)]
    }
}

/// How a step moves HEAD back (and forward again), so that nothing in the
/// index or the work tree is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `git reset --soft`: a commit or a soft reset; the changes stay staged.
    Soft,
    /// `git reset --mixed`: a mixed reset; the work tree is not touched.
    Mixed,
    /// `git reset --keep`: a rewrite, a hard reset, a pull; git refuses
    /// when a file it would change has uncommitted changes.
    Keep,
    /// `git checkout` of the branch (or commit) HEAD was on.
    Checkout,
}

/// One operation githago ran that moved HEAD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// What it was, for "Undo …" ("commit “Fix it”").
    pub what: String,
    pub kind: Kind,
    pub before: Position,
    pub after: Position,
}

/// Why an undo or redo did not move HEAD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// HEAD is no longer where the step left it (something else moved it):
    /// the step is stale and is forgotten.
    Moved(String),
    /// Git would not move it (changes in the way); the step stays.
    Blocked(String),
}

impl Refused {
    pub fn message(&self) -> &str {
        match self {
            Self::Moved(m) | Self::Blocked(m) => m,
        }
    }
}

impl Step {
    /// The step of `what` if HEAD moved from `before` to `after`.
    pub fn of(what: String, kind: Kind, before: Option<Position>, after: Option<Position>) -> Option<Self> {
        match (before, after) {
            (Some(before), Some(after)) if before != after => Some(Self { what, kind, before, after }),
            _ => None,
        }
    }

    /// Moves HEAD from `after` back to `before`.
    ///
    /// # Errors
    ///
    /// [`Refused::Moved`] when HEAD is not at `after`; [`Refused::Blocked`]
    /// when git refuses (changes in the way).
    pub fn undo(&self, root: &Path) -> Result<(), Refused> {
        self.go(root, &self.after, &self.before, "undo")
    }

    /// Moves HEAD from `before` to `after` again.
    ///
    /// # Errors
    ///
    /// As [`Step::undo`], with `before` for `after`.
    pub fn redo(&self, root: &Path) -> Result<(), Refused> {
        self.go(root, &self.before, &self.after, "redo")
    }

    fn go(&self, root: &Path, from: &Position, to: &Position, verb: &str) -> Result<(), Refused> {
        if Position::read(root).as_ref() != Some(from) {
            return Err(Refused::Moved(format!(
                "HEAD has moved since the {}, so there is nothing to {verb}: the repository was changed outside githago.",
                self.what
            )));
        }
        let result = match self.kind {
            Kind::Checkout => match &to.branch {
                Some(branch) => git(root, &["checkout", "--quiet", branch, "--"]),
                None => git(root, &["checkout", "--quiet", "--detach", &to.commit]),
            },
            Kind::Soft => git(root, &["reset", "--quiet", "--soft", &to.commit]),
            Kind::Mixed => git(root, &["reset", "--quiet", "--mixed", &to.commit]),
            Kind::Keep => git(root, &["reset", "--quiet", "--keep", &to.commit]),
        };
        result.map(drop).map_err(|e| {
            Refused::Blocked(format!(
                "Couldn't {verb} the {}: uncommitted changes to files it would change are in the way. Commit or stash them, then {verb}.\n\n{e}",
                self.what
            ))
        })
    }

    /// What Undo's tooltip says: "Undo commit “Fix it”".
    pub fn undo_label(&self) -> String {
        format!("Undo {}", self.what)
    }

    pub fn redo_label(&self) -> String {
        format!("Redo {}", self.what)
    }

    /// Where it goes back to, for a message.
    pub fn target(&self) -> String {
        self.before.branch.clone().unwrap_or_else(|| self.before.short().to_owned())
    }
}

/// The steps that can be undone (newest last) and redone (the next last).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct History {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
}

/// How many steps Undo keeps.
const KEEP: usize = 50;

impl History {
    /// A new operation moved HEAD: it can be undone, and nothing redone.
    pub fn record(&mut self, step: Step) {
        self.undo.push(step);
        if self.undo.len() > KEEP {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// `step` was undone: it can be redone.
    pub fn undone(&mut self, step: &Step) {
        if self.undo.last() == Some(step)
            && let Some(step) = self.undo.pop()
        {
            self.redo.push(step);
        }
    }

    /// `step` was redone: it can be undone again.
    pub fn redone(&mut self, step: &Step) {
        if self.redo.last() == Some(step)
            && let Some(step) = self.redo.pop()
        {
            self.undo.push(step);
        }
    }

    /// `step` is stale (HEAD moved elsewhere): it and everything older or
    /// newer than it on its side is forgotten, since none can apply.
    pub fn forget(&mut self, step: &Step) {
        if self.undo.last() == Some(step) {
            self.undo.clear();
        }
        if self.redo.last() == Some(step) {
            self.redo.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::actions::{CommitAction, ResetMode};
    use crate::git::Op;

    fn repo(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("githago-undo-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        for n in ["one", "two", "three"] {
            std::fs::write(dir.join(format!("{n}.txt")), n).unwrap();
            git(&dir, &["add", "."]).unwrap();
            git(&dir, &["commit", "--quiet", "-m", n]).unwrap();
        }
        dir
    }

    fn subjects(dir: &Path) -> Vec<String> {
        git(dir, &["log", "--format=%s"]).unwrap().lines().map(str::to_owned).collect()
    }

    fn id_of(dir: &Path, subject: &str) -> String {
        git(dir, &["log", "--all", "--format=%H", &format!("--grep=^{subject}$")]).unwrap().lines().next().unwrap_or_default().to_owned()
    }

    /// Runs `op` as `Store::run` does, recording the step.
    fn recorded(dir: &Path, what: &str, kind: Kind, op: impl FnOnce(&Path) -> Result<(), String>) -> Step {
        let before = Position::read(dir);
        op(dir).unwrap();
        let after = Position::read(dir);
        Step::of(what.to_owned(), kind, before, after).expect("HEAD moved")
    }

    fn status(dir: &Path) -> String {
        git(dir, &["status", "--porcelain"]).unwrap()
    }

    #[test]
    fn undo_and_redo_a_commit() {
        let dir = repo("commit");
        std::fs::write(dir.join("four.txt"), "four").unwrap();
        Op::Stage(vec![]).run(&dir).unwrap();
        let step = recorded(&dir, "commit “four”", Kind::Soft, |d| Op::Commit { message: "four".into(), amend: false }.run(d));
        assert_eq!(step.undo_label(), "Undo commit “four”");
        step.undo(&dir).unwrap();
        assert_eq!(subjects(&dir), ["three", "two", "one"]);
        // The commit's changes are staged again, not lost.
        assert_eq!(status(&dir), "A  four.txt\n");
        step.redo(&dir).unwrap();
        assert_eq!(subjects(&dir), ["four", "three", "two", "one"]);
        assert_eq!(status(&dir), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_resets() {
        let dir = repo("reset");
        let one = id_of(&dir, "one");
        // A hard reset, undone: the commits come back.
        let hard = recorded(&dir, "hard reset", Kind::Keep, |d| CommitAction::Reset(ResetMode::Hard).run(d, &one));
        assert_eq!(subjects(&dir), ["one"]);
        hard.undo(&dir).unwrap();
        assert_eq!(subjects(&dir), ["three", "two", "one"]);
        assert!(dir.join("three.txt").exists());
        // A soft reset, undone: clean again.
        let soft = recorded(&dir, "soft reset", Kind::Soft, |d| CommitAction::Reset(ResetMode::Soft).run(d, &one));
        assert_ne!(status(&dir), "");
        soft.undo(&dir).unwrap();
        assert_eq!(status(&dir), "");
        // A mixed reset, undone: clean again, the work tree untouched.
        let mixed = recorded(&dir, "mixed reset", Kind::Mixed, |d| CommitAction::Reset(ResetMode::Mixed).run(d, &one));
        mixed.undo(&dir).unwrap();
        assert_eq!(subjects(&dir), ["three", "two", "one"]);
        assert_eq!(status(&dir), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_a_drop_and_refuse_when_stale_or_blocked() {
        let dir = repo("drop");
        let step = recorded(&dir, "drop of two", Kind::Keep, |d| CommitAction::Drop.run(d, &id_of(d, "two")));
        assert_eq!(subjects(&dir), ["three", "one"]);
        // A change to a file the undo would rewrite: refused, nothing lost.
        std::fs::write(dir.join("two.txt"), "mine").unwrap();
        assert!(matches!(step.undo(&dir), Err(Refused::Blocked(_))));
        assert_eq!(std::fs::read_to_string(dir.join("two.txt")).unwrap(), "mine");
        std::fs::remove_file(dir.join("two.txt")).unwrap();
        step.undo(&dir).unwrap();
        assert_eq!(subjects(&dir), ["three", "two", "one"]);
        // HEAD moved by someone else: the redo refuses.
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "outside"]).unwrap();
        assert!(matches!(step.redo(&dir), Err(Refused::Moved(_))));
        assert_eq!(subjects(&dir)[0], "outside");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_a_checkout() {
        let dir = repo("checkout");
        let one = id_of(&dir, "one");
        let step = recorded(&dir, "checkout", Kind::Checkout, |d| CommitAction::Checkout.run(d, &one));
        assert_eq!(Position::read(&dir).unwrap().branch, None);
        step.undo(&dir).unwrap();
        assert_eq!(Position::read(&dir).unwrap().branch.as_deref(), Some("main"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_moves_steps_between_sides() {
        let at = |c: &str| Position { commit: c.into(), branch: Some("main".into()) };
        let step = |a: &str, b: &str| Step::of(format!("{a}→{b}"), Kind::Keep, Some(at(a)), Some(at(b))).unwrap();
        assert!(Step::of("none".into(), Kind::Keep, Some(at("a")), Some(at("a"))).is_none());
        let mut h = History::default();
        let (ab, bc) = (step("a", "b"), step("b", "c"));
        h.record(ab.clone());
        h.record(bc.clone());
        h.undone(&bc);
        assert_eq!((h.undo.len(), h.redo.len()), (1, 1));
        h.redone(&bc);
        assert_eq!((h.undo.len(), h.redo.len()), (2, 0));
        h.undone(&bc);
        h.record(step("b", "d"));
        assert!(h.redo.is_empty(), "a new operation drops what could be redone");
        h.forget(&h.undo.last().cloned().unwrap());
        assert_eq!(h.undo.len(), 0);
    }
}
