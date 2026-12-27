//! Issue #9289: the true circle of an upright round stock, for the cutter's rapid law. Provenance: the sagitta of a regular polygon in its circle, `r (1 - cos(pi / n))`; our own reading of the shop rule "never rapid into uncut stock"; no vendor material consulted.
//!
//! The mesh of a round stock is a polygon with its corners on the circle, so
//! metal stands outside each side: 0.24 mm at the middle of a side for a
//! diameter of 100 mm, 0.72 mm for 300 mm. The column law reads the stock's
//! outline, and a cutter that goes through that sliver read as air.
//!
//! The error is sideways only: the flat top of an upright round is exact. So
//! the footprint of the stock grows here, and neither the tool's radius nor
//! any height does. A tool in a channel that its own cuts opened keeps its
//! verdict.
//!
//! The outline itself says if it is such a polygon: one loop, with each side
//! nearly as far from the centre as the corners. A box is none, and it reads as
//! before. A round that lies on its side is none too: [`super::RoundBar`] is its
//! reading (#9335). A flat round that leans by a few
//! degrees passes too: its circle has the largest radius of the shadow, so it
//! holds the metal, and a hop that is clear by less than the difference is held.

use super::prior::{acquit_dives_under, prior_surface};
use super::rapids::RINGS;
use super::types::{VerifyContext, Warning};
use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region, point_segment_distance};
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::Columns;

/// The least share of the corners' radius at which each side of the outline
/// stands. A polygon of 32 sides has 0.995; a square has 0.71.
const ROUND: f64 = 0.99;

/// The circle that the outline of an upright round stock is a polygon of.
#[derive(Clone, Copy, Debug)]
pub struct RoundStock<'a> {
    outline: &'a Region,
    centre: Point2,
    radius: f64,
    /// How far the nearest side stands from the centre.
    side: f64,
}

impl<'a> RoundStock<'a> {
    /// The round that `cx` is judged beside. `None`: the stock is no declared
    /// shape ([`VerifyContext::analytic_stock`]), or its outline is no such
    /// polygon.
    #[must_use]
    pub fn of(cx: &VerifyContext<'a>) -> Option<Self> {
        let outline = cx.stock.or(cx.stock_outline).filter(|_| cx.analytic_stock)?;
        let [ring] = outline.loops() else { return None };
        let (lo, hi) = outline.bounds()?;
        let centre = Point2::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5);
        let pts = ring.points();
        let radius = pts.iter().map(|p| (p.x - centre.x).hypot(p.y - centre.y)).fold(0.0, f64::max);
        let next = pts.iter().cycle().skip(1);
        let side = pts.iter().zip(next).map(|(a, b)| point_segment_distance(centre, *a, *b)).fold(f64::INFINITY, f64::min);
        (radius.is_finite() && radius > 0.0 && side >= ROUND * radius).then_some(Self { outline, centre, radius, side })
    }

    /// Whether `q` stands in the true round and outside its mesh.
    pub(super) fn in_sliver(&self, q: Point2) -> bool {
        (q.x - self.centre.x).hypot(q.y - self.centre.y) < self.radius && !self.outline.contains(q)
    }

    /// The samples of the tool's footprint of radius `d` about `c` that come
    /// nearest to the axis: one on each ring of [`super::rapids::footprint`],
    /// with the radius its lift is read at there. A ring round the axis has none.
    pub(super) fn toward(self, c: Point2, d: f64) -> impl Iterator<Item = (Point2, f64)> {
        let (dx, dy) = (self.centre.x - c.x, self.centre.y - c.y);
        let far = dx.hypot(dy);
        let ring = move |k: usize| d * k as f64 / RINGS as f64;
        (1..=RINGS)
            .filter(move |k| ring(*k) > 0.0 && ring(*k) <= far)
            .map(move |k| (Point2::new(c.x + dx * ring(k) / far, c.y + dy * ring(k) / far), ring(k - 1)))
    }

    /// The point of the line from `a` to `b` that is nearest to the axis.
    pub(super) fn nearest_on(&self, a: Point2, b: Point2) -> Point2 {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let along = (self.centre.x - a.x) * dx + (self.centre.y - a.y) * dy;
        let t = along / (dx * dx + dy * dy);
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        Point2::new(a.x + dx * t, a.y + dy * t)
    }

    /// `facets` (the mesh of this stock) made wider about its axis until each
    /// side is outside the true circle, every height kept: a closed solid that
    /// holds the real stock, for the re-reads that clear a rapid.
    #[must_use]
    pub fn around(&self, facets: &[Triangle]) -> Vec<Triangle> {
        let k = self.radius / self.side;
        let out = |p: Point3| Point3::new(self.centre.x + (p.x - self.centre.x) * k, self.centre.y + (p.y - self.centre.y) * k, p.z);
        facets.iter().map(|t| Triangle::new(out(t.a), out(t.b), out(t.c))).collect()
    }

    /// [`super::acquit_by_prior`] for a dive beside this round. The grid
    /// `prior` holds a column where its centre is in the circle, so a contact
    /// thinner than a cell can have no such centre under the tool, and the
    /// uncut metal there read as air. Each point of the round has a centre of
    /// the round within one cell diagonal, so for such a contact the read is
    /// wider by that diagonal. A dive deeper in the round, for example down a
    /// bore that is open a little wider than the tool, is read as before.
    pub fn acquit_by_prior(&self, path: &Toolpath, prior: &Columns<'_>, tool_r: f64, z_tol: f64, warns: &mut Vec<Warning>) {
        let diagonal = prior.cell() * std::f64::consts::SQRT_2;
        acquit_dives_under(path, z_tol, warns, |q, _| {
            let deep = self.radius + tool_r - (q.x - self.centre.x).hypot(q.y - self.centre.y);
            let thin = deep > 0.0 && deep < diagonal;
            prior_surface(prior, q, if thin { tool_r + diagonal } else { tool_r })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Loop;

    /// The outline of a round of `n` sides about (5, -3), its first corner at `turn`.
    fn ring(r: f64, n: usize, turn: f64) -> Region {
        let at = |k: usize| (turn + std::f64::consts::TAU * k as f64 / n as f64).sin_cos();
        let pts = (0..n).map(at).map(|(s, c)| Point2::new(5.0 + r * c, r * s - 3.0)).collect();
        Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
    }

    fn on(region: &Region, analytic_stock: bool) -> VerifyContext<'_> {
        VerifyContext { stock: Some(region), analytic_stock, ..VerifyContext::default() }
    }

    #[test]
    fn a_round_is_read_at_its_true_circle_and_no_further() {
        for turn in [0.0, 0.03] {
            let region = ring(50.0, 32, turn);
            let round = RoundStock::of(&on(&region, true)).expect("a round");
            let mid = turn + std::f64::consts::PI / 32.0;
            let at = |r: f64, a: f64| Point2::new(5.0 + r * a.cos(), r * a.sin() - 3.0);
            assert!(round.in_sliver(at(49.99, mid)), "between the side and the circle");
            assert!(!round.in_sliver(at(50.01, mid)), "past the circle");
            assert!(!round.in_sliver(at(49.7, mid)), "in the mesh already");
            assert!(!round.in_sliver(at(50.01, turn)), "past a corner");
        }
    }

    #[test]
    fn another_shape_gives_no_round() {
        let round = ring(50.0, 32, 0.0);
        assert!(RoundStock::of(&on(&round, false)).is_none(), "a model that is a polygon is exact");
        assert!(RoundStock::of(&on(&ring(50.0, 4, 0.0), true)).is_none(), "a box");
        assert!(RoundStock::of(&VerifyContext { analytic_stock: true, ..VerifyContext::default() }).is_none(), "no stock");
    }

    /// A rapid along a chord 0.1 mm in the circle at the middle of a side: held
    /// in uncut stock, and clear level with the top or in the channel that a cut
    /// before it opened. The radius of the tool does not grow.
    #[test]
    fn the_rapid_law_reads_the_circle_and_the_cuts() {
        use crate::cl::{Move, MoveKind, Toolpath};
        use crate::verify::{ToolGeom, Warning, verify};
        let region = ring(50.0, 32, 0.0);
        let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 3.0, holder_len: 30.0 };
        let (s, c) = (std::f64::consts::PI / 32.0).sin_cos();
        let at = |t: f64, z: f64| Point3::new(5.0 + c * 52.9 - s * t, s * 52.9 + c * t - 3.0, z);
        let run = |z: f64, cut: bool, analytic_stock: bool| {
            let cx = VerifyContext { region: &region, tool: &tool, stock_top_z: 10.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-6, ..on(&region, analytic_stock) };
            let mut moves = vec![Move::new(MoveKind::Rapid, at(20.0, z), at(-20.0, z), None)];
            if cut {
                moves.insert(0, Move::new(MoveKind::Feed, at(-20.0, z), at(20.0, z), Some(500.0)));
            }
            let last = moves.len() - 1;
            verify(&Toolpath { moves, ..Toolpath::default() }, &cx).contains(&Warning::RapidInStock { at: last })
        };
        assert!(run(5.0, false, true), "in the round");
        assert!(!run(5.0, false, false), "the mesh alone is not met");
        assert!(!run(5.0, true, true), "in its own channel");
        assert!(!run(10.0, false, true), "level with the top");
    }

    /// The rim samples of the footprint are 22.5 degrees apart, and a wide
    /// cutter went 0.5 mm into a round between two of them. The sample toward
    /// the axis finds each contact, for a rapid across and for a rapid down.
    #[test]
    fn a_contact_between_two_rim_samples_is_found_at_each_angle() {
        use crate::cl::{Move, MoveKind, Toolpath};
        use crate::verify::{ToolGeom, Warning, verify};
        let region = ring(50.0, 32, 0.0);
        for r in [3.0, 25.0] {
            let tool = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 30.0, shank_radius: r, shank_len: 30.0, holder_radius: r, holder_len: 30.0 };
            let cx = VerifyContext { region: &region, tool: &tool, stock_top_z: 10.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-6, ..on(&region, true) };
            for step in 0..64 {
                let (s, c) = (f64::from(step) * 5.625_f64 + 0.7 * f64::from(step % 3)).to_radians().sin_cos();
                let held = |deep: f64, down: bool| {
                    let far = 50.0 + r - deep;
                    let at = |t: f64, z: f64| Point3::new(5.0 + c * far - s * t, s * far + c * t - 3.0, z);
                    let (from, to) = if down { (at(0.0, 20.0), at(0.0, 5.0)) } else { (at(33.0, 5.0), at(-40.0, 5.0)) };
                    let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, from, to, None)], ..Toolpath::default() };
                    verify(&path, &cx).contains(&Warning::RapidInStock { at: 0 })
                };
                for down in [false, true] {
                    assert!(held(0.02, down), "radius {r}, step {step}, down {down}: in the round");
                    assert!(!held(-0.001, down), "radius {r}, step {step}, down {down}: clear");
                }
            }
        }
    }

    /// A dive 0.1 mm in the round, re-read on the grid of the cuts ahead: held
    /// where they left the round uncut, and clear in a channel that they cut
    /// wider than the tool. Down a bore as wide as the tool it is clear as before.
    #[test]
    fn the_cuts_ahead_clear_a_dive_only_where_they_cut() {
        use crate::cl::{Move, MoveKind};
        use crate::stock_sim::Dexel;
        let region = ring(50.0, 32, 0.0);
        let cx = on(&region, true);
        let round = RoundStock::of(&cx).expect("a round");
        for step in 0..64 {
            let (s, c) = (f64::from(step) * 5.625_f64 + 0.7 * f64::from(step % 3)).to_radians().sin_cos();
            let at = |far: f64, t: f64, z: f64| Point3::new(5.0 + c * far - s * t, s * far + c * t - 3.0, z);
            // `cut`: a chord across the contact, or a hole, of that radius to Z0.
            let held = |far: f64, cut: Option<(f64, f64)>| {
                let mut grid = Dexel::block(-50.0, -58.0, 60.0, 52.0, 10.0, 0.4).expect("grid");
                let (nx, ny) = (grid.nx, grid.ny);
                for (ix, iy) in (0..ny).flat_map(|iy| (0..nx).map(move |ix| (ix, iy))) {
                    let p = grid.center(ix, iy);
                    if (p.x - 5.0).hypot(p.y + 3.0) > 50.0
                        && let Some(k) = grid.col(p)
                    {
                        grid.lower(k, f64::NEG_INFINITY);
                    }
                }
                if let Some((half, r)) = cut {
                    grid.cut_chord(at(far, -half, 0.0), at(far, half, 0.0), r);
                }
                let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, at(far, 0.0, 20.0), at(far, 0.0, 5.0), None)], ..Toolpath::default() };
                let mut warns = vec![Warning::RapidInStock { at: 0 }];
                round.acquit_by_prior(&path, &Columns::of_grid(&grid), 3.0, 1e-6, &mut warns);
                !warns.is_empty()
            };
            for deep in [0.02, 0.1, 0.3] {
                assert!(held(53.0 - deep, None), "step {step}, {deep} mm in it, uncut");
                assert!(!held(53.0 - deep, Some((20.0, 4.0))), "step {step}, {deep} mm in it, in a wide channel");
            }
            assert!(!held(30.0, Some((0.0, 3.0))), "step {step}, down a bore of the tool's radius");
        }
    }

    /// The wider solid holds the circle at the middle of a side, and its top stays.
    #[test]
    fn the_solid_around_a_round_holds_it() {
        let region = ring(50.0, 32, 0.0);
        let round = RoundStock::of(&on(&region, true)).expect("a round");
        let pts = region.loops()[0].points().to_vec();
        let cap: Vec<Triangle> = (1..pts.len() - 1)
            .map(|k| Triangle::new(Point3::new(pts[0].x, pts[0].y, 7.0), Point3::new(pts[k].x, pts[k].y, 7.0), Point3::new(pts[k + 1].x, pts[k + 1].y, 7.0)))
            .collect();
        let wide = round.around(&cap);
        let centre = Point2::new(5.0, -3.0);
        for t in &wide {
            assert!(t.a.z == 7.0 && t.b.z == 7.0 && t.c.z == 7.0);
            let gap = point_segment_distance(centre, Point2::new(t.b.x, t.b.y), Point2::new(t.c.x, t.c.y));
            assert!(gap >= 50.0 - 1e-6, "a side at {gap}");
        }
    }
}
