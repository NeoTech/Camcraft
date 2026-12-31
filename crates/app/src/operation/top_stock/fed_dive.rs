//! #10236: when a 3D ladder must carry the stock over its Top although no
//! rapid enters it. Stock that stands over Top Z by no more than the plunge
//! height stops each rapid in the air, and a pass start then FEEDS straight
//! down into it. The ladder runs again with the carried top, so its solid
//! checks and its entry starts read one plane, the one over its own region.
//! Provenance: our own design notes (#4749, #1559); no vendor material.

use super::super::{PriorCell, Region, Toolpath, Triangle, Z_TOL, dives_into, raw_top, under_disc};
use super::LevelStock;
use crate::cl::MoveKind;
use crate::geo2d::Point2;
use crate::stock_sim::Dexel;

impl LevelStock<'_> {
    /// [`LevelStock::carry_need`] of a 3D ladder: a vertical feed down into
    /// standing stock asks for the carried top too, not only a rapid. The 2D
    /// arms keep the rapid-only read (#9038, #9115).
    pub fn carry_need_3d(&self, region: &Region, path: &Toolpath, prior: &mut PriorCell) -> Option<f64> {
        let m = self.carried(region, prior).or_else(|| self.unread_top(region))?;
        let dives = dives_into(path, m, self.stock(), prior.get(), self.tool_r)
            || feeds_into(path, m, self.stock(), prior.get(), self.tool_r);
        dives.then_some(m)
    }

    /// Stock that cannot be read over the region counts at its highest point.
    fn unread_top(&self, region: &Region) -> Option<f64> {
        if !(self.upright && self.boxed) || raw_top(region, self.stock()).is_ok() {
            return None;
        }
        let top = self.top?;
        let zs = self.stock().iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]);
        zs.filter(|z| z.is_finite()).reduce(f64::max).filter(|z| *z > top + Z_TOL)
    }
}

/// Does a vertical feed of `path` go down into stock that stands under the
/// tool's disc and that no earlier cut of the path cleared
/// (`plunge_law::disc_cleared`: a proof, never an estimate)?
fn feeds_into(path: &Toolpath, m: f64, stock: &[Triangle], prior: Option<&Dexel>, tool_r: f64) -> bool {
    path.moves.iter().enumerate().any(|(i, mv)| {
        let vertical = (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y) <= Z_TOL;
        if mv.kind == MoveKind::Rapid || !(vertical && mv.to.z < mv.from.z && mv.to.z < m - Z_TOL) {
            return false;
        }
        let q = Point2::new(mv.to.x, mv.to.y);
        under_disc(q, m, stock, prior, tool_r).is_some_and(|under| mv.to.z < under - Z_TOL)
            && !camcraft_motion::plunge_law::disc_cleared(&path.moves[..i], q, mv.to.z, tool_r)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::Move;
    use crate::geo2d::Loop;
    use crate::geometry::{Point3, cube};

    fn slab() -> Vec<Triangle> {
        cube(Point3::ZERO, Point3::new(40.0, 40.0, 7.7)).facets.to_vec()
    }

    fn mv(kind: MoveKind, a: [f64; 3], b: [f64; 3]) -> Move {
        let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
        Move::new(kind, p(a), p(b), (kind != MoveKind::Rapid).then_some(200.0))
    }

    /// The move of the issue: a rapid to Z8, then a feed to Z6 in Z7.7 stock.
    fn dive() -> Vec<Move> {
        vec![
            mv(MoveKind::Rapid, [20.0, 20.0, 20.0], [20.0, 20.0, 8.0]),
            mv(MoveKind::Plunge, [20.0, 20.0, 8.0], [20.0, 20.0, 6.0]),
        ]
    }

    fn floor() -> Region {
        let at = |x, y| Point2::new(x, y);
        Region::new(vec![Loop::new(vec![at(5.0, 5.0), at(35.0, 5.0), at(35.0, 35.0), at(5.0, 35.0)]).expect("loop")]).expect("region")
    }

    fn level<'a>(stock: &'a [Triangle], part: &'a [Triangle], upright: bool, boxed: bool) -> LevelStock<'a> {
        LevelStock { upright, boxed, declared: Some(stock), part, analytic: true, top: Some(6.0), tool_r: 5.0, doubt: None, along: false }
    }

    #[test]
    fn a_feed_straight_down_into_standing_stock_asks_for_the_carried_top() {
        let (stock, path) = (slab(), Toolpath::new(dive()));
        let ls = level(&stock, &stock, true, true);
        let mut prior = PriorCell::new(None);
        assert_eq!(ls.carry_need(&floor(), &path, &mut prior), None, "no rapid enters the stock");
        assert_eq!(ls.carry_need_3d(&floor(), &path, &mut prior), Some(7.7));
        let air = Toolpath::new(vec![mv(MoveKind::Plunge, [20.0, 20.0, 12.0], [20.0, 20.0, 7.7])]);
        assert_eq!(ls.carry_need_3d(&floor(), &air, &mut prior), None, "a feed that stops on the stock top");
        let beside = Toolpath::new(vec![mv(MoveKind::Plunge, [60.0, 20.0, 12.0], [60.0, 20.0, 6.0])]);
        assert_eq!(ls.carry_need_3d(&floor(), &beside, &mut prior), None, "a feed beside the stock");
    }

    #[test]
    fn a_tall_boss_of_the_part_does_not_raise_the_carried_top() {
        let stock = slab();
        let boss = cube(Point3::ZERO, Point3::new(4.0, 4.0, 15.0)).facets.to_vec();
        let ls = level(&stock, &boss, true, true);
        assert_eq!(ls.carry_need_3d(&floor(), &Toolpath::new(dive()), &mut PriorCell::new(None)), Some(7.7));
    }

    #[test]
    fn a_disc_that_the_path_or_the_program_ahead_cleared_is_air() {
        let stock = slab();
        let ls = level(&stock, &stock, true, true);
        let mut cut = vec![mv(MoveKind::Feed, [10.0, 20.0, 6.0], [30.0, 20.0, 6.0])];
        cut.extend(dive());
        assert_eq!(ls.carry_need_3d(&floor(), &Toolpath::new(cut), &mut PriorCell::new(None)), None, "cut by the path");
        let faced = Dexel::block(0.0, 0.0, 40.0, 40.0, 6.0, 0.5).expect("grid");
        let mut prior = PriorCell::of_grids(Some(faced), None);
        assert_eq!(ls.carry_need_3d(&floor(), &Toolpath::new(dive()), &mut prior), None, "faced by the program ahead");
    }

    #[test]
    fn stock_that_cannot_be_read_counts_at_its_highest_point() {
        let mut stock = slab();
        // A lying facet with a corner that no number can read.
        stock.push(Triangle::new(Point3::new(10.0, 10.0, 7.0), Point3::new(20.0, 10.0, f64::NAN), Point3::new(10.0, 20.0, 7.0)));
        assert!(raw_top(&floor(), &stock).is_err());
        let path = Toolpath::new(dive());
        assert_eq!(level(&stock, &stock, true, true).carry_need_3d(&floor(), &path, &mut PriorCell::new(None)), Some(7.7));
        for (upright, boxed) in [(false, true), (true, false)] {
            let ls = level(&stock, &stock, upright, boxed);
            assert_eq!(ls.carry_need_3d(&floor(), &path, &mut PriorCell::new(None)), None, "no world height to carry");
        }
    }
}
