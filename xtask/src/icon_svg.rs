//! Semantic SVG validation and palette resolution for `cargo xtask icons`.
//! Provenance: CamCraft's 24-unit icon design, rendered by resvg.

use std::collections::HashSet;
use std::fmt::Write as _;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use roxmltree::{Document, Node};

use crate::icon_palette;

pub(crate) const GRID: u32 = 24;
const NS: &str = "http://www.w3.org/2000/svg";
const DASH: &str = "1.5 2.5";
const SHAPES: &[&str] = &[
    "path", "circle", "ellipse", "rect", "line", "polyline", "polygon",
];

#[derive(Clone, Copy)]
pub(crate) enum Paint {
    Mono(&'static str),
    Dark,
    Light,
}

#[derive(Clone, Copy)]
pub(crate) enum Probe {
    Machining,
    MachiningDark,
    Status,
}

impl Paint {
    pub(crate) const ASSETS: [Self; 3] = [Self::Mono("#000000"), Self::Dark, Self::Light];

    pub(crate) const fn folder(self) -> &'static str {
        match self {
            Self::Mono(_) => "mono",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    fn fill(self, role: &str, tool: bool) -> String {
        match (self, role, tool) {
            (Self::Mono(_), _, _) => "none".into(),
            (_, "face-light", _) => "#cbd5e1".into(),
            (_, "face-mid", _) => "#94a3b8".into(),
            (_, "face-dark", _) => "#64748b".into(),
            (_, "accent", true) => icon_palette::hex(icon_palette::TOOL),
            (_, "accent-dark", true) => icon_palette::hex(icon_palette::TOOL_DARK),
            (_, "accent", false) => icon_palette::hex(icon_palette::MACHINING),
            (_, "accent-dark", false) => icon_palette::hex(icon_palette::MACHINING_DARK),
            _ => "none".into(), // Stroke-only roles do not add a fill.
        }
    }

    fn ink(self, role: &str) -> String {
        match (self, role) {
            (Self::Mono(ink), _) => (*ink).into(),
            (_, "action") => icon_palette::hex(icon_palette::MACHINING),
            (Self::Dark, "status") => icon_palette::hex(icon_palette::STATUS_DARK),
            (Self::Light, "status") => icon_palette::hex(icon_palette::STATUS_LIGHT),
            (_, "guide") => "#8c96a4".into(),
            (Self::Dark, _) => "#cbd5e1".into(),
            (Self::Light, _) => "#334155".into(),
        }
    }
}

fn stroke_weight(role: &str, spatial: bool) -> Option<&'static str> {
    match role {
        "geometry" if spatial => Some("1"),
        "geometry" => Some("1.5"),
        "action" | "status" if spatial => Some("1.25"),
        "action" | "status" => Some("1.875"),
        "guide" if spatial => Some("0.625"),
        "guide" => Some("0.9375"),
        _ => None,
    }
}

fn is_fill(role: &str) -> bool {
    matches!(
        role,
        "face-light" | "face-mid" | "face-dark" | "accent" | "accent-dark"
    )
}

fn attr_allowed(tag: &str, attr: &str) -> bool {
    match tag {
        "svg" => matches!(attr, "viewBox" | "width" | "height" | "fill"),
        "g" => attr == "mask",
        "mask" => matches!(attr, "id" | "x" | "y" | "width" | "height" | "maskUnits"),
        "defs" | "title" => false,
        _ => {
            let shape = match tag {
                "path" => attr == "d",
                "circle" => matches!(attr, "cx" | "cy" | "r"),
                "ellipse" => matches!(attr, "cx" | "cy" | "rx" | "ry"),
                "rect" => matches!(attr, "x" | "y" | "width" | "height" | "rx" | "ry"),
                "line" => matches!(attr, "x1" | "y1" | "x2" | "y2"),
                "polyline" | "polygon" => attr == "points",
                _ => false,
            };
            shape
                || matches!(
                    attr,
                    "data-role"
                        | "data-accent"
                        | "data-dash"
                        | "fill"
                        | "stroke"
                        | "stroke-width"
                        | "stroke-linecap"
                        | "stroke-linejoin"
                        | "stroke-dasharray"
                        | "mask"
                )
        }
    }
}

fn mask_id(reference: &str) -> Option<&str> {
    reference.strip_prefix("url(#")?.strip_suffix(')')
}

fn validate_shape(n: Node<'_, '_>, in_mask: bool, spatial: bool) -> Result<(), &'static str> {
    let a = |name| n.attribute(name);
    if a("stroke").is_some()
        && (a("stroke-linecap") != Some("round") || a("stroke-linejoin") != Some("round"))
    {
        return Err("strokes must have round line caps and joins");
    }
    if in_mask {
        if [
            "data-role",
            "data-accent",
            "data-dash",
            "stroke-dasharray",
            "mask",
        ]
        .iter()
        .any(|k| a(*k).is_some())
            || [a("fill"), a("stroke")]
                .into_iter()
                .flatten()
                .any(|v| !matches!(v, "black" | "white" | "none"))
        {
            return Err("mask shapes use black/white, without semantic roles or nested masks");
        }
        return Ok(());
    }
    let role = a("data-role").ok_or("missing data-role")?;
    if let Some(accent) = a("data-accent")
        && (!matches!(role, "accent" | "accent-dark") || !matches!(accent, "machining" | "tool"))
    {
        return Err("data-accent must be machining or tool, on an accent fill only");
    }
    if !matches!((a("data-dash"), a("stroke-dasharray")), (None, None))
        && (role != "guide"
            || a("data-dash") != Some("true")
            || a("stroke-dasharray") != Some(DASH))
    {
        return Err("dashed guides need data-dash=\"true\" and stroke-dasharray=\"1.5 2.5\"");
    }
    if is_fill(role) {
        if !matches!(a("fill"), None | Some("none"))
            || a("stroke").is_some()
            || a("stroke-width").is_some()
        {
            return Err("face and accent roles must be unpainted fills in the master");
        }
    } else if let Some(weight) = stroke_weight(role, spatial) {
        if a("stroke") != Some("currentColor") || a("stroke-width") != Some(weight) {
            return Err("stroke must use currentColor at its role's canonical weight");
        }
        if !matches!(a("fill"), None | Some("none"))
            && (role != "status" || a("fill") != Some("currentColor"))
        {
            return Err("only status strokes can also have a currentColor fill");
        }
    } else {
        return Err("unknown semantic role");
    }
    Ok(())
}

pub(crate) fn master(text: &str, spatial: bool) -> Result<Document<'_>, String> {
    let doc = Document::parse(text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg"
        || root.tag_name().namespace() != Some(NS)
        || root.attribute("viewBox") != Some("0 0 24 24")
        || root.attribute("width") != Some("24")
        || root.attribute("height") != Some("24")
        || root.attribute("fill") != Some("none")
    {
        return Err("root must be a 24x24 SVG with viewBox=\"0 0 24 24\" and fill=\"none\"".into());
    }
    let mut mask_ids = HashSet::new();
    let mut references = Vec::new();
    for n in root.descendants().filter(Node::is_element) {
        let tag = n.tag_name().name();
        let parent = n.parent_element().map(|p| p.tag_name().name());
        let valid_parent = match tag {
            "svg" => n == root,
            "defs" | "title" => parent == Some("svg"),
            "mask" => parent == Some("defs"),
            "g" => matches!(parent, Some("svg" | "g")),
            _ => SHAPES.contains(&tag) && matches!(parent, Some("svg" | "g" | "mask")),
        };
        if n.tag_name().namespace() != Some(NS) || !valid_parent {
            return Err(format!("unexpected <{tag}> element"));
        }
        if let Some(attr) = n
            .attributes()
            .find(|a| a.namespace().is_some() || !attr_allowed(tag, a.name()))
        {
            return Err(format!("<{tag}>: unexpected attribute {}", attr.name()));
        }
        if tag != "title"
            && n.children()
                .any(|c| c.is_text() && c.text().is_some_and(|t| !t.trim().is_empty()))
        {
            return Err(format!("<{tag}>: unexpected text"));
        }
        if tag == "mask" {
            let id = n.attribute("id").filter(|id| {
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            });
            if id.is_none_or(|id| !mask_ids.insert(id))
                || [
                    ("x", "0"),
                    ("y", "0"),
                    ("width", "24"),
                    ("height", "24"),
                    ("maskUnits", "userSpaceOnUse"),
                ]
                .into_iter()
                .any(|(key, value)| n.attribute(key) != Some(value))
            {
                return Err("mask needs a unique id and 0 0 24 24 user-space bounds".into());
            }
        }
        if let Some(value) = n.attribute("mask") {
            references.push(mask_id(value).ok_or("mask reference must be local: url(#id)")?);
        }
        if SHAPES.contains(&tag) {
            validate_shape(n, parent == Some("mask"), spatial)
                .map_err(|e| format!("<{tag}>: {e}"))?;
        }
    }
    if let Some(id) = references.into_iter().find(|id| !mask_ids.contains(id)) {
        return Err(format!("missing local mask #{id}"));
    }
    Ok(doc)
}

fn attribute(out: &mut String, key: &str, value: &str) {
    out.push(' ');
    out.push_str(key);
    out.push_str("=\"");
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out.push('"');
}

fn probe_colour(n: Node<'_, '_>, probe: Option<(Probe, bool)>) -> Option<&'static str> {
    let (target, white) = probe?;
    let role = n.attribute("data-role")?;
    let machining = n.attribute("data-accent") == Some("machining");
    let matches = match target {
        Probe::Machining => role == "action" || (role == "accent" && machining),
        Probe::MachiningDark => role == "accent-dark" && machining,
        Probe::Status => role == "status",
    };
    matches.then_some(if white { "#ffffff" } else { "#000000" })
}

fn element(n: Node<'_, '_>, paint: Paint, probe: Option<(Probe, bool)>, out: &mut String) {
    let tag = n.tag_name().name();
    if tag == "title" {
        return;
    }
    out.push('<');
    out.push_str(tag);
    let role = n.attribute("data-role");
    let probed = probe_colour(n, probe);
    for a in n.attributes().filter(|a| !a.name().starts_with("data-")) {
        let value = match role {
            Some(role) if a.value() == "currentColor" => {
                probed.map(str::to_owned).unwrap_or_else(|| paint.ink(role))
            }
            Some(role) if a.name() == "fill" && is_fill(role) => continue,
            _ => a.value().to_owned(),
        };
        attribute(out, a.name(), &value);
    }
    if let Some(role) = role.filter(|r| is_fill(r)) {
        let fill = probed
            .map(str::to_owned)
            .unwrap_or_else(|| paint.fill(role, n.attribute("data-accent") == Some("tool")));
        attribute(out, "fill", &fill);
    }
    if n.children().any(|c| c.is_element()) {
        out.push('>');
        for child in n.children().filter(Node::is_element) {
            element(child, paint, probe, out);
        }
        let _ = write!(out, "</{tag}>");
    } else {
        out.push_str("/>");
    }
}

pub(crate) fn resolve_probe(doc: &Document<'_>, probe: Option<(Probe, bool)>) -> String {
    let mut out = format!(
        "<svg xmlns=\"{NS}\" viewBox=\"0 0 24 24\" width=\"24\" height=\"24\" fill=\"none\">"
    );
    for n in doc.root_element().children().filter(Node::is_element) {
        element(n, Paint::Dark, probe, &mut out);
    }
    out.push_str("</svg>");
    out
}

pub(crate) fn resolve(doc: &Document<'_>, paint: Paint) -> String {
    let mut out = format!(
        "<svg xmlns=\"{NS}\" viewBox=\"0 0 24 24\" width=\"24\" height=\"24\" fill=\"none\">"
    );
    for n in doc.root_element().children().filter(Node::is_element) {
        element(n, paint, None, &mut out);
    }
    out.push_str("</svg>");
    out
}

fn tree(svg: &str) -> Result<Tree, String> {
    Tree::from_str(svg, &Options::default()).map_err(|e| e.to_string())
}

pub(crate) fn render(svg: &str, px: u32) -> Result<Pixmap, String> {
    let mut pm = Pixmap::new(px, px).ok_or_else(|| format!("cannot allocate a {px} px pixmap"))?;
    let s = px as f32 / GRID as f32;
    resvg::render(&tree(svg)?, Transform::from_scale(s, s), &mut pm.as_mut());
    Ok(pm)
}

pub(crate) fn check_ink(svg: &str) -> Result<(), String> {
    let svg = tree(svg)?;
    if svg.root().children().is_empty() {
        return Err("no visible artwork".into());
    }
    let b = svg.root().abs_stroke_bounding_box();
    if b.left() < 1.999 || b.top() < 1.999 || b.right() > 22.001 || b.bottom() > 22.001 {
        return Err(format!(
            "ink outside 2..22: x={:.3}..{:.3}, y={:.3}..{:.3}",
            b.left(),
            b.right(),
            b.top(),
            b.bottom(),
        ));
    }
    Ok(())
}
