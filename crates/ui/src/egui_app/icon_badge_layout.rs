//! The browser's badge geometry, shared with the SVG rasterizer and review sheets.
//! Provenance: CamCraft's 16 pt tree glyph and 9 pt overlay (#661).

pub(crate) const ROW_EDGE: u32 = 16;
pub(crate) const BADGE_EDGE: u32 = 9;
#[allow(dead_code)]
pub(crate) const BADGE_START: u32 = 8;
#[allow(dead_code)]
pub(crate) const BADGE_CENTRE: f32 = BADGE_START as f32 + BADGE_EDGE as f32 / 2.0;
