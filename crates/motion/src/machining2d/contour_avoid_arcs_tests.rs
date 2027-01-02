//! Unit pins of `contour_avoid_arcs` (#8664, #8738): which result breaks the
//! rule, where a cut ends, which arc a line has without the items, which part of
//! it a run of lines takes, and when the path stays as it was.
//! Provenance: our own test geometry; no vendor material.

use super::super::contour::{Lead, Side};
use super::*;
use crate::cl::{CompSide, CompSpan};
use crate::entry::Entry3D;
use crate::geometry::Triangle;
use crate::links::Links;
use crate::tools::ToolGeom;
use camcraft_sim::verify::{AvoidItem, Cutter};

pub(super) fn params(tol: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 12.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: tol,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 2.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// An upright box from `lo` to `hi`.
pub(super) fn block(lo: [f64; 3], hi: [f64; 3]) -> AvoidItem {
    let v = |i: usize| Point3::new([lo[0], hi[0]][i & 1], [lo[1], hi[1]][(i >> 1) & 1], [lo[2], hi[2]][(i >> 2) & 1]);
    let quads = [[4, 5, 7, 6], [0, 2, 3, 1], [0, 1, 5, 4], [2, 6, 7, 3], [1, 3, 7, 5], [2, 0, 4, 6]];
    let tris = quads.iter().flat_map(|q| [Triangle::new(v(q[0]), v(q[1]), v(q[2])), Triangle::new(v(q[0]), v(q[2]), v(q[3]))]).collect();
    AvoidItem { label: "item".into(), tris, edges: vec![] }
}

pub(super) fn spec(items: Vec<AvoidItem>) -> AvoidSpec {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 15.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 16.0, holder_len: 35.0 };
    AvoidSpec { items, cutter: Cutter::flat(&tool), clearance: 1.0 }
}

/// `n + 1` points clockwise on the circle R25 about zero, from the angle `a` on in
/// steps of 1/128 turn.
pub(super) fn round(a: f64, n: usize) -> Vec<Point2> {
    (0..=n).map(|k| a - TAU * k as f64 / 128.0).map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin())).collect()
}

fn feed(a: Point2, b: Point2, z: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.x, a.y, z), Point3::new(b.x, b.y, z), Some(800.0))
}

/// A plunge to the first of `pts`, a line to each other one at `z`, and a retract.
pub(super) fn cut(pts: &[Point2], z: f64) -> Toolpath {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let mut moves = vec![Move::new(MoveKind::Plunge, Point3::new(a.x, a.y, 15.0), Point3::new(a.x, a.y, z), Some(200.0))];
    moves.extend(pts.windows(2).map(|w| feed(w[0], w[1], z)));
    moves.push(Move::new(MoveKind::Rapid, Point3::new(b.x, b.y, z), Point3::new(b.x, b.y, 15.0), None));
    Toolpath::new(moves)
}

/// The arcs of the whole ring R25 on the level `z`.
pub(super) fn rings(z: f64, p: &ContourParams) -> RingArcs {
    let mut rings = RingArcs::default();
    rings.read(z, &round(0.0, 128), p);
    rings
}

fn arcs(t: &Toolpath) -> Vec<Move> {
    t.moves.iter().filter(|m| m.arc.is_some()).copied().collect()
}

#[test]
fn a_run_of_lines_is_the_arc_that_the_ring_has_there_without_the_items() {
    // The ring starts at angle 0. The cut covers 60 chords of it.
    let p = params(0.01);
    let path = cut(&round(0.0, 128)[20..=80], 0.0);
    let far = spec(vec![block([90.0, 0.0, -5.0], [95.0, 5.0, 20.0])]);
    let out = refit(path.clone(), &rings(0.0, &p), &p, &far);
    assert!(holds(&path, &out, &p));
    let lines = out.moves.iter().filter(|m| flat_line(m)).count();
    assert!((1..=3).contains(&arcs(&out).len()) && lines <= 2, "{} arcs, {lines} lines", arcs(&out).len());
    // On a level that was not read, and on one where the ring has lines without
    // the items too, the lines stay, though the level below has arcs.
    let mut other = rings(0.0, &p);
    let high = cut(&round(0.0, 128)[20..=80], 5.0);
    assert_eq!(refit(high.clone(), &other, &p, &far), high, "the level was not read");
    let chords = round(0.0, 128);
    chords.windows(2).for_each(|w| other.read(5.0, w, &p));
    assert_eq!(refit(high.clone(), &other, &p, &far), high, "the ring has lines there");
    assert_ne!(refit(path.clone(), &other, &p, &far), path, "and the level below keeps its arcs");
    // Two rings with other arcs over the same lines do not settle it.
    let mut two = rings(0.0, &p);
    two.read(0.0, &chords, &p);
    assert_ne!(refit(path.clone(), &two, &p, &far), path, "the same arcs twice");
    chords.windows(2).for_each(|w| two.read(0.0, w, &p));
    assert_eq!(refit(path.clone(), &two, &p, &far), path, "one ring has lines there");
}

#[test]
fn lines_beside_an_item_stay_and_the_rest_are_arcs() {
    // The cut goes past the item, whose face at X 29.02 is the nearest at angle 0:
    // the least gap is 1.02 mm there, and an arc bows 0.0075 mm to it. The first
    // item is behind the cut.
    let p = params(0.01);
    let pts = round(TAU / 8.0, 32);
    let path = cut(&pts, 0.0);
    let mut ring = RingArcs::default();
    ring.read(0.0, &pts, &p);
    let clear = refit(path.clone(), &ring, &p, &spec(vec![block([-95.0, 0.0, -5.0], [-90.0, 5.0, 20.0])]));
    let beside = refit(path.clone(), &ring, &p, &spec(vec![block([29.02, -9.0, -5.0], [33.0, 9.0, 20.0])]));
    assert!(arcs(&clear).iter().any(|m| m.from.y > 5.0 && m.to.y < -5.0), "one arc goes past Y 0");
    let split = arcs(&beside);
    assert!(split.iter().any(|m| m.to.y > 0.0) && split.iter().any(|m| m.from.y < 0.0), "an arc on each side: {split:?}");
    assert!(split.iter().all(|m| m.from.y.signum() == m.to.y.signum()), "and none past the item: {split:?}");
    assert!(holds(&path, &beside, &p));
}

#[test]
fn the_path_stays_when_the_result_breaks_the_rule() {
    let p = params(0.01);
    let path = cut(&round(0.0, 128)[20..=80], 0.0);
    let far = spec(vec![block([90.0, 0.0, -5.0], [95.0, 5.0, 20.0])]);
    let good = refit(path.clone(), &rings(0.0, &p), &p, &far);
    assert!(passes(&path, &good, &p, &far));
    let mut bad = good.clone();
    bad.moves[0].from.z += 1.0;
    assert!(!passes(&path, &bad, &p, &far), "another plunge");
    assert!(!passes(&path, &good, &params(0.0075), &far), "the arcs bow 0.00753 mm");
}

#[test]
fn the_path_stays_when_the_verifier_refuses_the_result() {
    // The retract goes through an item: main never posts such a path, so this is
    // the only way to see that the verdict counts.
    let p = params(0.01);
    let path = cut(&round(0.0, 128)[20..=80], 0.0);
    let at = path.moves[path.moves.len() - 1].to;
    let through = spec(vec![block([at.x - 1.0, at.y - 1.0, 9.0], [at.x + 1.0, at.y + 1.0, 12.0])]);
    assert_eq!(refit(path.clone(), &rings(0.0, &p), &p, &through), path);
}

/// The one new arc of [`parts`] over `pts` on the circle of `ring`.
fn part(ring: RingArc, pts: &[Point2], p: &ContourParams) -> Vec<(usize, usize)> {
    let run: Vec<Move> = pts.windows(2).map(|w| feed(w[0], w[1], 0.0)).collect();
    parts(ring, &run, 7, p).iter().map(|s| (s.at - 7, s.end - 7)).collect()
}

#[test]
fn round_a_corner_the_last_whole_line_at_an_item_stays() {
    // The tool is 6 mm: an arc of R3 goes round a sharp corner, one of R3.8 round a
    // wall of R0.8, and one of R25 is no corner.
    let p = params(0.01);
    let zero = Point2::new(0.0, 0.0);
    let on = |r: f64, a: f64| Point2::new(r * a.cos(), -r * a.sin());
    // Points 0 to 10, 0.2 rad apart, and one 0.02 rad after point 1 and before 9.
    let at = [0.0, 0.2, 0.22, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.78, 1.8, 2.0];
    let free = |r: f64, from: usize, to: usize| {
        let pts = at.map(|a| on(r, a));
        let ring = RingArc { center: zero, ccw: false, from: pts[0], to: pts[12] };
        let run: Vec<Move> = pts[from..=to].windows(2).map(|w| feed(w[0], w[1], 0.0)).collect();
        let free = ring.free(&run, &p);
        (from + free.start, from + free.end)
    };
    assert_eq!(free(3.0, 0, 12), (0, 12), "no item cuts the arc");
    assert_eq!(free(3.0, 0, 9), (0, 8));
    assert_eq!(free(3.0, 3, 12), (4, 12));
    assert_eq!(free(3.0, 1, 11), (3, 9), "a short line does not count");
    assert_eq!(free(3.0, 5, 6), (6, 6), "one line");
    assert_eq!(free(3.7, 1, 11), (3, 9));
    assert_eq!(free(3.8, 1, 11), (1, 11));
    assert_eq!(free(25.0, 1, 11), (1, 11));
}

#[test]
fn a_part_of_a_ring_arc_stands_off_its_lines_by_no_more_than_that_arc() {
    let p = params(0.01);
    let pts = round(0.0, 12);
    // R25 with facets of 1/128 turn: an arc through the points bows 0.00753 mm.
    let at = |dr: f64, dx: f64| RingArc { center: Point2::new(dx, 0.0), ccw: false, from: pts[0], to: Point2::new(dx + 25.0 + dr, 0.0) };
    assert_eq!(part(at(0.0, 0.0), &pts, &p), [(0, 12)], "all the lines");
    // The ends of the lines that an item cut are off the circle: they stay lines.
    let mut cut = pts.clone();
    (cut[0], cut[12]) = (Point2::new(25.0, 0.4), Point2::new(cut[12].x - 0.3, cut[12].y - 0.2));
    assert_eq!(part(at(0.0, 0.0), &cut, &p), [(1, 11)]);
    // An arc with its circle 0.003 mm inside of the points bows 0.0045 mm: an arc
    // through the points is 0.003 mm farther out than that, and the lines stay.
    assert_eq!(part(at(-0.003, 0.0), &pts, &p), []);
    assert_eq!(part(at(-0.00009, 0.0), &pts, &p), [(0, 12)], "0.00009 mm is the same place");
    // An arc on a circle 0.003 mm outside of them bows more, so theirs is good.
    assert_eq!(part(at(0.003, 0.0), &pts, &p), [(0, 12)]);
    // Not round the other way.
    assert_eq!(part(RingArc { ccw: true, ..at(0.0, 0.0) }, &pts, &p), []);
    // It is a part of that arc, with its center, and no fit of its own on the few points.
    let four = |v: f64| (v * 1e4).round() / 1e4;
    let run: Vec<Move> = pts[..=4].windows(2).map(|w| feed(Point2::new(four(w[0].x), four(w[0].y)), Point2::new(four(w[1].x), four(w[1].y)), 0.0)).collect();
    let centers: Vec<_> = parts(at(0.0, 0.0), &run, 0, &p).iter().filter_map(|s| s.arc.arc).map(|a| a.center).collect();
    assert_eq!(centers, [at(0.0, 0.0).center]);
}

#[test]
fn a_new_arc_goes_no_deeper_into_the_wall_than_half_a_posted_digit() {
    let p = params(0.01);
    let pts = round(0.0, 12);
    let ring = |c: Point2, to: Point2| RingArc { center: c, ccw: false, from: pts[0], to };
    let zero = Point2::new(0.0, 0.0);
    // Clockwise and climb: the wall is on the side of the center, and an arc through
    // the points is outside of their lines. With the wall on the other side, as in a
    // hole, the same arc would cut 0.00753 mm deeper than the lines.
    assert_eq!(part(ring(zero, pts[12]), &pts, &p), [(0, 12)]);
    assert_eq!(part(ring(zero, pts[12]), &pts, &ContourParams { climb: false, ..params(0.1) }), []);
    // Fine facets are no matter there: 0.0004 mm deeper is an arc, 0.0006 mm is not.
    // And never more than the tolerance.
    let up = |tol: f64| ContourParams { climb: false, ..params(tol) };
    let hole = |deep: f64, tol: f64| {
        let fine = facets(deep);
        part(ring(zero, fine[48]), &fine, &up(tol))
    };
    assert_eq!((hole(4e-4, 0.1), hole(6e-4, 0.1)), (vec![(0, 48)], vec![]));
    assert_eq!((hole(4e-4, 4.1e-4), hole(4e-4, 3.9e-4)), (vec![(0, 48)], vec![]));
    // Point 6 is a little out of the circle. An arc about zero is deeper than that
    // point by as much; over 0.0005 mm the arc has a center for which it goes through it.
    let about = |out: f64| {
        let mut off = pts.clone();
        off[6] = Point2::new(off[6].x * (1.0 + out / 25.0), off[6].y * (1.0 + out / 25.0));
        let run: Vec<Move> = off.windows(2).map(|w| feed(w[0], w[1], 0.0)).collect();
        let wide = RingArc { center: zero, ccw: false, from: pts[0], to: Point2::new(25.003, 0.0) };
        let c = under(wide, &run, zero, &params(0.02)).and_then(|m| m.arc).expect("an arc").center;
        (dist(c, zero), dist(off[6], c) - dist(off[0], c))
    };
    assert_eq!(about(0.0004).0, 0.0);
    let (moved, deep) = about(0.0006);
    assert!(moved > 0.01 && deep.abs() < 1e-6, "{moved} mm from zero, {deep} mm deep");
}

/// 48 facets clockwise on the circle R25 about zero, each one `bow` mm deep.
fn facets(bow: f64) -> Vec<Point2> {
    let step = 2.0 * (1.0 - bow / 25.0).acos();
    (0..=48).map(|k| -step * f64::from(k)).map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin())).collect()
}

#[test]
fn a_new_arc_leaves_no_more_stock_than_the_arc_of_the_ring() {
    // A hole: the wall is outside of the circle. Point 6 stands 0.0004 mm out of it, so
    // an arc about zero leaves that much there. Nothing else is against that arc.
    let p = ContourParams { climb: false, ..params(0.1) };
    let mut pts = facets(1e-4);
    pts[6] = Point2::new(pts[6].x * (1.0 + 4e-4 / 25.0), pts[6].y * (1.0 + 4e-4 / 25.0));
    let run: Vec<Move> = pts.windows(2).map(|w| feed(w[0], w[1], 0.0)).collect();
    let zero = Point2::new(0.0, 0.0);
    let on = |r: f64| under(RingArc { center: zero, ccw: false, from: pts[0], to: Point2::new(r, 0.0) }, &run, zero, &p).is_some();
    assert!(on(25.0), "the arc of the ring leaves as much");
    assert!(on(25.00009) && !on(25.00011), "0.0001 mm more counts as the same");
    assert!(!on(25.0004), "the arc of the ring goes through that point");
}

#[test]
fn no_new_arc_stands_off_its_lines_by_more_than_the_tolerance() {
    // The bow is 0.00753 mm. Main's fit goes up to 1.5 times the tolerance where
    // the vertices are off the circle; a new arc does not.
    let pts = round(0.0, 12);
    let ring = RingArc { center: Point2::new(0.0, 0.0), ccw: false, from: pts[0], to: pts[12] };
    assert_eq!(part(ring, &pts, &params(0.0076)), [(0, 12)]);
    assert_eq!(part(ring, &pts, &params(0.0075)), []);
}

#[test]
fn a_cut_is_one_height_and_one_feed_and_no_compensated_span() {
    let pts = round(0.0, 6);
    let path = cut(&pts, 0.0);
    let ends = |t: &Toolpath| (0..t.moves.len()).map(|i| cut_end(t, i)).collect::<Vec<_>>();
    assert_eq!(ends(&path), [0, 7, 7, 7, 7, 7, 7, 7], "the lines are one cut, the plunge and the retract none");
    let with = |f: &dyn Fn(&mut Move)| {
        let mut t = path.clone();
        f(&mut t.moves[4]);
        cut_end(&t, 1)
    };
    assert_eq!(with(&|m| m.feed = Some(400.0)), 4);
    assert_eq!(with(&|m| (m.from.z, m.to.z) = (1.0, 1.0)), 4);
    assert_eq!(with(&|m| m.to.z = 1.0), 4);
    assert_eq!(with(&|m| m.kind = MoveKind::Rapid), 4);
    assert_eq!(with(&|m| m.arc = m.with_arc(Point2::new(0.0, 0.0), false).arc), 4);
    assert_eq!(with(&|m| m.axis = Some([0.0, 0.0, 1.0])), 4);
    assert_eq!(with(&|m| m.rotary = Some(0.0)), 4);
    let mut comp = path.clone();
    comp.comps = vec![span(3, 5)];
    assert_eq!(ends(&comp), [0, 3, 3, 3, 4, 5, 7, 7]);
}

pub(super) fn span(first: usize, last: usize) -> CompSpan {
    CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first, last, programmed: vec![] }
}

#[test]
fn the_rule_refuses_each_other_change_of_the_path() {
    let mut path = cut(&round(0.0, 20), 0.0);
    path.moves.push(Move::new(MoveKind::Rapid, path.moves[21].to, Point3::new(0.0, 0.0, 15.0), None));
    path.comps = vec![span(22, 22)];
    let zero = Point2::new(0.0, 0.0);
    let arc = feed(xy(path.moves[4].from), xy(path.moves[12].to), 0.0).with_arc(zero, false);
    let good = splice(&path, &[Swap { at: 4, end: 13, arc }]);
    assert_eq!((good.moves.len(), good.comps[0].first), (15, 14), "nine lines are one arc");
    let p = params(0.01);
    assert!(holds(&path, &path, &p) && holds(&path, &good, &p));
    let bad = |what: &str, f: &dyn Fn(&mut Toolpath)| {
        let mut t = good.clone();
        f(&mut t);
        assert!(!holds(&path, &t, &p), "{what}");
    };
    bad("a line that moved", &|t| t.moves[2].to.x += 1e-9);
    bad("a line with another feed", &|t| t.moves[2].feed = Some(801.0));
    bad("a line less", &|t| t.moves.retain(|m| *m != path.moves[2]));
    bad("a move more", &|t| t.moves.insert(2, t.moves[1]));
    bad("no last move", &|t| t.moves.truncate(14));
    bad("an arc to no vertex", &|t| t.moves[4].to.x += 1e-9);
    bad("an arc from no vertex", &|t| t.moves[4].from.x += 1e-9);
    bad("an arc with another feed", &|t| t.moves[4].feed = Some(801.0));
    bad("an arc at another height", &|t| (t.moves[4].from.z, t.moves[4].to.z) = (1.0, 1.0));
    bad("a helix", &|t| t.moves[4].to.z = 1.0);
    bad("a rapid arc", &|t| t.moves[4].kind = MoveKind::Rapid);
    bad("the way round the circle", &|t| t.moves[4] = t.moves[4].with_arc(zero, true));
    bad("an arc off its lines", &|t| t.moves[4] = t.moves[4].with_arc(Point2::new(0.0, 1.0), false));
    bad("an arc in another plane", &|t| t.moves[4] = t.moves[4].with_arc_in(zero, false, ArcPlane::Xz));
    bad("a line for lines", &|t| t.moves[4].arc = None);
    bad("a span that moved", &|t| t.comps[0].first -= 1);
    bad("no span", &|t| t.comps.clear());
    // The bow of this arc is 0.00753 mm.
    assert!(!holds(&path, &good, &params(0.0075)) && holds(&path, &good, &params(0.0076)));
    // With the wall on the other side the same arc cuts 0.00753 mm into it.
    assert!(!holds(&path, &good, &ContourParams { climb: false, ..params(0.1) }));
    // With no span to miss a move, and on facets so fine that the wall has no word.
    let fine = Toolpath { comps: vec![], ..cut(&facets(1e-4), 0.0) };
    let arc = |ccw| feed(xy(fine.moves[1].from), xy(fine.moves[48].to), 0.0).with_arc(zero, ccw);
    let whole = |ccw| splice(&fine, &[Swap { at: 1, end: 49, arc: arc(ccw) }]);
    assert!(holds(&fine, &whole(false), &p) && !holds(&fine, &whole(true), &p), "the long way round");
    let mut short = whole(false);
    short.moves.pop();
    assert!(!holds(&fine, &short, &p), "no retract");
}
