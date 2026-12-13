//! Native-size raster proofs from the same semantic masters and badge mask as the app.
//! Provenance: CamCraft's local icon review workflow.

use std::{fmt::Write as _, fs, path::Path};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, Rect, Transform};

use crate::icon_badge;
use crate::icon_badge_layout::{BADGE_EDGE, BADGE_START, ROW_EDGE};
use crate::icon_svg;
use crate::icons::{Artwork, BATCHES};

const SIZES: [u32; 4] = [9, 12, 16, 24];
const MODES: [(&str, [u8; 3], usize); 4] = [
    ("Dark monochrome", [0x1e, 0x20, 0x26], 0),
    ("Dark colour", [0x1e, 0x20, 0x26], 1),
    ("Light monochrome", [0xf4, 0xf5, 0xf7], 0),
    ("Light colour", [0xf4, 0xf5, 0xf7], 2),
];

fn operation_family(stem: &str) -> usize {
    match stem {
        "op-plasma-profile"
        | "op-wire-contour"
        | "op-sinker-burn"
        | "op-sinker-side-burn"
        | "op-waterjet-profile"
        | "op-laser-profile" => 1,
        "op-drill" | "op-bore" | "op-thread" | "op-probe" => 2,
        "op-pocket3d" | "op-finish3d" => 3,
        "op-contour5d"
        | "op-parallel5d"
        | "op-flow5d"
        | "op-swarf"
        | "op-advanced-swarf"
        | "op-multiaxis-contour"
        | "op-multiaxis-rough"
        | "op-multiaxis-deburr"
        | "op-rotary-contour"
        | "op-rotary-parallel"
        | "op-rotary-offset"
        | "op-rotary-flow" => 4,
        "op-facing"
        | "op-profile-rough"
        | "op-profile-finish"
        | "op-groove-rough"
        | "op-groove-finish"
        | "op-part-off"
        | "op-threading"
        | "op-chamfering"
        | "op-taper-turning"
        | "op-multipass-turning"
        | "op-form-turning"
        | "op-boring-turning" => 5,
        _ => 0,
    }
}

fn order(art: &[Artwork]) -> Vec<&Artwork> {
    let mut items: Vec<_> = art.iter().collect();
    items.sort_by_key(|a| {
        (
            a.slot.batch(),
            operation_family(&a.slot.stem),
            a.slot.stem.as_str(),
        )
    });
    items
}

fn stamp(art: &Artwork, size: u32, mode: usize) -> Result<Pixmap, String> {
    let (_, _, paint) = MODES[mode];
    let mut pixmap = icon_svg::render(art.view(paint, size), size)?;
    if paint == 0 {
        let ink: [u8; 3] = if mode < 2 {
            [212, 218, 227]
        } else {
            [45, 51, 61]
        };
        for p in pixmap.data_mut().as_chunks_mut::<4>().0 {
            let a = u16::from(p[3]);
            for (channel, ink) in p[..3].iter_mut().zip(ink) {
                *channel = ((u16::from(ink) * a + 127) / 255) as u8;
            }
        }
    }
    Ok(pixmap)
}

fn blit(to: &mut Pixmap, from: &Pixmap, x: u32, y: u32) {
    to.draw_pixmap(
        x as i32,
        y as i32,
        from.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

fn overlay(op: &Artwork, badge: &Artwork, mode: usize, keep: &Pixmap) -> Result<Pixmap, String> {
    let mut parent = stamp(op, ROW_EDGE, mode)?;
    for (p, k) in parent
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(keep.pixels())
    {
        for c in p {
            *c = ((u16::from(*c) * u16::from(k.alpha()) + 127) / 255) as u8;
        }
    }
    let edge = BADGE_START + BADGE_EDGE;
    let mut combined = Pixmap::new(edge, edge).ok_or("cannot allocate badge proof")?;
    blit(&mut combined, &parent, 0, 0);
    blit(
        &mut combined,
        &stamp(badge, BADGE_EDGE, mode)?,
        BADGE_START,
        BADGE_START,
    );
    Ok(combined)
}

fn proofs(art: &[Artwork]) -> Result<Vec<(&Artwork, &Artwork)>, String> {
    let mut out = Vec::new();
    for name in ["op-drill", "op-pocket"] {
        let op = art
            .iter()
            .find(|a| a.slot.stem == name)
            .ok_or_else(|| format!("missing badge proof parent {name}"))?;
        out.extend(
            art.iter()
                .filter(|a| a.slot.batch() == 0)
                .map(|badge| (op, badge)),
        );
    }
    Ok(out)
}

fn fill(to: &mut Pixmap, x: u32, y: u32, w: u32, h: u32, rgb: [u8; 3]) {
    if let Some(rect) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
        let mut paint = resvg::tiny_skia::Paint::default();
        paint.set_color(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255));
        to.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn label(to: &mut Pixmap, text: &str, x: u32, y: u32) {
    for (dx, dy) in crate::icon_font::pixels(text) {
        fill(to, x + dx, y + dy, 1, 1, [212, 218, 227]);
    }
}

pub(crate) fn sheet(
    art: &[Artwork],
    path: &Path,
    px: Option<u32>,
    zoom: u32,
    include_badges: bool,
) -> Result<(), String> {
    let chosen = px.map(|s| [s]);
    let sizes = chosen.as_ref().map_or(&SIZES[..], |s| &s[..]);
    let gap = 6;
    let band_w = sizes.iter().map(|s| *s + gap).sum::<u32>();
    let pad = 5;
    let cell_w = band_w * 2 + 3 * pad;
    let band_h = sizes
        .iter()
        .copied()
        .max()
        .unwrap_or(24)
        .max(BADGE_START + BADGE_EDGE)
        + 2 * pad;
    let labels_h = 3 + 2 * crate::icon_font::LINE;
    let cell_h = labels_h + 2 * (band_h + pad);
    let cols = 4;
    let ordered = order(art);
    let pairs = if include_badges {
        proofs(art)?
    } else {
        Vec::new()
    };
    let rows = (ordered.len() as u32).div_ceil(cols) + (pairs.len() as u32).div_ceil(cols);
    let keep = icon_badge::badge_mask(ROW_EDGE)?;
    let width = cell_w * cols;
    let mut base = Pixmap::new(width, cell_h * rows + 18).ok_or("cannot allocate review sheet")?;
    base.fill(Color::from_rgba8(38, 40, 45, 255));
    let sizes_text = px.map_or_else(|| "9 12 16 24".to_owned(), |px| px.to_string());
    label(
        &mut base,
        &format!("dark above light - mono left / colour right - {sizes_text} px"),
        pad,
        6,
    );
    let origin = |i| (cell_w * (i % cols), 18 + cell_h * (i / cols));
    let mut plot = |i, name: &str, samples: &[(u32, [Pixmap; 4])]| {
        let (x0, y0) = origin(i);
        let max = ((cell_w - 2 * pad) / crate::icon_font::ADVANCE) as usize;
        for (line, text) in crate::icon_font::label_lines(name, max).iter().enumerate() {
            label(
                &mut base,
                text,
                x0 + pad,
                y0 + 2 + line as u32 * crate::icon_font::LINE,
            );
        }
        for (mode, &(_, ground, _)) in MODES.iter().enumerate() {
            let (x, y) = (
                x0 + pad + (mode as u32 % 2) * (band_w + pad),
                y0 + labels_h + (mode as u32 / 2) * (band_h + pad),
            );
            fill(&mut base, x, y, band_w, band_h, ground);
            let mut cx = x + gap;
            for (edge, images) in samples {
                blit(&mut base, &images[mode], cx, y + (band_h - edge) / 2);
                cx += edge + gap;
            }
        }
    };
    let all_modes = |make: &mut dyn FnMut(usize) -> Result<Pixmap, String>| {
        Ok::<_, String>([make(0)?, make(1)?, make(2)?, make(3)?])
    };
    for (i, icon) in ordered.iter().enumerate() {
        let mut samples = Vec::new();
        for &size in sizes {
            samples.push((size, all_modes(&mut |mode| stamp(icon, size, mode))?));
        }
        plot(i as u32, &icon.slot.stem, &samples);
    }
    let next_row = (ordered.len() as u32).div_ceil(cols) * cols;
    for (i, (op, badge)) in pairs.iter().enumerate() {
        let name = format!("{} / {}", op.slot.stem, badge.slot.stem);
        let sample = (
            BADGE_START + BADGE_EDGE,
            all_modes(&mut |mode| overlay(op, badge, mode, &keep))?,
        );
        plot(next_row + i as u32, &name, &[sample]);
    }
    let mut out =
        Pixmap::new(width * zoom, base.height() * zoom).ok_or("cannot enlarge review sheet")?;
    for y in 0..out.height() {
        for x in 0..out.width() {
            let ix = ((y * out.width() + x) * 4) as usize;
            let src = (((y / zoom) * width + x / zoom) * 4) as usize;
            out.data_mut()[ix..ix + 4].copy_from_slice(&base.data()[src..src + 4]);
        }
    }
    out.save_png(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn inline_png(out: &mut String, image: &Pixmap, alt: &str) -> Result<(), String> {
    let bytes = image.encode_png().map_err(|e| e.to_string())?;
    let edge = image.width();
    let _ = write!(
        out,
        r#"<img width="{edge}" height="{edge}" alt="{alt}" src="data:image/png;base64,{}">"#,
        STANDARD.encode(bytes)
    );
    Ok(())
}

fn review_grid(art: &[Artwork]) -> Result<String, String> {
    let mut body = String::from(
        r#"<p>Each row shows native raster pixels from the production resolver. The 12 and 16 px columns select the small drawing where one exists.</p>
<label class="toggle"><input type="checkbox" id="grey"> Greyscale check (colour columns)</label>
<div class="review"><h2>9 px badges over 16 px operations</h2>
<p>The parent is alpha-masked, not painted over with a background colour. Both test surfaces use the same geometry.</p>
<div class="overlays">"#,
    );
    let keep = icon_badge::badge_mask(ROW_EDGE)?;
    for (op, badge) in proofs(art)? {
        let _ = write!(
            body,
            "<article><h3>{} + {}</h3>",
            op.slot.stem, badge.slot.stem
        );
        for (mode, &(name, _, _)) in MODES.iter().enumerate() {
            let _ = write!(body, r#"<span class="sample mode-{mode}" title="{name}">"#);
            inline_png(&mut body, &overlay(op, badge, mode, &keep)?, name)?;
            body.push_str("</span>");
        }
        body.push_str("</article>");
    }
    body.push_str("</div><div class=\"scroll\"><table><thead><tr><th rowspan=\"2\">Master</th>");
    for &(name, _, _) in &MODES {
        let _ = write!(body, r#"<th scope="colgroup" colspan="4">{name}</th>"#);
    }
    body.push_str("</tr><tr>");
    for _ in &MODES {
        body.push_str(
            r#"<th scope="col">9</th><th scope="col">12</th><th scope="col">16</th><th scope="col">24 px</th>"#,
        );
    }
    body.push_str("</tr></thead>");
    let mut last = None;
    for icon in order(art) {
        let s = &icon.slot;
        let batch = s.batch();
        let group = (batch, operation_family(&s.stem));
        if last != Some(group) {
            if last.is_some() {
                body.push_str("</tbody>");
            }
            let title = if batch == 6 {
                [
                    "2D milling",
                    "Sheet cutting and EDM",
                    "Holes and probing",
                    "3D milling",
                    "Multi-axis and rotary",
                    "Turning",
                ][group.1]
            } else {
                BATCHES[batch].1
            };
            let _ = write!(
                body,
                r#"<tbody><tr class="group"><th colspan="17" scope="rowgroup">{title}</th></tr>"#
            );
            last = Some(group);
        }
        let small = if s.small {
            " <small>+ small</small>"
        } else {
            ""
        };
        let _ = write!(
            body,
            r#"<tr><th scope="row"><code>{}</code>{small}</th>"#,
            s.stem
        );
        for mode in 0..MODES.len() {
            for size in [9, 12, 16, 24] {
                let _ = write!(body, r#"<td class="sample mode-{mode}">"#);
                inline_png(&mut body, &stamp(icon, size, mode)?, "")?;
                body.push_str("</td>");
            }
        }
        body.push_str("</tr>");
    }
    body.push_str("</tbody></table></div></div>");
    Ok(body)
}

fn map(art: &[Artwork]) -> String {
    let mut out = String::from(
        r#"<p>The rows below are the registered <code>Icon</code> slots migrated to the semantic colour path. File stems, enum variants and base texture keys remain unchanged. Each migrated master bakes to a monochrome PNG plus dark and light role-colour PNGs. Mono-only slots keep the legacy SVG-to-PNG checks and remain in the generated manifest.</p>
<p>Optional <code>assets/ui/svg/small</code> drawings replace their matching master at 16 px and below. The runtime uses the active CamCraft theme's dark/light mode and keeps monochrome for tinted states. Status text remains authoritative.</p>
<div class="scroll"><table><thead><tr><th>Family</th><th>Variant</th><th>Master</th><th>Texture key</th><th>Small</th></tr></thead><tbody>"#,
    );
    for art in order(art) {
        let s = &art.slot;
        let small = if s.small { "Yes" } else { "&ndash;" };
        let _ = write!(
            out,
            "<tr><td>{}</td><td><code>Icon::{}</code></td><td><code>{}.svg</code></td><td><code>{}</code></td><td>{small}</td></tr>",
            BATCHES[s.batch()].1,
            s.variant,
            s.stem,
            s.key
        );
    }
    out.push_str("</tbody></table></div>");
    out
}

pub(crate) fn html(art: &[Artwork], out: &Path) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let template = include_str!("icon_review_template.html");
    let grid = review_grid(art)?;
    let inventory = map(art);
    for (file, title, body) in [
        ("icon-review.html", "CamCraft icon review", grid),
        ("icon-map.html", "CamCraft icon map", inventory),
    ] {
        let path = out.join(file);
        let html = template
            .replace("{{title}}", title)
            .replace("{{count}}", &art.len().to_string())
            .replace("{{body}}", &body);
        fs::write(&path, html).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("icons: wrote {}", path.display());
    }
    let sheet = out.join("icon-review.png");
    self::sheet(art, &sheet, None, 2, true)?;
    println!("icons: wrote {}", sheet.display());
    Ok(())
}
