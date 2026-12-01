//! An image's diff (docs/quality.md, D4): its old and new versions side by
//! side, each with its size in bytes and its dimensions, instead of git's
//! "Binary files differ". Plain Rust: which files are images, their
//! dimensions read from their headers, and where each version is.

use std::path::Path;

/// The extensions shown as images.
const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// An image this big or bigger is not read into memory: its side says
/// how big it is, with no picture.
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// The media type of `path` by its extension, when it is an image the
/// diff shows as one.
pub fn image_type(path: &str) -> Option<&'static str> {
    let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) || path.ends_with('/') {
        return None;
    }
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/svg+xml",
    })
}

/// The media type `bytes` start with: a binary file git cannot diff whose
/// name says nothing may still be an image.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// An image's width and height in pixels, from its header (an SVG's from
/// its `width` and `height`, else its `viewBox`); `None` when they can't
/// be read.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let be16 = |b: &[u8], at: usize| -> Option<u32> { Some(u32::from(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]))) };
    let le16 = |b: &[u8], at: usize| -> Option<u32> { Some(u32::from(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]))) };
    let le24 = |b: &[u8], at: usize| -> Option<u32> { Some(u32::from_le_bytes([*b.get(at)?, *b.get(at + 1)?, *b.get(at + 2)?, 0])) };
    let be32 = |b: &[u8], at: usize| -> Option<u32> { Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?)) };
    match sniff(bytes) {
        Some("image/png") => Some((be32(bytes, 16)?, be32(bytes, 20)?)),
        Some("image/gif") => Some((le16(bytes, 6)?, le16(bytes, 8)?)),
        Some("image/jpeg") => {
            // Markers to the first start of frame (SOF0–SOF15 but DHT,
            // JPG and DAC): its height, then its width.
            let mut at = 2;
            while at + 9 < bytes.len() {
                if bytes[at] != 0xFF {
                    return None;
                }
                let marker = bytes[at + 1];
                if marker == 0xFF {
                    at += 1;
                    continue;
                }
                let len = be16(bytes, at + 2)? as usize;
                if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                    return Some((be16(bytes, at + 7)?, be16(bytes, at + 5)?));
                }
                at += 2 + len;
            }
            None
        }
        Some("image/webp") => match bytes.get(12..16)? {
            b"VP8 " => Some((le16(bytes, 26)? & 0x3FFF, le16(bytes, 28)? & 0x3FFF)),
            b"VP8L" => {
                let b = bytes.get(21..25)?;
                let bits = u32::from_le_bytes(b.try_into().ok()?);
                Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
            }
            b"VP8X" => Some((le24(bytes, 24)? + 1, le24(bytes, 27)? + 1)),
            _ => None,
        },
        _ => svg_dimensions(bytes),
    }
}

/// An SVG's `width` and `height` (in pixels or unitless), else its
/// `viewBox`'s.
fn svg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(bytes.get(..bytes.len().min(64 * 1024))?).ok()?;
    let start = text.find("<svg")?;
    let tag = &text[start..start + text[start..].find('>')?];
    let attr = |name: &str| -> Option<&str> {
        let mut rest = tag;
        loop {
            let at = rest.find(name)?;
            let before = rest[..at].chars().last();
            let after = &rest[at + name.len()..];
            if before.is_some_and(char::is_whitespace) && after.trim_start().starts_with('=') {
                let after = after.trim_start()[1..].trim_start();
                let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
                let value = &after[1..];
                return Some(&value[..value.find(quote)?]);
            }
            rest = after;
        }
    };
    let number = |v: &str| -> Option<u32> {
        let v = v.trim();
        let v = v.strip_suffix("px").unwrap_or(v);
        let n: f64 = v.parse().ok()?;
        (n.is_finite() && n > 0.0).then(|| n.round() as u32)
    };
    if let (Some(w), Some(h)) = (attr("width").and_then(number), attr("height").and_then(number)) {
        return Some((w, h));
    }
    let view: Vec<f64> = attr("viewBox")?.split([' ', ',']).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
    match view[..] {
        [_, _, w, h] if w > 0.0 && h > 0.0 => Some((w.round() as u32, h.round() as u32)),
        _ => None,
    }
}

/// Where a version of a file is: a blob git names (`HEAD:a.png`,
/// `:a.png` for the index), or the work tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Version {
    Blob(String),
    WorkTree(String),
}

/// One side of an image's diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    /// The `data:` URI an image element shows it by, built once as it is
    /// read; `None` when it is too big to read ([`MAX_BYTES`]).
    uri: Option<std::sync::Arc<str>>,
    pub mime: &'static str,
    /// Its size on disk, in bytes.
    pub size: u64,
    pub dimensions: Option<(u32, u32)>,
}

impl Side {
    /// The side of `bytes` (empty: too big to read) of type `mime`, `size`
    /// bytes on disk.
    pub fn new(bytes: &[u8], mime: &'static str, size: u64) -> Self {
        let uri = (!bytes.is_empty()).then(|| format!("data:{mime};base64,{}", base64(bytes)).into());
        Self { uri, mime, size, dimensions: dimensions(bytes) }
    }

    /// `1.2 KB · 640 × 480`.
    pub fn caption(&self) -> String {
        let size = crate::diff_options::byte_size(self.size);
        match self.dimensions {
            Some((w, h)) => format!("{size} · {w} × {h}"),
            None => size,
        }
    }

    /// The `data:` URI an image element shows it by; `None` for one too big
    /// to read. Shared, not built again.
    pub fn data_uri(&self) -> Option<std::sync::Arc<str>> {
        self.uri.clone()
    }
}

/// An image's two sides: `None` for an added file's old side or a deleted
/// file's new side.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImagePair {
    pub old: Option<Side>,
    pub new: Option<Side>,
}

/// Reads `version` of a file in `root`: its side, or `None` when it is
/// not there (or not an image this knows).
pub fn read(root: &Path, version: &Version, mime_by_name: Option<&'static str>) -> Option<Side> {
    let (bytes, size) = match version {
        Version::WorkTree(path) => {
            let file = root.join(path);
            let size = std::fs::metadata(&file).ok()?.len();
            if size >= MAX_BYTES { (Vec::new(), size) } else { (std::fs::read(&file).ok()?, size) }
        }
        Version::Blob(spec) => {
            let size: u64 = crate::git::git(root, &["cat-file", "-s", spec]).ok()?.trim().parse().ok()?;
            if size >= MAX_BYTES { (Vec::new(), size) } else { (crate::git::git_bytes(root, &["cat-file", "blob", spec], 0).ok()?, size) }
        }
    };
    let mime = sniff(&bytes).or(mime_by_name)?;
    Some(Side::new(&bytes, mime, size))
}

/// Standard base64, padded.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A PNG header of `w` × `h` (enough for its dimensions).
    pub(crate) fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0]);
        b
    }

    #[test]
    fn images_by_name() {
        assert_eq!(image_type("a/b/logo.PNG"), Some("image/png"));
        assert_eq!(image_type("photo.jpeg"), Some("image/jpeg"));
        assert_eq!(image_type("x.jpg"), Some("image/jpeg"));
        assert_eq!(image_type("anim.gif"), Some("image/gif"));
        assert_eq!(image_type("p.webp"), Some("image/webp"));
        assert_eq!(image_type("icon.svg"), Some("image/svg+xml"));
        assert_eq!(image_type("notes.txt"), None);
        assert_eq!(image_type("Makefile"), None);
        assert_eq!(image_type("png"), None);
    }

    #[test]
    fn dimensions_from_headers() {
        assert_eq!(dimensions(&png(640, 480)), Some((640, 480)));
        let gif = [b"GIF89a".as_slice(), &[0x20, 0x01, 0x10, 0x00], &[0; 8]].concat();
        assert_eq!(dimensions(&gif), Some((288, 16)));
        // A JPEG: SOI, an APP0 segment, then SOF0 (height 200, width 300).
        let jpeg = [
            &[0xFF, 0xD8][..],
            &[0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00],
            &[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0xC8, 0x01, 0x2C, 0x03],
            &[0; 12],
        ]
        .concat();
        assert_eq!(dimensions(&jpeg), Some((300, 200)));
        // WebP, lossless: 14-bit width − 1 and height − 1.
        let bits: u32 = (100 - 1) | ((50 - 1) << 14);
        let webp = [b"RIFF".as_slice(), &[0; 4], b"WEBPVP8L", &[0; 4], &[0x2F], &bits.to_le_bytes(), &[0; 4]].concat();
        assert_eq!(dimensions(&webp), Some((100, 50)));
        // WebP, extended: 24-bit width − 1 and height − 1.
        let webp = [b"RIFF".as_slice(), &[0; 4], b"WEBPVP8X", &[0; 8], &[0x1F, 0x03, 0x00], &[0xDF, 0x01, 0x00], &[0; 4]].concat();
        assert_eq!(dimensions(&webp), Some((800, 480)));
        assert_eq!(dimensions(b"not an image"), None);
        assert_eq!(dimensions(&png(1, 1)[..20]), None, "a header cut short");
    }

    #[test]
    fn svg_dimensions_from_attributes_or_view_box() {
        assert_eq!(dimensions(br#"<?xml version="1.0"?><svg xmlns="x" width="24" height="16px">"#), Some((24, 16)));
        assert_eq!(dimensions(br#"<svg viewBox="0 0 48 32" stroke-width="2">"#), Some((48, 32)));
        assert_eq!(dimensions(br#"<svg width='10' viewBox="0,0,30,20">"#), Some((30, 20)), "one size alone: the view box");
        assert_eq!(dimensions(b"<svg>"), None);
    }

    #[test]
    fn sides_say_their_size_and_dimensions() {
        let side = Side::new(&png(640, 480), "image/png", 1536);
        assert_eq!(side.caption(), "1.5 KB · 640 × 480");
        assert!(side.data_uri().unwrap().starts_with("data:image/png;base64,iVBORw0KGgo"));
        // Built once: every read shares it.
        assert!(std::sync::Arc::ptr_eq(&side.data_uri().unwrap(), &side.clone().data_uri().unwrap()));
        let big = Side::new(&[], "image/png", MAX_BYTES);
        assert_eq!(big.caption(), "32.0 MB");
        assert_eq!(big.data_uri(), None);
    }

    #[test]
    fn base64_pads() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFF, 0xEF]), "/+8=");
    }
}
