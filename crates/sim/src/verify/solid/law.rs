//! The machine-less [`SolidLaw`] constructor, split out of `solid.rs`
//! (#5013, the 400-line law).

use super::SolidLaw;

impl SolidLaw {
    /// The machine-less law (#5013): no stroke stated, so branches
    /// resolve on letter travel alone. A mounted machine sets `travel`.
    #[must_use]
    pub fn new(step: f64, allow: f64, hole_walls: bool) -> Self {
        Self { step, allow, hole_walls, travel: crate::cl::RotaryTravel::unstated() }
    }
}
