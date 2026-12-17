//! Lint and drift checks for SVG masters that have not migrated to the
//! semantic role format.
//! Provenance: CamCraft's original icon pipeline (#661).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

use crate::icons::PNG_PX;

const GRID: f32 = 24.0;
const WEIGHTS: [&str; 2] = ["1.5", "2"];

pub(crate) fn lint(text: &str) -> Vec<String> {
    let mut bad = Vec::new();
    let lower = text.to_ascii_lowercase();
    for banned in [
        "<image",
        "<script",
        "<text",
        "<foreignobject",
        "<style",
        "href",
        "url(",
        "font",
        "@import",
    ] {
        if lower.contains(banned) {
            bad.push(format!("contains '{banned}' (shapes only)"));
        }
    }
    let root_tag = lower
        .split_once("<svg")
        .map(|(_, rest)| rest.split('>').next().unwrap_or(""))
        .unwrap_or("");
    if root_tag.is_empty() {
        bad.push("no <svg> root".into());
    }
    if !root_tag.contains("viewbox=\"0 0 24 24\"") {
        bad.push("root must carry viewBox=\"0 0 24 24\"".into());
    }
    if root_tag.contains(" width=") || root_tag.contains(" height=") {
        bad.push("root must carry no intrinsic width/height".into());
    }
    for cap in ["butt", "square", "miter", "bevel"] {
        if lower.contains(&format!("\"{cap}\"")) {
            bad.push(format!("'{cap}' cap/join (round only)"));
        }
    }
    if !root_tag.contains("stroke-linecap=\"round\"")
        || !root_tag.contains("stroke-linejoin=\"round\"")
    {
        bad.push("root must set stroke-linecap and stroke-linejoin to round".into());
    }
    let mut rest = lower.as_str();
    while let Some(i) = rest.find("stroke-width=\"") {
        let tail = &rest[i + 14..];
        let value = tail.split('"').next().unwrap_or("");
        if !WEIGHTS.contains(&value) {
            bad.push(format!(
                "stroke-width {value} (allowed: {})",
                WEIGHTS.join(", ")
            ));
        }
        rest = tail;
    }
    bad
}

pub(crate) fn masters(root: &Path, semantic: &BTreeSet<String>) -> Result<Vec<PathBuf>, String> {
    let dir = root.join("assets/ui/svg");
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.extension().is_some_and(|extension| extension == "svg")
            && path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| !semantic.contains(stem))
        {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

fn stem(path: &Path) -> Result<String, String> {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(String::from)
        .ok_or_else(|| format!("{}: no file stem", path.display()))
}

fn render(svg: &[u8]) -> Result<Pixmap, String> {
    let tree =
        usvg::Tree::from_data(svg, &usvg::Options::default()).map_err(|error| error.to_string())?;
    let mut pixmap = Pixmap::new(PNG_PX, PNG_PX).ok_or("cannot allocate an icon pixmap")?;
    resvg::render(
        &tree,
        Transform::from_scale(PNG_PX as f32 / GRID, PNG_PX as f32 / GRID),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

pub(crate) fn bake(
    root: &Path,
    semantic: &BTreeSet<String>,
) -> Result<Vec<(PathBuf, Pixmap)>, String> {
    let mut out = Vec::new();
    for master in masters(root, semantic)? {
        let name = stem(&master)?;
        let bytes = fs::read(&master).map_err(|e| format!("{}: {e}", master.display()))?;
        let bad = lint(&String::from_utf8_lossy(&bytes));
        if !bad.is_empty() {
            return Err(format!("{}.svg: {}", name, bad.join("; ")));
        }
        out.push((
            root.join("assets/ui").join(format!("{name}.png")),
            render(&bytes).map_err(|e| format!("{}.svg: {e}", name))?,
        ));
    }
    Ok(out)
}
