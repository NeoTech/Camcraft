//! Browser badge geometry for the local icon proofs.
//! Provenance: CamCraft's 16 px operation plus 9 px badge layout (#6646).

pub(crate) const ROW_EDGE: u32 = 16;
pub(crate) const BADGE_EDGE: u32 = 9;
pub(crate) const BADGE_START: u32 = 8;
pub(crate) const BADGE_CENTRE: f32 = BADGE_START as f32 + BADGE_EDGE as f32 / 2.0;
