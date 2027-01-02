//! Pins of the 3D gap (#8738): the search against closed forms (a wall, a slope,
//! an item under the cut, one over the holder), against a plain bisection on the
//! whole item, and its three bounds.
//! Provenance: our own test geometry; no vendor material.

use super::*;
use crate::cl::MoveKind;
use crate::tools::ToolGeom;

/// 6 mm flat with a 15 mm flute, a holder R16 from 45 to 80 mm over the tip.
fn tool() -> Cutter {
    Cutter::flat(&ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: 3.0,
        shank_len: 30.0,
        holder_radius: 16.0,
        holder_len: 35.0,
    })
}

/// The facets and the loose edges of an item.
type Solid = (Vec<Triangle>, Vec<([f64; 3], [f64; 3])>);

fn spec(items: Vec<Solid>) -> AvoidSpec {
    let items = items.into_iter().map(|(tris, edges)| AvoidItem { label: "W".into(), tris, edges }).collect();
    AvoidSpec { items, cutter: tool(), clearance: 1.0 }
}

fn quad(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> [Triangle; 2] {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    [Triangle::new(p(a), p(b), p(c)), Triangle::new(p(a), p(c), p(d))]
}

/// A long wedge along Y: an upright wall at X `x0`, and a face that leaves
/// X `x0 + w` at Z 0 with `slope` mm of X for each mm down; Z -20 to 5.
fn wedge(x0: f64, w: f64, slope: f64) -> Vec<Triangle> {
    let (top, foot) = (x0 + w - 5.0 * slope, x0 + w + 20.0 * slope);
    let (y, z0, z1) = (100.0, -20.0, 5.0);
    [
        quad([x0, -y, z0], [x0, -y, z1], [x0, y, z1], [x0, y, z0]),
        quad([top, -y, z1], [foot, -y, z0], [foot, y, z0], [top, y, z1]),
        quad([x0, -y, z1], [top, -y, z1], [top, y, z1], [x0, y, z1]),
    ]
    .concat()
}

/// A plate from `lo` to `hi`: its bottom and its top.
fn plate(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let at = |z: f64| quad([lo[0], lo[1], z], [hi[0], lo[1], z], [hi[0], hi[1], z], [lo[0], hi[1], z]);
    [at(lo[2]), at(hi[2])].concat()
}

fn line(a: [f64; 2], b: [f64; 2], z: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a[0], a[1], z), Point3::new(b[0], b[1], z), Some(1.0))
}

/// The least gap of the lines to each item of `s`.
fn least(s: &AvoidSpec, lines: &[Move]) -> Vec<f64> {
    let cuts: Vec<Cut> = lines.iter().map(Cut::line).collect();
    Items::of(s).least(&cuts).expect("the gaps are read")
}

#[track_caller]
fn reads(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 3e-6, "the gaps are {got:?}, not {want:?}");
    }
}

#[test]
fn the_gap_is_the_true_one_beside_a_wall_and_beside_a_slope() {
    // Beside the wall: the X distance less the radius. Beside the slope: the
    // tool's bottom edge, `d` from the face in X, is `d / hypot(1, slope)` from it.
    for slope in [0.25, 1.0, 2.0] {
        let s = spec(vec![(wedge(0.0, 20.0, slope), vec![])]);
        for d in [0.4, 1.7, 6.0] {
            reads(&least(&s, &[line([-3.0 - d, -5.0], [-3.0 - d, 5.0], 0.0)]), &[d]);
            reads(&least(&s, &[line([23.0 + d, -5.0], [23.0 + d, 5.0], 0.0)]), &[d / 1f64.hypot(slope)]);
        }
    }
}

#[test]
fn an_item_under_the_cut_and_one_over_the_holder_have_their_gap() {
    // Neither has a keep-out at Z 0 when it is more than the clearance away. The
    // holder starts at Z 45 and ends at Z 80; the cut goes along Y at X 0.
    for d in [0.5, 1.7, 4.0] {
        let under = plate([-1.0, -50.0, -9.0], [30.0, 50.0, -d]);
        let beside = plate([3.0 + 2.0, -50.0, -9.0], [30.0, 50.0, -d]);
        let over = plate([-30.0, -50.0, 80.0 + d], [30.0, 50.0, 99.0]);
        let step = plate([16.0 + 2.0, -50.0, 80.0 + d], [30.0, 50.0, 99.0]);
        let s = spec([under, beside, over, step].map(|t| (t, vec![])).to_vec());
        let cut = [line([0.0, -5.0], [0.0, 5.0], 0.0), line([-9.0, -5.0], [-9.0, 5.0], 0.0)];
        reads(&least(&s, &cut), &[d, d.hypot(2.0), d, d.hypot(2.0)]);
    }
}

/// A number from 0 to 1 from the state `s`.
fn rnd(s: &mut u64) -> f64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    (*s >> 11) as f64 / (1u64 << 53) as f64
}

/// A cone or a stump with 12 sides, and one loose edge, near the cut.
fn random_item(s: &mut u64) -> Solid {
    let mut f = |lo: f64, hi: f64| lo + (hi - lo) * rnd(s);
    let (x, y, z0) = (f(-40.0, 40.0), f(8.0, 40.0), f(-30.0, 70.0));
    let (h, r0, r1) = (f(1.0, 40.0), f(1.0, 9.0), f(0.0, 9.0));
    let at = |k: usize, r: f64, z: f64| {
        let a = k as f64 * std::f64::consts::TAU / 12.0;
        [x + r * a.cos(), y + r * a.sin(), z]
    };
    let side = (0..12).flat_map(|k| quad(at(k, r0, z0), at(k + 1, r0, z0), at(k + 1, r1, z0 + h), at(k, r1, z0 + h))).collect();
    (side, vec![([x, y, z0], [f(-40.0, 40.0), f(20.0, 40.0), f(-30.0, 90.0)])])
}

/// The gap of the whole item to one line by a plain bisection.
fn plain(s: &AvoidSpec, k: usize, l: &Move) -> f64 {
    let path = Toolpath::new(vec![*l]);
    let hit = |c: f64| !AvoidSpec { items: vec![s.items[k].clone()], cutter: s.cutter, clearance: c }.hits_named(&path, 0.0).expect("a verdict").is_empty();
    let (mut lo, mut hi) = (0.0, 200.0);
    assert!(hit(hi));
    while hi - lo > 1e-7 {
        let c = 0.5 * (lo + hi);
        if hit(c) { hi = c } else { lo = c }
    }
    hi
}

#[test]
fn the_search_reads_what_a_plain_bisection_on_the_whole_item_reads() {
    let mut s = 0x9e37_79b9_7f4a_7c15;
    for round in 0..6 {
        let spec = spec((0..3).map(|_| random_item(&mut s)).collect());
        let mut at = [-30.0, -9.0 * rnd(&mut s)];
        let lines: Vec<Move> = (0..5)
            .map(|_| {
                let to = [at[0] + 15.0 * rnd(&mut s), 8.0 * rnd(&mut s) - 4.0];
                line(std::mem::replace(&mut at, to), to, 0.0)
            })
            .collect();
        let got = least(&spec, &lines);
        let items = Items::of(&spec);
        for (k, (it, g)) in items.items.iter().zip(&got).enumerate() {
            let want = lines.iter().map(|l| plain(&spec, k, l)).fold(f64::INFINITY, f64::min);
            assert!((g - want).abs() < 3e-6, "round {round}: item {k} has the gap {want}, read {g}");
            for l in lines.iter().map(Cut::line) {
                let gap = plain(&spec, k, &l.mv);
                assert!(items.far(&l, &it.all) <= gap + 1e-6, "round {round}: the box bound is no more than the gap {gap}");
                for part in &it.parts {
                    assert!(items.at_most(&l, part) >= gap - 1e-6, "round {round}: a point of the item is not nearer than its gap {gap}");
                }
            }
        }
    }
}

/// An arc of R60 along Y whose middle is `d` from the wall at X `x0`, and the
/// chord below it.
fn bowed(x0: f64, d: f64) -> (Move, Move) {
    let c = Point3::new(x0 - 3.0 - d - 60.0, 0.0, 0.0);
    let (dx, dy) = (60.0 * 0.03f64.cos(), 60.0 * 0.03f64.sin());
    let mut b = crate::cl::PathBuilder::new(Point3::new(c.x + dx, -dy, 0.0));
    b.push_arc(MoveKind::Feed, Point3::new(c.x + dx, dy, 0.0), Some(1.0), crate::geo2d::Point2::new(c.x, 0.0), true);
    (b.moves()[0], line([c.x + dx, -dy], [c.x + dx, dy], 0.0))
}

#[test]
fn an_arc_is_kept_up_to_the_gap_of_the_lines_to_each_item() {
    // Two items, 60 mm apart, each with a line along its wall at 1.5 mm. An arc
    // may not come nearer than that to either one. The verifier reads an arc as
    // chords and adds their sag, so an arc needs that much more.
    let s = spec(vec![(wedge(0.0, 20.0, 0.5), vec![]), (wedge(60.0, 20.0, 0.5), vec![])]);
    let items = Items::of(&s);
    let gaps = least(&s, &[0.0, 60.0].map(|x0| line([x0 - 4.5, -5.0], [x0 - 4.5, 5.0], 0.0)));
    reads(&gaps, &[1.5, 1.5]);
    for x0 in [0.0, 60.0] {
        for (d, want) in [(1.506, true), (1.499, false)] {
            let (arc, chord) = bowed(x0, d);
            assert!(arc.arc.is_some());
            let cut = Cut::arc(&arc, &[Cut::line(&chord)], 0.03);
            assert_eq!(items.keeps(&cut, &gaps), Some(want), "the arc at {d} from the wall at X {x0}");
        }
    }
}

#[test]
fn the_bound_of_a_facet_is_its_gap_beside_a_flat_tool() {
    // The parts of this tool are cylinders, so the bound is the gap itself. It may
    // never be more: a facet that it shows to be far enough is not asked.
    let mut s = 0x2545_f491_4f6c_dd1d;
    let mut tight = 0;
    for round in 0..12 {
        let spec = spec(vec![random_item(&mut s)]);
        let items = Items::of(&spec);
        let from = [40.0 * rnd(&mut s) - 30.0, 8.0 * rnd(&mut s) - 4.0];
        let to = [from[0] + 15.0 * rnd(&mut s), 8.0 * rnd(&mut s) - 4.0];
        let l = line(from, to, 0.0);
        for (k, part) in items.items[0].parts.iter().enumerate() {
            let one = match spec.items[0].tris.get(k) {
                Some(&t) => AvoidItem { label: "P".into(), tris: vec![t], edges: vec![] },
                None => AvoidItem { tris: vec![], ..spec.items[0].clone() },
            };
            let gap = plain(&AvoidSpec { items: vec![one], ..spec.clone() }, 0, &l);
            let bound = items.apart(&Cut::line(&l), part);
            assert!(bound <= gap + 1e-6, "round {round}, part {k}: the bound {bound} is more than the gap {gap}");
            tight += usize::from(bound > gap - 1e-3);
        }
    }
    assert!(tight >= 270, "the bound is the gap for {tight} of 300 parts");
}

#[test]
fn an_arc_reaches_each_facet_that_the_verifier_hits() {
    // The verifier adds the sag of its chords to the clearance of an arc. A facet in
    // that margin is a hit, so it must be asked.
    let mut s = 0x9e37_79b9_7f4a_7c15;
    let mut seen = [0, 0];
    for _ in 0..30 {
        let spec = spec(vec![random_item(&mut s)]);
        let items = Items::of(&spec);
        let (arc, chord) = bowed(4.0 * rnd(&mut s), 2.0);
        let cut = Cut::arc(&arc, &[Cut::line(&chord)], 0.03);
        for (part, &t) in items.items[0].parts.iter().zip(&spec.items[0].tris) {
            let one = AvoidSpec { items: vec![AvoidItem { label: "P".into(), tris: vec![t], edges: vec![] }], ..spec.clone() };
            for c in [plain(&one, 0, &arc), 0.5 + 60.0 * rnd(&mut s)] {
                let ask = AvoidSpec { clearance: c, ..one.clone() }.hits_named(&Toolpath::new(vec![arc]), 0.0);
                let hit = !ask.expect("a verdict").is_empty();
                seen[usize::from(hit)] += 1;
                assert!(!hit || items.far(&cut, &part.all) > c || items.reaches(&cut, part, c), "the hit at {c} is asked");
            }
        }
    }
    assert!(seen[0] > 200 && seen[1] > 200, "misses and hits: {seen:?}");
}

#[test]
fn the_lines_beside_an_item_are_the_ones_within_the_margin_of_its_gap() {
    let s = spec(vec![(wedge(0.0, 20.0, 0.5), vec![])]);
    let lines = [1.5, 1.509, 1.511, 7.0].map(|d| Cut::line(&line([-3.0 - d, -5.0], [-3.0 - d, 5.0], 0.0)));
    assert_eq!(Items::of(&s).near(&lines, &[1.5], 0.01), Some(vec![true, true, false, false]));
}

#[test]
fn the_box_of_an_arc_holds_its_bow() {
    let (arc, chord) = bowed(0.0, 2.0);
    let cut = Cut::arc(&arc, &[Cut::line(&chord)], 0.03);
    assert!(cut.hi[0] >= -5.0 && Cut::line(&arc).hi[0] < -5.02, "the arc bows to X -5: {:?}", cut.hi);
}
