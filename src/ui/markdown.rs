//! Markdown in the app's type (docs/design/markdown-rendering.md): nsh's
//! `TextView` with its parts set in githago's tokens. Two scales: `Pane`
//! for a body under a pane's Title (a commit's message, a pull request's
//! description), `Page` for a document that is the whole middle (a
//! Markdown file in the file view). Links open in the browser; images are
//! not fetched from the network (a chip that opens them), a document's own
//! images come from the work tree.

use std::path::PathBuf;

use nsh_base::text_view::Image;
use nsh_base::{
    MarkdownOptions, TextViewCodeAction, TextViewImageContext, TextViewLinkPressEvent, TextViewPart as P, TextViewParts, text_view, theme,
};
use nsh_core::element::{ImageSrc, InContext};
use nsh_core::prelude::*;

use super::icons::{Icon, icon};
use super::theme::typography::{Type, sized};
use super::theme::{radius, size, zpx};
use crate::markdown::{local_image, opens_outside};

/// How large a document's type is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scale {
    /// Under a pane's Title (18 light): headings stay below it.
    Pane,
    /// A document of its own, the middle pane's width.
    Page,
}

/// What a document is, for how it reads.
#[derive(Clone, PartialEq, Debug)]
pub struct Doc {
    pub scale: Scale,
    /// Single line breaks stay breaks (a commit's hard-wrapped lines, a
    /// pull request's description as GitHub shows it), not spaces.
    pub line_breaks: bool,
    /// HTML in it is read (`<details>`, `<img>`, comments hidden), as
    /// GitHub reads a description or a README; off, `<T>` stays text.
    pub html: bool,
    /// The work tree and the file's path in it: relative images load from
    /// there.
    pub file: Option<(PathBuf, String)>,
}

impl Doc {
    /// A commit's message body.
    pub fn commit() -> Self {
        Self { scale: Scale::Pane, line_breaks: true, html: false, file: None }
    }
    /// A pull request's description.
    pub fn pull() -> Self {
        Self { scale: Scale::Pane, line_breaks: true, html: true, file: None }
    }
    /// The Markdown file `path` of the work tree at `root`.
    pub fn file(root: PathBuf, path: String) -> Self {
        Self { scale: Scale::Page, line_breaks: false, html: true, file: Some((root, path)) }
    }
}

/// Heading sizes / line heights by level, 1 to 6.
fn heading(scale: Scale, level: usize) -> (f32, f32) {
    const PANE: [(f32, f32); 6] = [(16.0, 24.0), (15.0, 22.0), (14.0, 20.0), (13.0, 20.0), (13.0, 20.0), (12.0, 16.0)];
    const PAGE: [(f32, f32); 6] = [(24.0, 32.0), (18.0, 28.0), (16.0, 24.0), (14.0, 20.0), (13.0, 20.0), (12.0, 16.0)];
    match scale {
        Scale::Pane => PANE[level - 1],
        Scale::Page => PAGE[level - 1],
    }
}

fn mono() -> SharedString {
    theme().font_mono.clone().unwrap_or_else(|| "Menlo".into())
}

/// The parts of a document in the app's tokens: Body text, semibold
/// headings in the scale's sizes, code in mono on a `secondary` fill with
/// no border (flat), links in the accent with a pointer, quotes muted.
pub fn parts(scale: Scale) -> TextViewParts {
    let (body, line) = match scale {
        Scale::Pane => (14.0, 20.0),
        Scale::Page => (14.0, 22.0),
    };
    let mut parts = TextViewParts::new()
        .part(P::Root, move |s| {
            sized(s, body, line).text_color(move || theme().foreground).gap(zpx(match scale {
                Scale::Pane => 8.0,
                Scale::Page => 12.0,
            }))
        })
        .part(P::Heading, |s| s.font_weight(FontWeight::SEMIBOLD).text_color(move || theme().foreground))
        .part(P::Code, |s| sized(s, 12.0, 16.0).font_family(mono).bg(move || theme().secondary).rounded(radius::sm))
        .part(P::Keyboard, |s| sized(s, 12.0, 16.0).font_family(mono).bg(move || theme().secondary).rounded(radius::sm))
        .part(P::CodeBlock, |s| s.bg(move || theme().secondary).border_color(move || theme().secondary).rounded(radius::md))
        .part(P::CodeBlockCode, |s| {
            sized(s, 12.0, 18.0).font_family(mono).text_color(move || theme().foreground).px(zpx(12.0)).py(zpx(10.0))
        })
        .part(P::Link, |s| s.text_color(move || theme().primary).cursor_pointer())
        .part(P::Blockquote, |s| s.text_color(move || theme().muted_foreground).border_color(move || theme().border))
        .part(P::ListMarker, |s| s.text_color(move || theme().muted_foreground))
        .part(P::TableCell, |s| sized(s, 13.0, 18.0))
        .part(P::TableHeaderCell, |s| s.font_weight(FontWeight::SEMIBOLD))
        .part(P::Rule, |s| s.border_color(move || theme().border))
        .part(P::FootnoteLabel, |s| s.text_color(move || theme().muted_foreground));
    for (level, part) in [P::Heading1, P::Heading2, P::Heading3, P::Heading4, P::Heading5, P::Heading6].into_iter().enumerate() {
        let (size, line) = heading(scale, level + 1);
        parts = parts.part(part, move |s| sized(s, size, line).letter_spacing(px(0.0)));
    }
    parts
}

/// Opens `url` in the browser when it is one githago hands to the system;
/// an anchor or a path in the repository does nothing.
pub fn open_link(url: &str) {
    if opens_outside(url) {
        drop(open_url(url.trim().to_owned()));
    }
}

/// An image that is not drawn: its glyph and its words (alt text, else
/// its file name) in Meta on a `secondary` chip. A press opens it in the
/// browser (`TextView` reports the press; see [`markdown`]).
fn image_chip(image: &Image) -> View {
    let name = image.src.rsplit('/').next().unwrap_or_default().split(['?', '#']).next().unwrap_or_default().to_owned();
    let words = if image.alt.trim().is_empty() { name } else { image.alt.trim().to_owned() };
    view()
        .flex_row()
        .items_center()
        .self_start()
        .gap(zpx(4.0))
        .h(zpx(size::CHIP))
        .px(zpx(6.0))
        .rounded(radius::sm)
        .bg(move || theme().secondary)
        .cursor_pointer()
        .child(icon(Icon::External, 12.0).text_color(move || theme().muted_foreground))
        .child(Type::Meta.apply(text(format!("Image · {words}"))).truncate())
}

/// The image of a document: from the work tree when the document is a file
/// of it and the image is a picture there (read once, as the image diff
/// reads one: a `data:` URI), fitted to the text's width; else a chip.
fn image_of(image: &Image, file: Option<&(PathBuf, String)>) -> AnyElement {
    let uri = file.and_then(|(root, path)| {
        let rel = local_image(path, &image.src)?;
        let by_name = crate::image_diff::image_type(&rel);
        crate::image_diff::read(root, &crate::image_diff::Version::WorkTree(rel), by_name)?.data_uri()
    });
    match uri {
        Some(uri) => nsh_core::element::image(ImageSrc::from(SharedString::from(uri.to_string())))
            .object_fit(ResizeMode::ScaleDown)
            .max_w(relative(1.0))
            .max_h(zpx(480.0))
            .self_start()
            .label(SharedString::from(image.alt.clone()))
            .into_element(),
        None => image_chip(image).into_element(),
    }
}

/// `source` as a document. Made again when the zoom changes (the parts are
/// set at its scale); `source` is read untracked, once: make it again for
/// another text.
pub fn markdown(source: SharedString, doc: Doc) -> impl IntoElement {
    let file = doc.file.clone();
    let options = MarkdownOptions { math: false, html: doc.html, preserve_line_breaks: doc.line_breaks, ..MarkdownOptions::default() };
    // The parts are a context of the text view's: each document gets its
    // own scope, so the pane's scale never reaches the file view's.
    dynamic(move || {
        let _zoom = super::theme::z();
        let (source, options, file, scale) = (source.clone(), options, file.clone(), doc.scale);
        untracked(move || {
            provide_context(parts(scale));
            text_view()
                .markdown(Some(source))
                .options(options)
                .selectable(true)
                .code_block_actions(vec![TextViewCodeAction::new("copy").with_label("Copy code")])
                .render_image(move |InContext(image, _): &InContext<Image, TextViewImageContext>| image_of(image, file.as_ref()))
                .on_link_press(|e: &TextViewLinkPressEvent| open_link(&e.url))
                .on_image_press(|image: &Image| open_link(&image.src))
                .w_full()
                .min_w(px(0.0))
                .into_element()
        })
    })
}
