//! The file formats that an importer plugin can give as its result through `model.write`: the formats that
//! CamCraft's own import path reads. An importer entry lists them in its manifest (`formats`), so that the
//! install review shows what the plugin gives before any of its code runs.
//! `ModelFormat::sniff` finds the format of the bytes by their content, so that the host can compare it with
//! the declared formats before the bytes reach the import path.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-1-types.md); the format names are the
//! file extensions of CamCraft's import path (crates/app/src/geometry/import). The content marks are public:
//! ISO 10303-21 (the `ISO-10303-21;` first keyword), the STL file layout (an ASCII `solid` line, or an
//! 80-byte header, a 32-bit facet count and 50 bytes for each facet), the Wavefront OBJ statement keywords,
//! and the ZIP local file header signature (PKWARE APPNOTE.TXT 4.3.7) of a SolidCraft design container.

use std::fmt;

/// One result format of an importer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModelFormat {
    /// STL, binary or ASCII.
    Stl,
    /// Wavefront OBJ.
    Obj,
    /// STEP (ISO 10303-21).
    Step,
    /// A SolidCraft design file.
    Sc,
}

impl ModelFormat {
    /// Each format, in the order that a refusal lists them.
    pub const ALL: [ModelFormat; 4] = [ModelFormat::Stl, ModelFormat::Obj, ModelFormat::Step, ModelFormat::Sc];

    /// The name in the manifest.
    pub fn name(self) -> &'static str {
        match self {
            ModelFormat::Stl => "stl",
            ModelFormat::Obj => "obj",
            ModelFormat::Step => "step",
            ModelFormat::Sc => "sc",
        }
    }

    /// The format with this manifest name. Only the exact lowercase names.
    pub fn parse(name: &str) -> Option<ModelFormat> {
        ModelFormat::ALL.into_iter().find(|f| f.name() == name)
    }

    /// The names of all formats, for a refusal: `stl, obj, step, sc`.
    pub fn names() -> String {
        ModelFormat::ALL.map(ModelFormat::name).join(", ")
    }
}

/// The statement keywords that can start a Wavefront OBJ file.
const OBJ_KEYWORDS: [&str; 12] = ["v", "vt", "vn", "vp", "f", "l", "p", "o", "g", "s", "mtllib", "usemtl"];
/// The size of the head of a binary STL file: the header and the facet count.
const STL_HEAD: usize = 84;
/// The size of one facet record of a binary STL file.
const STL_FACET: u64 = 50;

impl ModelFormat {
    /// The format of `bytes`, found by their content; `None` when the bytes are in no format that the
    /// import path reads. The import path judges the bytes after this: a sniff is not a check.
    pub fn sniff(bytes: &[u8]) -> Option<ModelFormat> {
        if bytes.starts_with(b"PK\x03\x04") {
            return Some(ModelFormat::Sc);
        }
        if starts_with_word(bytes, b"solid") || is_binary_stl(bytes) {
            return Some(ModelFormat::Stl);
        }
        let text = std::str::from_utf8(bytes).ok()?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.trim_start().starts_with("ISO-10303-21;") {
            return Some(ModelFormat::Step);
        }
        let first = text.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#'))?;
        let keyword = first.split_whitespace().next()?;
        let spaced = first.len() > keyword.len();
        (spaced && OBJ_KEYWORDS.contains(&keyword)).then_some(ModelFormat::Obj)
    }
}

/// `bytes` start with `word`, then a space, a line end or the end.
fn starts_with_word(bytes: &[u8], word: &[u8]) -> bool {
    bytes.starts_with(word) && bytes.get(word.len()).is_none_or(|b| b.is_ascii_whitespace())
}

/// A binary STL head: the size fits the facet count exactly, or the head is not text (it has a zero byte
/// or a byte that UTF-8 text never has). The STL reader judges the count and the size.
fn is_binary_stl(bytes: &[u8]) -> bool {
    let Some(head) = bytes.get(..STL_HEAD) else {
        return false;
    };
    let count = head.get(80..).and_then(|c| <[u8; 4]>::try_from(c).ok()).map_or(0, u32::from_le_bytes);
    let fits = u64::from(count).checked_mul(STL_FACET).and_then(|b| b.checked_add(STL_HEAD as u64))
        == Some(bytes.len() as u64);
    // A UTF-8 character that the 84-byte cut splits is still text; only a byte that no text has counts.
    let not_text = matches!(std::str::from_utf8(head), Err(e) if e.error_len().is_some());
    fits || head.contains(&0) || not_text
}

impl fmt::Display for ModelFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
