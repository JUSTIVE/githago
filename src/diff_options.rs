//! How the diff viewer reads and lays out a diff (docs/quality.md, D1, D3,
//! D4): unified or split, which whitespace changes it leaves out, how many
//! unchanged lines it shows around each change, all kept in Settings; and
//! what a patch read with them says about itself before it is drawn (too
//! large to draw at once, lines too long to highlight words within). Plain
//! Rust: the diff pane (`shell/diff.rs`) and the store read it.

/// Unified (one over the other) or split (side by side).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Unified,
    Split,
}

/// Which whitespace changes the diff leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Whitespace {
    /// Every change shows (git's default).
    #[default]
    #[serde(rename = "show")]
    Show,
    /// Changes at the end of a line (`--ignore-space-at-eol`).
    #[serde(rename = "at-eol")]
    AtEndOfLine,
    /// Changes in the amount of whitespace (`-b`).
    #[serde(rename = "amount")]
    Amount,
    /// All of it (`-w`).
    #[serde(rename = "all")]
    All,
}

impl Whitespace {
    /// In the order the menu lists them.
    pub const ALL: [Whitespace; 4] = [Whitespace::Show, Whitespace::AtEndOfLine, Whitespace::Amount, Whitespace::All];

    /// The menu item's words.
    pub fn name(self) -> &'static str {
        match self {
            Whitespace::Show => "Show whitespace changes",
            Whitespace::AtEndOfLine => "Ignore at end of line",
            Whitespace::Amount => "Ignore changes in amount",
            Whitespace::All => "Ignore all whitespace",
        }
    }

    /// git's flag, `None` for [`Whitespace::Show`].
    pub fn flag(self) -> Option<&'static str> {
        match self {
            Whitespace::Show => None,
            Whitespace::AtEndOfLine => Some("--ignore-space-at-eol"),
            Whitespace::Amount => Some("--ignore-space-change"),
            Whitespace::All => Some("--ignore-all-space"),
        }
    }
}

/// How many unchanged lines show around each change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Context {
    #[default]
    #[serde(rename = "3")]
    Three,
    #[serde(rename = "0")]
    None,
    #[serde(rename = "10")]
    Ten,
    /// The whole file, one hunk.
    #[serde(rename = "whole")]
    WholeFile,
}

impl Context {
    /// In the order the menu lists them.
    pub const ALL: [Context; 4] = [Context::Three, Context::None, Context::Ten, Context::WholeFile];

    /// The menu item's words.
    pub fn name(self) -> &'static str {
        match self {
            Context::Three => "3 lines of context",
            Context::None => "No context",
            Context::Ten => "10 lines of context",
            Context::WholeFile => "Whole file",
        }
    }

    /// `-U<n>`'s `n`: the whole file is as many lines as git counts.
    pub fn lines(self) -> u32 {
        match self {
            Context::Three => 3,
            Context::None => 0,
            Context::Ten => 10,
            Context::WholeFile => i32::MAX as u32,
        }
    }
}

/// The diff viewer's options, kept in Settings (`diff`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DiffOptions {
    pub layout: Layout,
    pub whitespace: Whitespace,
    pub context: Context,
}

impl DiffOptions {
    /// The arguments they add to `git diff` (and `git show`, `git stash
    /// show`, `git diff-tree`): none for git's own defaults, so a diff with
    /// them is byte for byte the one staging reads (`DiffSource::load_raw`).
    pub fn git_args(self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(flag) = self.whitespace.flag() {
            args.push(flag.to_owned());
        }
        if self.context != Context::Three {
            args.push(format!("-U{}", self.context.lines()));
        }
        args
    }

    /// Whether a diff read with them can have its hunks and lines staged,
    /// unstaged or discarded one by one.
    ///
    /// The rule chosen (docs/quality.md, D3): only with git's defaults. A
    /// part is staged by cutting a patch out of the diff shown and handing
    /// it to `git apply`; with whitespace ignored that diff is not what is
    /// in the file (the patch would not apply, or would apply something
    /// else), and with other context sizes the hunks are not the ones
    /// `operation::apply_part` reads again to check the diff is still the
    /// one shown (`-U3`). Rather than rebuild the patch from a second
    /// diff, the hunk and line actions are off, with a hint, until the
    /// options are back to their defaults; a whole file still stages.
    pub fn stages_parts(self) -> bool {
        self.whitespace == Whitespace::Show && self.context == Context::Three
    }

    /// The hint where the hunk actions would be, when they are off.
    pub fn parts_hint(self) -> Option<&'static str> {
        match (self.whitespace == Whitespace::Show, self.context == Context::Three) {
            (true, true) => None,
            (false, _) => Some("Whitespace hidden: show it to stage hunks or lines"),
            (true, false) => Some("Context changed: back to 3 lines to stage hunks or lines"),
        }
    }

    /// What the options leave out or add, for the header: `None` with git's
    /// defaults.
    pub fn summary(self) -> Option<String> {
        let mut parts = Vec::new();
        if self.whitespace != Whitespace::Show {
            parts.push(self.whitespace.name().to_lowercase());
        }
        if self.context != Context::Three {
            parts.push(self.context.name().to_lowercase());
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// A patch over this many bytes waits for Show anyway.
pub const LARGE_BYTES: usize = 2 * 1024 * 1024;
/// A patch over this many lines waits for Show anyway.
pub const LARGE_LINES: usize = 20_000;
/// A changed line longer than this (characters) gets no highlight of the
/// words changed within it.
pub const INLINE_MAX_CHARS: usize = 500;

/// What a patch says about itself before it is drawn, read off the engine
/// thread with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PatchFacts {
    pub bytes: usize,
    pub lines: usize,
    /// A changed (`+` or `-`) line is longer than [`INLINE_MAX_CHARS`].
    pub long_lines: bool,
}

impl PatchFacts {
    pub fn of(patch: &str) -> Self {
        let mut lines = 0;
        let mut long_lines = false;
        for line in patch.lines() {
            lines += 1;
            if !long_lines
                && line.len() > INLINE_MAX_CHARS
                && (line.starts_with('+') || line.starts_with('-'))
                && !line.starts_with("+++ ")
                && !line.starts_with("--- ")
                && line.chars().count() > INLINE_MAX_CHARS + 1
            {
                long_lines = true;
            }
        }
        Self { bytes: patch.len(), lines, long_lines }
    }

    /// Too large to draw before the user asks.
    pub fn large(self) -> bool {
        self.bytes > LARGE_BYTES || self.lines > LARGE_LINES
    }

    /// The notice over a large patch: `This diff is large (3.1 MB, 45,210
    /// lines).`
    pub fn notice(self) -> String {
        format!("This diff is large ({}, {} lines).", byte_size(self.bytes as u64), thousands(self.lines))
    }

    /// Whether the words changed within a pair of changed lines are
    /// highlighted: not when a changed line is too long for it to be worth
    /// it (a minified or generated file).
    pub fn highlights_words(self) -> bool {
        !self.long_lines
    }
}

/// `1.2 KB`, `3.1 MB`, `512 bytes`.
pub fn byte_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        if bytes == 1 { "1 byte".to_owned() } else { format!("{bytes} bytes") }
    } else if b < KB * KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{:.1} MB", b / KB / KB)
    }
}

/// `45210` as `45,210`.
pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_add_no_arguments_and_stage_parts() {
        let o = DiffOptions::default();
        assert_eq!(o.layout, Layout::Unified);
        assert!(o.git_args().is_empty(), "git's defaults: the diff staging reads");
        assert!(o.stages_parts());
        assert_eq!(o.parts_hint(), None);
        assert_eq!(o.summary(), None);
    }

    #[test]
    fn options_become_git_arguments() {
        let with = |whitespace, context| DiffOptions { layout: Layout::Split, whitespace, context }.git_args();
        assert_eq!(with(Whitespace::All, Context::Three), ["--ignore-all-space"]);
        assert_eq!(with(Whitespace::AtEndOfLine, Context::Three), ["--ignore-space-at-eol"]);
        assert_eq!(with(Whitespace::Amount, Context::None), ["--ignore-space-change", "-U0"]);
        assert_eq!(with(Whitespace::Show, Context::Ten), ["-U10"]);
        assert_eq!(with(Whitespace::Show, Context::WholeFile), [format!("-U{}", i32::MAX)]);
        assert!(with(Whitespace::Show, Context::Three).is_empty(), "the layout is no argument");
    }

    #[test]
    fn parts_stage_only_with_the_defaults() {
        let o = |whitespace, context| DiffOptions { layout: Layout::Unified, whitespace, context };
        assert!(!o(Whitespace::All, Context::Three).stages_parts());
        assert!(!o(Whitespace::Show, Context::Ten).stages_parts());
        assert!(o(Whitespace::Show, Context::Three).parts_hint().is_none());
        assert!(o(Whitespace::Amount, Context::None).parts_hint().unwrap().starts_with("Whitespace hidden"));
        assert!(o(Whitespace::Show, Context::WholeFile).parts_hint().unwrap().starts_with("Context changed"));
        assert_eq!(o(Whitespace::All, Context::Ten).summary().as_deref(), Some("ignore all whitespace, 10 lines of context"));
    }

    #[test]
    fn options_round_trip_and_tolerate_missing_fields() {
        let o = DiffOptions { layout: Layout::Split, whitespace: Whitespace::AtEndOfLine, context: Context::WholeFile };
        let json = serde_json::to_string(&o).unwrap();
        assert_eq!(json, r#"{"layout":"split","whitespace":"at-eol","context":"whole"}"#);
        assert_eq!(serde_json::from_str::<DiffOptions>(&json).unwrap(), o);
        let partial: DiffOptions = serde_json::from_str(r#"{"context":"10"}"#).unwrap();
        assert_eq!(partial, DiffOptions { context: Context::Ten, ..DiffOptions::default() });
    }

    #[test]
    fn a_patch_counts_its_size_and_long_changed_lines() {
        let short = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n";
        let f = PatchFacts::of(short);
        assert_eq!(f.lines, 6);
        assert_eq!(f.bytes, short.len());
        assert!(!f.large() && f.highlights_words());

        // An unchanged line of any length keeps the highlight; a changed
        // one over the cap loses it; exactly the cap keeps it.
        let long = "x".repeat(INLINE_MAX_CHARS + 1);
        assert!(PatchFacts::of(&format!("@@ -1 +1 @@\n {long}\n-a\n+b\n")).highlights_words());
        assert!(!PatchFacts::of(&format!("@@ -1 +1 @@\n-{long}\n+b\n")).highlights_words());
        assert!(!PatchFacts::of(&format!("@@ -1 +1 @@\n-a\n+{long}\n")).highlights_words());
        let at_cap = "x".repeat(INLINE_MAX_CHARS);
        assert!(PatchFacts::of(&format!("@@ -1 +1 @@\n-a\n+{at_cap}\n")).highlights_words());
        // Characters, not bytes: 500 three-byte characters are not long.
        let wide = "가".repeat(INLINE_MAX_CHARS);
        assert!(PatchFacts::of(&format!("@@ -1 +1 @@\n-a\n+{wide}\n")).highlights_words());
    }

    #[test]
    fn a_large_patch_waits() {
        let many = "+x\n".repeat(LARGE_LINES + 1);
        let f = PatchFacts::of(&many);
        assert!(f.large());
        assert_eq!(f.notice(), "This diff is large (58.6 KB, 20,001 lines).");
        let big = PatchFacts { bytes: LARGE_BYTES + 1, lines: 10, long_lines: false };
        assert!(big.large());
        assert!(!PatchFacts { bytes: LARGE_BYTES, lines: LARGE_LINES, long_lines: false }.large());
    }

    #[test]
    fn sizes_read_as_people_say_them() {
        assert_eq!(byte_size(1), "1 byte");
        assert_eq!(byte_size(512), "512 bytes");
        assert_eq!(byte_size(1536), "1.5 KB");
        assert_eq!(byte_size(3 * 1024 * 1024 + 100_000), "3.1 MB");
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
