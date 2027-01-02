//! How far apart two heights of the tool can be, with the tool at each height between
//! them still inside of the two (#8658).
//! Provenance: elementary geometry of a solid of revolution; no vendor material.

use super::Cutter;

/// Radii and heights (mm) nearer than this are the same.
const EPS: f64 = 1e-9;

impl Cutter {
    /// The least length (mm) of the bands of the tool that have a narrower band over
    /// them. The end of the tool counts as one: no steel is over it. The tool at two
    /// heights over one point, this far apart or less, covers the tool at each height
    /// between them: the lower one holds all but the top of such a band, and the upper
    /// one that top. 0 for an undercut head and for a tool with no body.
    #[must_use]
    pub fn least_run(&self) -> f64 {
        if self.undercut.is_some() {
            return 0.0;
        }
        let mut atoms = self.atoms();
        atoms.sort_by(|a, b| a.z0.total_cmp(&b.z0));
        let run = |i: usize| -> Option<f64> {
            let a = atoms.get(i)?;
            let wide = a.rho_max();
            if a.rho(a.z1) < wide - EPS {
                return Some(0.0);
            }
            let from = if a.rho(a.z0) >= wide - EPS { a.z0 } else { a.z1 };
            let mut to = a.z1;
            for b in atoms.get(i + 1..)? {
                if b.z0 > to + EPS || b.rho(b.z0) < wide - EPS {
                    break;
                }
                to = to.max(b.z1);
            }
            Some(to - from)
        };
        (0..atoms.len()).filter_map(run).reduce(f64::min).unwrap_or(0.0).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::ToolGeom;
    use super::*;
    use camcraft_tools::undercut::{Head, Undercut};

    fn tool(flute_len: f64, shank_radius: f64, holder_radius: f64) -> Cutter {
        Cutter::flat(&ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len, shank_radius, shank_len: 30.0, holder_radius, holder_len: 20.0 })
    }

    #[test]
    fn a_band_counts_up_to_the_first_narrower_one() {
        assert_eq!(tool(12.0, 3.0, 14.0).least_run(), 20.0, "the holder, up to its end");
        assert_eq!(tool(12.0, 2.0, 14.0).least_run(), 12.0, "a thin shank over the flutes");
        assert_eq!(tool(12.0, 3.0, 2.0).least_run(), 20.0, "a holder thinner than the tool");
        assert_eq!(tool(0.0, 0.0, 0.0).least_run(), 0.0, "no body");
        let head = Undercut { r: 3.0, height: 12.0, neck_r: 1.5, head: Head::Disc { corner_r: 0.0 } };
        assert_eq!(Cutter { undercut: Some(head), ..tool(12.0, 1.5, 14.0) }.least_run(), 0.0, "an undercut head");
    }

    #[test]
    fn a_round_corner_takes_nothing_from_the_band_over_it() {
        let ball = Cutter { corner_r: 3.0, ..tool(12.0, 2.0, 14.0) };
        assert_eq!(ball.least_run(), 9.0, "from the height of the full radius");
        assert_eq!(Cutter { flute_len: 3.0, ..ball }.least_run(), 0.0, "the full radius at one height only");
    }
}
