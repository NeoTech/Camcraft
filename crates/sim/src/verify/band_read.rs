//! How one law-(c) sample updates a band (#5645). An upright band is
//! its column. A leaning band is the capped cylinder ([`super::tilt_band`]);
//! the column only rejects a line the cylinder cannot reach. An axis
//! with no direction keeps the column and names the slack.
//!
//! Provenance: the cylinder-against-a-line test is the same elementary
//! solid geometry as `tilt_band` (a point is inside a finite cylinder
//! when its axial station is in the span and its distance to the axis
//! is within the radius). Our own reading; no vendor material.

use super::tilt_band::{self, LineMeet};

/// One band's reading so far. Part outranks stock, and either outranks
/// an enclosure (an axis that is no direction).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Slot {
    Open,
    Stock,
    Part,
    Enclosure { part: bool, over_mm: f64 },
}

impl Slot {
    pub(super) fn is_part(self) -> bool {
        matches!(self, Slot::Part)
    }

    /// A real cylinder or upright meeting. Part sticks, and a real
    /// meeting replaces an enclosure.
    fn raise_real(self, part: bool) -> Self {
        if part || self.is_part() {
            Slot::Part
        } else {
            Slot::Stock
        }
    }

    /// The column is all we could read. A real meeting already stored
    /// stays. Two enclosures keep the worse label and the larger slack.
    fn raise_enclosure(self, part: bool, over_mm: f64) -> Self {
        match self {
            Slot::Part | Slot::Stock => self,
            Slot::Enclosure {
                part: was,
                over_mm: slack,
            } => Slot::Enclosure {
                part: was || part,
                over_mm: slack.max(over_mm),
            },
            Slot::Open => Slot::Enclosure { part, over_mm },
        }
    }
}

/// Part outranks a real stock meeting, and either outranks an enclosure.
pub(super) fn prefer(a: Slot, b: Slot) -> Slot {
    match (a, b) {
        (Slot::Part, _) | (_, Slot::Part) => Slot::Part,
        (Slot::Stock, _) | (_, Slot::Stock) => Slot::Stock,
        (Slot::Open, other) | (other, Slot::Open) => other,
        (
            Slot::Enclosure {
                part: p,
                over_mm: o,
            },
            Slot::Enclosure {
                part: q,
                over_mm: r,
            },
        ) => Slot::Enclosure {
            part: p || q,
            over_mm: o.max(r),
        },
    }
}

/// Fold one in-stock sample into `slot`. `band` is `(above, radius, length)`.
/// `h0` is the column's bottom in world Z. `(dx, dy)` is the sample off the tip.
#[must_use]
#[allow(clippy::too_many_arguments)] // one sample: its slot, the pose, the band and the column floor
pub(super) fn on_sample(
    slot: Slot,
    axis: Option<[f64; 3]>,
    band: Option<(f64, f64, f64)>,
    grow: f64,
    dx: f64,
    dy: f64,
    h0: f64,
    surface: f64,
    part: bool,
) -> Slot {
    let Some(a) = axis else {
        return if h0 < surface {
            slot.raise_real(part)
        } else {
            slot
        };
    };
    // No band to read the cylinder from: the column stands, so the
    // sample fails closed as a column meeting, the same as no axis.
    let Some((above, band_r, band_len)) = band else {
        return if h0 < surface {
            slot.raise_real(part)
        } else {
            slot
        };
    };
    match tilt_band::line_meets(&a, above, band_r + grow, band_len, dx, dy) {
        LineMeet::Miss => slot,
        LineMeet::Hit { .. } => {
            // The sample's own line can stand clear while the band's
            // lowest rim is inside the face (#1303). A meeting is read
            // at that rim (`h0`). A line the cylinder misses never is.
            if h0 < surface {
                slot.raise_real(part)
            } else {
                slot
            }
        }
        LineMeet::Enclosure { over_mm } => {
            if h0 < surface {
                slot.raise_enclosure(part, over_mm)
            } else {
                slot
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{on_sample, Slot};

    /// A leaning axis with no band cannot be read as a cylinder. A sample
    /// whose column floor is inside the face must convict, not pass.
    #[test]
    fn a_leaning_sample_without_a_band_fails_closed() {
        let lean = [0.17, 0.0, 0.985];
        let got = on_sample(Slot::Open, Some(lean), None, 0.0, 1.0, 0.0, -2.0, 0.0, true);
        assert!(got == Slot::Part, "no band must convict the part");
        let got = on_sample(Slot::Open, Some(lean), None, 0.0, 1.0, 0.0, -2.0, 0.0, false);
        assert!(got == Slot::Stock, "no band must convict the stock");
        // A column floor above the surface stays clear.
        let got = on_sample(Slot::Open, Some(lean), None, 0.0, 1.0, 0.0, 2.0, 0.0, true);
        assert!(got == Slot::Open, "a floor above the surface is no meeting");
    }
}
