//! Badge halo validation and parent-knockout raster generation.
//! Provenance: CamCraft's 16 px operation plus 9 px status badge layout (#661).

use resvg::tiny_skia::Pixmap;

use crate::icon_badge_layout::{BADGE_CENTRE, BADGE_EDGE, ROW_EDGE};
use crate::icon_svg::{self, GRID};

const BADGE_CLEARANCE: f32 = 1.0;
const KNOCKOUT_RADIUS: f32 = BADGE_EDGE as f32 / 2.0 + BADGE_CLEARANCE;

/// Rasterized keep-mask for the parent glyph. The operation, not the row, loses alpha.
pub(crate) fn badge_mask(px: u32) -> Result<Pixmap, String> {
    let scale = GRID as f32 / ROW_EDGE as f32;
    let centre = BADGE_CENTRE * scale;
    let radius = KNOCKOUT_RADIUS * scale;
    icon_svg::render(
        &format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none">
                <defs><mask id="badge-gap" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">
                    <rect width="24" height="24" fill="white"/>
                    <circle cx="{centre}" cy="{centre}" r="{radius}" fill="black"/>
                </mask></defs>
                <rect width="24" height="24" fill="white" mask="url(#badge-gap)"/>
            </svg>"##
        ),
        px,
    )
}

pub(crate) fn check_badge(svg: &str) -> Result<(), String> {
    let scale = 32;
    let size = BADGE_EDGE * scale;
    let badge = icon_svg::render(svg, size)?;
    let centre = size as f32 * 0.5;
    let max_radius = badge
        .pixels()
        .iter()
        .enumerate()
        .filter(|(_, pixel)| pixel.alpha() > 8)
        .map(|(i, _)| {
            let x = i as u32 % size;
            let y = i as u32 / size;
            ((x as f32 + 0.5 - centre).abs() + 0.5).hypot((y as f32 + 0.5 - centre).abs() + 0.5)
        })
        .fold(0.0_f32, f32::max)
        / scale as f32;
    if max_radius + BADGE_CLEARANCE > KNOCKOUT_RADIUS {
        return Err(format!(
            "9 px badge leaves only {:.2} px of halo",
            KNOCKOUT_RADIUS - max_radius
        ));
    }
    Ok(())
}
