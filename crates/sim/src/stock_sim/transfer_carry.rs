//! The hand-over of the kept piece to a second work spindle (#4599 part c): the numbers of one
//! transfer, and the stock it leaves on each side. The world reads them in
//! `camcraft_app::transfer_carry`; this module holds only the domain law.
//!
//! ## The laws here
//!
//! - **Only the kept piece moves.** The part-off kerf splits the stage-1 stock at the flank on
//!   the kept side. The kept piece is the stage-1 field cut at that plane on the kept side and
//!   seen through the stage-2 turn ([`Handover::kept`]). The remnant is the same field cut at the
//!   same plane on the other side, in the stage-1 frame ([`Handover::remnant`]). Each is a
//!   `CarriedField` with a clip block: the field is never sampled again, and the kerf plane is a
//!   face of the block, so the cut is exact.
//! - **The kept piece is the free end.** The piece that the blade cuts off the free end goes to
//!   the second spindle, so it stands on the high-station side of the flank (stage-1 +Z, away
//!   from the main chuck). The far end of the stage-1 stock is the end that the second chuck
//!   grips.
//! - **The turn is a lattice turn.** `LatticeTurn` maps each cell onto a cell, so the view is
//!   exact. The caller refuses every other turn by name.
//! - **The stage-2 stock that generation reads** ([`Handover::envelope`]) is the stage-1 stock
//!   shell, turned and cut at the kerf plane. For a shell made only of caps (one Z) and upright
//!   walls (a box or a round bar along Z), the cut is a clamp of each vertex Z, which is exact.
//!   For any other shell it is the box of the kept piece, which holds more material, never less.
//! - **A cut goes through when it reaches the axis** ([`deepest`], [`SEVER_TOL`]): the point
//!   of the cut nearest to the spindle line must be on that line.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md 4.4 and 9); the rigid-motion
//! invariance of the Euclidean distance, as in `field_carry`. No vendor material consulted.

use super::carry::LatticeTurn;
use super::field::SdfField;
use super::field_carry::{CarriedField, ClipRefusal};
use crate::cl::{Move, MoveKind};
use crate::geometry::{Point3, Triangle, cube};

/// How near to the spindle line (mm) the deepest point of a part-off must come to cut through:
/// one micrometre, the parting law's kerf tolerance.
pub const SEVER_TOL: f64 = 1e-6;

/// How far (mm) the Z of one cap may vary, and how far a wall's normal may lean from level (as a
/// share of its length), and still be read as a cap or an upright wall.
const FLAT_TOL: f64 = 1e-9;

/// One hand-over, in numbers. Frame A is the stage-1 setup frame (the spindle line is its Z
/// axis); frame B is the stage-2 setup frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handover {
    /// The turn that takes a point of frame A to frame B.
    pub turn: LatticeTurn,
    /// The bounds of the stage-1 stock shell in frame A.
    pub stock: (Point3, Point3),
    /// The station (frame A Z) of the kerf flank on the kept side.
    pub flank: f64,
}

/// The box with corners `a` and `b`, each axis in order.
fn sorted(a: Point3, b: Point3) -> (Point3, Point3) {
    (Point3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)), Point3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)))
}

impl Handover {
    /// The length of the kept piece along the spindle: from the flank to the far end.
    #[must_use]
    pub fn kept_len(&self) -> f64 {
        self.stock.1.z - self.flank
    }

    /// The far end of the stage-1 stock in frame B: the end the second chuck grips.
    #[must_use]
    pub fn gripped_end(&self) -> f64 {
        let (_, hi) = self.stock;
        self.turn.apply(Point3::new(hi.x, hi.y, hi.z)).z
    }

    /// The block of the kept piece in frame A: the stock's bounds above the flank.
    #[must_use]
    pub fn kept_in_a(&self) -> (Point3, Point3) {
        let (lo, hi) = self.stock;
        (Point3::new(lo.x, lo.y, self.flank), hi)
    }

    /// The block of the kept piece in frame B.
    #[must_use]
    pub fn kept_box(&self) -> (Point3, Point3) {
        let (lo, hi) = self.kept_in_a();
        sorted(self.turn.apply(lo), self.turn.apply(hi))
    }

    /// The block of the remnant in frame A: the stock's bounds below the flank (the kerf
    /// included).
    #[must_use]
    pub fn remnant_box(&self) -> (Point3, Point3) {
        let (lo, hi) = self.stock;
        (lo, Point3::new(hi.x, hi.y, self.flank))
    }

    /// The kept piece of the stage-1 `field`, in frame B.
    ///
    /// # Errors
    /// A block that is not finite or is inverted (a flank outside the stock), by name.
    pub fn kept(&self, field: SdfField) -> Result<CarriedField, ClipRefusal> {
        let (lo, hi) = self.kept_box();
        CarriedField::new(field, self.turn).clipped(lo, hi)
    }

    /// The remnant of the stage-1 `field`, in frame A: the bar that stays in the first spindle.
    ///
    /// # Errors
    /// As [`Handover::kept`].
    pub fn remnant(&self, field: SdfField) -> Result<CarriedField, ClipRefusal> {
        let (lo, hi) = self.remnant_box();
        CarriedField::new(field, LatticeTurn::IDENTITY).clipped(lo, hi)
    }

    /// The stage-2 stock that generation reads, from the stage-1 stock shell `stock` (frame A):
    /// the shell turned into frame B and cut at the kerf plane (the module law).
    #[must_use]
    pub fn envelope(&self, stock: &[Triangle]) -> Vec<Triangle> {
        let (lo, hi) = self.kept_box();
        if stock.is_empty() || !stock.iter().all(upright) {
            return cube(lo, hi).facets.to_vec();
        }
        let at = |p: Point3| {
            let q = self.turn.apply(p);
            Point3::new(q.x, q.y, q.z.clamp(lo.z, hi.z))
        };
        stock.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).filter(|t| area2(t) > 0.0).collect()
    }
}

/// Twice the area of `t`, squared.
fn area2(t: &Triangle) -> f64 {
    let n = normal(t);
    n[0] * n[0] + n[1] * n[1] + n[2] * n[2]
}

/// The (unscaled) normal of `t`.
fn normal(t: &Triangle) -> [f64; 3] {
    let (u, v) = ([t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z], [t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z]);
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

/// Is `t` a cap (one Z) or an upright wall (a level normal)? A clamp of Z then cuts the shell
/// exactly.
fn upright(t: &Triangle) -> bool {
    let cap = (t.a.z - t.b.z).abs() <= FLAT_TOL && (t.b.z - t.c.z).abs() <= FLAT_TOL;
    let n = normal(t);
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    cap || (len > 0.0 && n[2].abs() <= FLAT_TOL * len)
}

/// The deepest point of a cut: the distance from the spindle line through `axis` (X, Y) of the
/// cutting move end nearest to it, and its station (Z). `None` when no move cuts.
#[must_use]
pub fn deepest(moves: &[Move], axis: [f64; 2]) -> Option<(f64, f64)> {
    let r = |p: Point3| (p.x - axis[0]).hypot(p.y - axis[1]);
    moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .flat_map(|m| [m.from, m.to])
        .filter(|p| p.is_finite())
        .map(|p| (r(p), p.z))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::cylinder;

    /// The turn over X that puts the far end `far` of frame A at `end` in frame B.
    fn flip(far: f64, end: f64) -> LatticeTurn {
        LatticeTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]], [0.0, 0.0, end + far])
            .expect("a flip over X")
    }

    #[test]
    fn the_kept_block_is_the_piece_above_the_flank_turned_over() {
        // A bar z 0..40, the flank at z 10, the far end to z 5 in frame B: B z 5..35.
        let h = Handover { turn: flip(40.0, 5.0), stock: (Point3::new(-6.0, -6.0, 0.0), Point3::new(6.0, 6.0, 40.0)), flank: 10.0 };
        assert_eq!(h.kept_len(), 30.0);
        assert_eq!(h.gripped_end(), 5.0);
        let (lo, hi) = h.kept_box();
        assert_eq!((lo, hi), (Point3::new(-6.0, -6.0, 5.0), Point3::new(6.0, 6.0, 35.0)));
        assert_eq!(h.remnant_box().1.z, 10.0);
    }

    #[test]
    fn the_envelope_of_a_round_bar_is_the_bar_cut_at_the_kerf() {
        let bar = cylinder(12.0, 40.0, 32).facets.to_vec();
        let h = Handover { turn: flip(40.0, 5.0), stock: (Point3::new(-6.0, -6.0, 0.0), Point3::new(6.0, 6.0, 40.0)), flank: 10.0 };
        let env = h.envelope(&bar);
        let zs: Vec<f64> = env.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).collect();
        assert!(zs.iter().all(|z| (5.0..=35.0).contains(z)), "{zs:?}");
        assert!(zs.contains(&5.0) && zs.contains(&35.0));
        assert_eq!(env.len(), bar.len(), "no wall of a full-length bar folds flat");
        // A shell with a slanted face is read as its block.
        let mut slant = bar.clone();
        slant[0] = Triangle::new(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 1.0), Point3::new(0.0, 1.0, 0.0));
        assert_eq!(h.envelope(&slant).len(), 12, "the box of the kept piece");
    }

    #[test]
    fn the_deepest_point_reads_only_cutting_moves() {
        let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
        let moves = vec![
            Move::new(MoveKind::Rapid, p(9.0, -11.5), p(0.0, -11.5), None),
            Move::new(MoveKind::Feed, p(7.0, -11.5), p(2.0, -11.5), Some(60.0)),
        ];
        assert_eq!(deepest(&moves, [0.0, 0.0]), Some((2.0, -11.5)));
        assert_eq!(deepest(&moves[..1], [0.0, 0.0]), None);
    }
}
