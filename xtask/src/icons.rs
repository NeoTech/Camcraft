//! `cargo xtask icons`: validates each semantic master and bakes its mono,
//! light and dark PNGs. The app embeds the PNGs, not an SVG parser.
//! Provenance: CamCraft's icon pipeline (#661); rasterization by resvg.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use resvg::tiny_skia::Pixmap;

use crate::icon_badge;
use crate::icon_legacy;
use crate::icon_manifest;
use crate::icon_palette;
use crate::icon_role_map;
pub(crate) use crate::icon_run::run;
use crate::icon_svg::{self, Paint};

pub(crate) const PNG_PX: u32 = 32;
const TOLERANCE: u8 = 8;
const MANIFEST: &str = "assets/ui/icon-manifest.tsv";
const RUNTIME_PALETTE: &str = "crates/ui/src/egui_app/icon_palette_generated.rs";

pub(crate) const BATCHES: [(&str, &str); 7] = [
    ("badges", "Status badges"),
    ("chrome", "Core chrome"),
    ("actions", "CamCraft actions"),
    ("tree", "Browser tree"),
    ("tabs", "Operation sections"),
    ("tools", "Tool kinds"),
    ("operations", "Operations"),
];

pub(crate) struct Slot {
    pub(crate) variant: String,
    pub(crate) stem: String,
    pub(crate) key: String,
    pub(crate) colour: bool,
    pub(crate) small: bool,
}

impl Slot {
    pub(crate) fn batch(&self) -> usize {
        match self.stem.split_once('-').map(|(prefix, _)| prefix) {
            Some("badge") => 0,
            Some("act") => 2,
            Some("tree") => 3,
            Some("sec") => 4,
            Some("tool") => 5,
            Some("op") => 6,
            _ => 1,
        }
    }

    pub(crate) fn spatial(&self) -> bool {
        self.stem.starts_with("op-")
            || self.stem.starts_with("tool-")
            || matches!(
                self.stem.as_str(),
                "act-frame-all" | "tree-stock" | "tree-part" | "tree-fixture" | "tree-machine"
            )
    }
}

pub(crate) fn inventory(root: &Path) -> Result<Vec<Slot>, String> {
    let path = root.join("crates/ui/src/egui_app/icons.rs");
    let source = read(&path)?;
    let (body, _) = source
        .split_once("icon_table! {")
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .ok_or("icons.rs: no icon_table invocation")?;
    let row = Regex::new(
        r#"^(\w+)\s*=>\s*"([a-z0-9-]+)",\s*"([a-z0-9-]+)"(?:,\s*(colour))?(?:,\s*(small))?;$"#,
    )
    .map_err(|e| e.to_string())?;
    let mut variants = BTreeSet::new();
    let mut stems = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut slots = Vec::new();
    for line in body
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with("#["))
    {
        let m = row
            .captures(line)
            .ok_or_else(|| format!("icons.rs: invalid icon row: {line}"))?;
        if !variants.insert(m[1].to_owned())
            || !stems.insert(m[2].to_owned())
            || !keys.insert(m[3].to_owned())
        {
            return Err(format!("icons.rs: duplicate variant, stem or key: {line}"));
        }
        if m.get(5).is_some() && m.get(4).is_none() {
            return Err(format!("icons.rs: small needs colour: {line}"));
        }
        slots.push(Slot {
            variant: m[1].into(),
            stem: m[2].into(),
            key: m[3].into(),
            colour: m.get(4).is_some(),
            small: m.get(5).is_some(),
        });
    }
    if slots.is_empty() {
        return Err("icons.rs: empty icon table".into());
    }
    slots.sort_by(|a, b| (a.batch(), &a.stem).cmp(&(b.batch(), &b.stem)));
    Ok(slots)
}

pub(crate) struct Artwork {
    pub(crate) slot: Slot,
    standard: [String; 3],
    small: Option<[String; 3]>,
}

impl Artwork {
    pub(crate) fn view(&self, paint: usize, px: u32) -> &str {
        if px <= crate::icon_badge_layout::ROW_EDGE
            && let Some(small) = &self.small
        {
            return &small[paint];
        }
        &self.standard[paint]
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn prepare(path: &Path, badge: bool, spatial: bool) -> Result<[String; 3], String> {
    let text = read(path)?;
    let checked = || {
        let doc = icon_svg::master(&text, spatial)?;
        let svg = Paint::ASSETS.map(|paint| icon_svg::resolve(&doc, paint));
        icon_svg::check_ink(&svg[0])?;
        icon_svg::check_ink(&svg[1])?;
        if badge {
            icon_badge::check_badge(&svg[1])?;
        }
        Ok::<_, String>(svg)
    };
    checked().map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn artwork(root: &Path, batch: Option<usize>) -> Result<Vec<Artwork>, String> {
    let dir = root.join("assets/ui/svg");
    let slots = inventory(root)?;
    if batch.is_none() {
        check_inventory(&dir, slots.iter().filter(|slot| slot.colour), false)?;
        check_inventory(
            &dir.join("small"),
            slots.iter().filter(|slot| slot.colour && slot.small),
            true,
        )?;
    }
    let mut artwork = Vec::new();
    let mut silhouettes = std::collections::HashMap::new();
    for slot in slots
        .into_iter()
        .filter(|slot| slot.colour && batch.is_none_or(|b| slot.batch() == b))
    {
        let file = format!("{}.svg", slot.stem);
        let badge = slot.batch() == 0;
        let standard = prepare(&dir.join(&file), badge, slot.spatial())?;
        let small = slot
            .small
            .then(|| prepare(&dir.join("small").join(file), badge, slot.spatial()))
            .transpose()?;
        let item = Artwork {
            slot,
            standard,
            small,
        };
        for px in [9, 12, 16, 24] {
            let stamp = icon_svg::render(item.view(0, px), px)?;
            let ink: Vec<_> = stamp.pixels().iter().map(|p| p.alpha()).collect();
            if stamp.pixels().iter().all(|p| p.alpha() == 0) {
                return Err(format!("{}: no monochrome ink at {px} px", item.slot.stem));
            }
            let dense = ink.iter().filter(|&&a| a >= 128).count();
            if dense < 4 {
                eprintln!(
                    "icons: review {} at {px} px - {dense} pixels at 50% opacity",
                    item.slot.stem
                );
            }
            if let Some(other) = silhouettes.insert((px, ink), item.slot.stem.clone()) {
                return Err(format!(
                    "{} and {other} have identical monochrome alpha rasters at {px} px",
                    item.slot.stem
                ));
            }
        }
        artwork.push(item);
    }
    Ok(artwork)
}

fn check_inventory<'a>(
    dir: &Path,
    slots: impl Iterator<Item = &'a Slot>,
    reject_extra: bool,
) -> Result<(), String> {
    let expected = slots
        .map(|s| format!("{}.svg", s.stem))
        .collect::<BTreeSet<_>>();
    let mut files = BTreeSet::new();
    if !expected.is_empty() || dir.exists() {
        for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
            if entry.path().extension().is_some_and(|ext| ext == "svg") {
                files.insert(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    let missing = expected.difference(&files).collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!(
            "{}: missing colour masters {:?}",
            dir.display(),
            missing,
        ));
    }
    let extra = files.difference(&expected).collect::<Vec<_>>();
    if reject_extra && !extra.is_empty() {
        return Err(format!(
            "{}: unregistered semantic masters {:?}",
            dir.display(),
            extra,
        ));
    }
    Ok(())
}

fn bake(root: &Path, batch: Option<usize>) -> Result<Vec<(PathBuf, Pixmap)>, String> {
    let ui = root.join("assets/ui");
    let variants = ui.join("icon-variants");
    let mut images = Vec::new();
    for item in artwork(root, batch)? {
        let name = format!("{}.png", item.slot.stem);
        let master = root
            .join("assets/ui/svg")
            .join(format!("{}.svg", item.slot.stem));
        let source = read(&master)?;
        let doc = icon_svg::master(&source, item.slot.spatial())?;
        images.push((
            variants.join("roles").join(&name),
            icon_role_map::role_map(&doc)?,
        ));
        for (i, paint) in Paint::ASSETS.into_iter().enumerate() {
            let dir = if i == 0 {
                ui.clone()
            } else {
                variants.join(paint.folder())
            };
            images.push((
                dir.join(&name),
                icon_svg::render(&item.standard[i], PNG_PX)?,
            ));
            if let Some(small) = &item.small {
                let dir = variants.join("small").join(paint.folder());
                images.push((dir.join(&name), icon_svg::render(&small[i], PNG_PX)?));
            }
        }
        if item.small.is_some() {
            let master = root
                .join("assets/ui/svg/small")
                .join(format!("{}.svg", item.slot.stem));
            let source = read(&master)?;
            let doc = icon_svg::master(&source, item.slot.spatial())?;
            images.push((
                variants.join("small").join("roles").join(&name),
                icon_role_map::role_map(&doc)?,
            ));
        }
    }
    if batch.is_none() || batch == Some(0) {
        images.push((
            variants.join("badge-knockout.png"),
            icon_badge::badge_mask(PNG_PX)?,
        ));
    }
    if batch.is_none() {
        let semantic = inventory(root)?
            .into_iter()
            .filter(|slot| slot.colour)
            .map(|slot| slot.stem)
            .collect::<BTreeSet<_>>();
        images.extend(icon_legacy::bake(root, &semantic)?);
    }
    Ok(images)
}

pub(crate) fn build(root: &Path, batch: Option<usize>) -> Result<usize, String> {
    let images = bake(root, batch)?;
    for (path, pm) in &images {
        let dir = path
            .parent()
            .ok_or_else(|| format!("{}: no parent directory", path.display()))?;
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        pm.save_png(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if batch.is_none() {
        fs::write(root.join(MANIFEST), icon_manifest::build(root)?)
            .map_err(|e| format!("{}: {e}", root.join(MANIFEST).display()))?;
        fs::write(root.join(RUNTIME_PALETTE), icon_palette::runtime_source())
            .map_err(|e| format!("{}: {e}", root.join(RUNTIME_PALETTE).display()))?;
    }
    Ok(images.len())
}

pub(crate) fn check(root: &Path) -> Result<Vec<String>, String> {
    let mut bad = Vec::new();
    for (path, fresh) in bake(root, None)? {
        let problem = match Pixmap::load_png(&path) {
            Err(e) => Some(format!("missing or unreadable ({e})")),
            Ok(old) if old.width() != PNG_PX || old.height() != PNG_PX => Some(format!(
                "{}x{}, want {PNG_PX}x{PNG_PX}",
                old.width(),
                old.height()
            )),
            Ok(old) => {
                let worst = old
                    .data()
                    .iter()
                    .zip(fresh.data())
                    .map(|(a, b)| a.abs_diff(*b))
                    .max()
                    .unwrap_or(0);
                (worst > TOLERANCE).then(|| format!("differs from its master by {worst}"))
            }
        };
        if let Some(problem) = problem {
            bad.push(format!(
                "{}: {problem} - run `cargo xtask icons`",
                path.display()
            ));
        }
    }
    let manifest_path = root.join(MANIFEST);
    match fs::read_to_string(&manifest_path) {
        Err(e) => bad.push(format!(
            "{}: missing or unreadable ({e})",
            manifest_path.display()
        )),
        Ok(actual) => {
            let expected = icon_manifest::build(root)?;
            if actual != expected {
                bad.push(format!(
                    "{}: differs from the slot table - run `cargo xtask icons`",
                    manifest_path.display()
                ));
            }
        }
    }
    let palette_path = root.join(RUNTIME_PALETTE);
    match fs::read_to_string(&palette_path) {
        Err(error) => bad.push(format!(
            "{}: missing or unreadable ({error})",
            palette_path.display()
        )),
        Ok(actual) if actual != icon_palette::runtime_source() => bad.push(format!(
            "{}: differs from the baked icon palette - run `cargo xtask icons`",
            palette_path.display()
        )),
        Ok(_) => {}
    }
    Ok(bad)
}
