//! What of a text is shown as Markdown (docs/design/markdown-rendering.md):
//! whether a commit's body was written in Markdown, its trailers, a file
//! that is Markdown, and where a document's relative image is in the work
//! tree. Plain Rust: the views in `ui::markdown` show what this decides.

/// Whether `path` names a Markdown file (`.md`, `.markdown`, `.mdown`,
/// `.mkd`, any case).
pub fn is_markdown_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    !stem.is_empty() && ["md", "markdown", "mdown", "mkd"].iter().any(|e| ext.eq_ignore_ascii_case(e))
}

/// A commit body split in two: what is read as text, and its trailers
/// (`Co-Authored-By: …`, `Signed-off-by: …`), the last paragraph when every
/// line of it is one (or a continuation of one, indented). Either may be
/// empty; both are trimmed.
pub fn split_trailers(body: &str) -> (&str, &str) {
    let body = body.trim();
    let start = body.rfind("\n\n").map_or(0, |i| i + 2);
    let last = &body[start..];
    let mut lines = last.lines();
    let all_trailers = lines.next().is_some_and(is_trailer) && lines.all(|l| is_trailer(l) || l.starts_with([' ', '\t']));
    if all_trailers { (body[..start].trim_end(), last.trim()) } else { (body, "") }
}

/// `Token: value`: a token of letters, digits and dashes, no space before
/// the colon, a space after it.
fn is_trailer(line: &str) -> bool {
    let Some((token, value)) = line.split_once(':') else { return false };
    !token.is_empty() && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && value.starts_with(' ') && !value.trim().is_empty()
}

/// Whether a commit body was written in Markdown: it has markup that only
/// Markdown gives a meaning to. A fence, an ATX heading, a table's
/// delimiter row, a task item, or in a line of text a code span, a link,
/// an image or strong emphasis. Bullets, numbered lines and `>` quotes
/// alone do not count: plain bodies use them too, and read well as written.
/// Indented lines (four spaces, a tab) are not looked at: a plain body's
/// pasted output.
pub fn reads_as_markdown(body: &str) -> bool {
    body.lines().any(|line| {
        if line.starts_with("    ") || line.starts_with('\t') {
            return false;
        }
        let t = line.trim_start();
        is_fence(t) || is_heading(t) || is_table_delimiter(t) || is_task_item(t) || has_inline_markup(t)
    })
}

fn is_fence(t: &str) -> bool {
    t.starts_with("```") || t.starts_with("~~~")
}

/// `# Title` to `###### Title`: hashes, a space, then text.
fn is_heading(t: &str) -> bool {
    let hashes = t.bytes().take_while(|b| *b == b'#').count();
    (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') && !t[hashes..].trim().is_empty()
}

/// `| --- | :-: |`: cells of dashes, each between optional colons, set off
/// by pipes (a leading pipe, or two cells at least).
fn is_table_delimiter(t: &str) -> bool {
    let t = t.trim_end();
    if !t.contains('|') {
        return false;
    }
    let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
    (t.starts_with('|') || cells.len() >= 2)
        && cells.iter().all(|c| {
            let dashes = c.strip_prefix(':').unwrap_or(c);
            let dashes = dashes.strip_suffix(':').unwrap_or(dashes);
            !dashes.is_empty() && dashes.bytes().all(|b| b == b'-')
        })
}

/// `- [ ] task`, `* [x] done`.
fn is_task_item(t: &str) -> bool {
    let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) else { return false };
    ["[ ] ", "[x] ", "[X] "].iter().any(|b| rest.starts_with(b))
}

/// A code span (`` `x` ``), a link (`[a](b)`), an image (`![a](b)`) or
/// strong emphasis (`**a**`) in the line.
fn has_inline_markup(t: &str) -> bool {
    has_code_span(t) || has_link(t) || has_strong(t)
}

fn has_code_span(t: &str) -> bool {
    let mut rest = t;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        if let Some(close) = after.find('`') {
            if close > 0 && !after[..close].trim().is_empty() {
                return true;
            }
            rest = &after[close + 1..];
        } else {
            return false;
        }
    }
    false
}

fn has_link(t: &str) -> bool {
    let mut rest = t;
    while let Some(mid) = rest.find("](") {
        let before = &rest[..mid];
        let after = &rest[mid + 2..];
        let text_ok = before.rfind('[').is_some_and(|open| mid > open + 1);
        let url_ok = after.find(')').is_some_and(|close| close > 0 && !after[..close].contains(char::is_whitespace));
        if text_ok && url_ok {
            return true;
        }
        rest = after;
    }
    false
}

fn has_strong(t: &str) -> bool {
    let Some(open) = t.find("**") else { return false };
    let after = &t[open + 2..];
    after.find("**").is_some_and(|close| close > 0 && !after.starts_with(' ') && !after[..close].ends_with(' '))
}

/// Where the image `src` of the Markdown file `file` (a path in the
/// repository) is in the repository: a relative path resolved against the
/// file's folder (a leading `/` against the root), when no part climbs
/// above the root. `None` for a URL (`https:`, `data:`, …), an anchor, or
/// a path that leaves the repository.
pub fn local_image(file: &str, src: &str) -> Option<String> {
    let src = src.split(['?', '#']).next().unwrap_or_default();
    if src.is_empty() || src.contains("://") || src.starts_with("data:") || src.starts_with("mailto:") {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    let (base, rel) = match src.strip_prefix('/') {
        Some(rel) => ("", rel),
        None => (file.rsplit_once('/').map_or("", |(dir, _)| dir), src),
    };
    for part in base.split('/').chain(rel.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Whether `url` opens in the browser (or another app): it has a scheme
/// githago hands to the system. Anchors and relative paths do not.
pub fn opens_outside(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["https://", "http://", "mailto:"].iter().any(|s| lower.starts_with(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_paths() {
        for yes in ["README.md", "docs/a.MD", "x/y.markdown", "notes.mdown", "a.mkd"] {
            assert!(is_markdown_path(yes), "{yes}");
        }
        for no in ["README", "a.md.txt", "src/main.rs", ".md", "docs.md/file.txt"] {
            assert!(!is_markdown_path(no), "{no}");
        }
    }

    #[test]
    fn trailers_are_the_last_paragraph_of_trailers() {
        let body = "Did a thing.\n\nCo-Authored-By: A <a@b.c>\nSigned-off-by: B <b@c.d>\n";
        assert_eq!(split_trailers(body), ("Did a thing.", "Co-Authored-By: A <a@b.c>\nSigned-off-by: B <b@c.d>"));
        // A paragraph with a plain line in it is text.
        let mixed = "Did a thing.\n\nNote: this is it\nand more words";
        assert_eq!(split_trailers(mixed), (mixed, ""));
        // Only trailers.
        assert_eq!(split_trailers("Fixes: #12"), ("", "Fixes: #12"));
        // A continuation line, indented.
        let cont = "Text.\n\nCo-Authored-By: A\n  continued <a@b>";
        assert_eq!(split_trailers(cont).1, "Co-Authored-By: A\n  continued <a@b>");
        // "Note : x" and "A sentence: with words" are not trailers.
        assert_eq!(split_trailers("Text.\n\nA sentence: with words").1, "");
        assert_eq!(split_trailers("").0, "");
    }

    #[test]
    fn markdown_bodies_are_told_by_their_markup() {
        for md in [
            "## Why\nBecause.",
            "Run:\n```sh\ncargo test\n```",
            "Calls `parse()` once.",
            "See [the docs](https://example.com).",
            "![shot](a.png)",
            "This is **important** now.",
            "| a | b |\n| --- | :-: |\n| 1 | 2 |",
            "- [ ] todo\n- [x] done",
        ] {
            assert!(reads_as_markdown(md), "{md}");
        }
    }

    #[test]
    fn plain_bodies_stay_plain() {
        for plain in [
            "Fix the crash on start.\n\nThe parser read past the end.",
            "Changes:\n  foo.c: did x\n  bar.c: did y",
            "- one\n- two\n* three",
            "1. first\n2. second",
            "> quoted from the thread\nreply",
            "#123 was the issue; costs $5 and 2 * 3 = 6",
            "    indented `output` stays [a](b)",
            "Vec<String> and a_b_c and **",
            "an empty `` pair",
            "a - b | c",
            "|",
            "[not a link] (with a space)",
        ] {
            assert!(!reads_as_markdown(plain), "{plain}");
        }
    }

    #[test]
    fn local_images_resolve_in_the_repository() {
        assert_eq!(local_image("docs/guide.md", "img/a.png").as_deref(), Some("docs/img/a.png"));
        assert_eq!(local_image("docs/guide.md", "../shot.png?raw=1").as_deref(), Some("shot.png"));
        assert_eq!(local_image("README.md", "./assets/icon.png").as_deref(), Some("assets/icon.png"));
        assert_eq!(local_image("docs/guide.md", "/assets/x.png").as_deref(), Some("assets/x.png"));
        assert_eq!(local_image("README.md", "../../etc/passwd"), None);
        assert_eq!(local_image("README.md", "https://example.com/a.png"), None);
        assert_eq!(local_image("README.md", "data:image/png;base64,AA"), None);
    }

    #[test]
    fn what_opens_outside() {
        assert!(opens_outside("https://example.com"));
        assert!(opens_outside("HTTP://x"));
        assert!(opens_outside("mailto:a@b.c"));
        assert!(!opens_outside("#section"));
        assert!(!opens_outside("docs/a.md"));
        assert!(!opens_outside("javascript:alert(1)"));
        assert!(!opens_outside("file:///etc/passwd"));
    }
}
