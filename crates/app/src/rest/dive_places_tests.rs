//! #8921: tests of the cuts of a carried setup, on our own blocks: the proof of `verify::acquit_dives_by_proof` with the moves of
//! [`PriorPlan::at_the_carried_place`] and no grid, against a slow plain reading of the metal column by column.

use super::*;
use crate::cl::{ArcMove, MoveKind, Toolpath};
use crate::geometry::{Triangle, cube};
use crate::operation::OpType;
use crate::stock_sim::{Body, CarriedStock, Dexel, carry::Held};
use crate::verify::{DiveProof, RawMetal, VerifyContext, Warning, acquit_dives_by_proof};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(500.0))
}

fn cut(radius: f64, ball: bool, moves: Vec<Move>) -> Ahead {
    Ahead {
        name: "Ahead".into(), kind: OpType::Slot, path: 1, radius, lift: 0.0, ball, cone: None, drill: false, flat_bottom: false,
        corner: None, tip: None, nose: None, band: 0.0, leave: 0.0, cut: true, step: true, suppressed: false, moves, setup: None,
    }
}

/// The plan of `first` in the first setup, and of each next setup with the turn into it.
fn plan(first: Vec<Ahead>, carried: Vec<(CarryTurn, Vec<Ahead>)>) -> PriorPlan {
    let grid = Dexel::block(-50.0, -20.0, 50.0, 20.0, 30.0, 5.0).expect("block");
    PriorPlan {
        source: Source::Batch(Box::new(Held::Carried(CarriedStock::Column(Body::on_floor(grid, 0.0))))), upright: None, ahead: first, carried, box_xy: None,
        entry_top: Some(30.0), carried_grid: None, over: None, past: None, copies: Vec::new(), kept: Vec::new(), plate: None, top: None, in_folder: false,
    }
}

/// A turn by `deg` about Z, upside down about X before it where `flip` says so, and a shift.
#[derive(Clone, Copy)]
struct Turn {
    deg: f64,
    flip: bool,
    shift: [f64; 3],
}

impl Turn {
    fn matrix(self) -> CarryTurn {
        let (s, c) = self.deg.to_radians().sin_cos();
        let k = if self.flip { -1.0 } else { 1.0 };
        CarryTurn::from_matrix([[c, -s * k, 0.0], [s, c * k, 0.0], [0.0, 0.0, k]], self.shift).expect("a rigid turn")
    }

    /// The same turn in polar form: the reference does not use the code under test.
    fn go(self, q: [f64; 3]) -> [f64; 3] {
        let k = if self.flip { -1.0 } else { 1.0 };
        let (r, a) = (q[0].hypot(q[1]), (k * q[1]).atan2(q[0]) + self.deg.to_radians());
        [r * a.cos() + self.shift[0], r * a.sin() + self.shift[1], k * q[2] + self.shift[2]]
    }

    fn back(self, q: [f64; 3]) -> [f64; 3] {
        let k = if self.flip { -1.0 } else { 1.0 };
        let (x, y) = (q[0] - self.shift[0], q[1] - self.shift[1]);
        let (r, a) = (x.hypot(y), y.atan2(x) - self.deg.to_radians());
        [r * a.cos(), k * r * a.sin(), k * (q[2] - self.shift[2])]
    }
}

/// The block of 100 x 40 x 30 on Z0, uncut, after `turns`.
fn block(turns: &[Turn]) -> Vec<Triangle> {
    let to = |q: Point3| turns.iter().fold(q, |q, t| t.matrix().apply(q));
    cube(p(-50.0, -20.0, 0.0), p(50.0, 20.0, 30.0)).facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect()
}

/// Is a rapid of a mill of radius `r` down to `tip` held? No answer of the plan holds it.
fn held(plan: &PriorPlan, solids: &[Triangle], r: f64, tip: Point3) -> bool {
    let raw = RawMetal::of(&VerifyContext { stock_facets: Some(solids), ..VerifyContext::default() }, None);
    let path = Toolpath::new(vec![Move::new(MoveKind::Rapid, p(tip.x, tip.y, 200.0), tip, None)]);
    let mut warns = vec![Warning::RapidInStock { at: 0 }];
    let read = |places: &[Place<'_>]| acquit_dives_by_proof(&path, &DiveProof { raw: &raw, prior: None, places, own: None, radii: (r, r - 0.01), z_tol: 1e-6 }, &mut warns);
    let _ = plan.at_the_carried_place(read);
    !warns.is_empty()
}

/// A place of a cutter in the frame of the rapid, and whether it cut from above there.
struct At {
    q: [f64; 3],
    r: f64,
    ball: bool,
    above: bool,
}

/// Every cutter place of `ops`, 0.05 mm apart, seen through `turns`.
fn places(ops: &[Ahead], turns: &[Turn]) -> Vec<At> {
    let above = turns.iter().filter(|t| t.flip).count() % 2 == 0;
    let mut out = Vec::new();
    for a in ops {
        for m in &a.moves {
            let (from, to) = (m.from, m.to);
            let point: Box<dyn Fn(f64) -> [f64; 3]> = match m.arc {
                None => Box::new(move |f| [from.x + f * (to.x - from.x), from.y + f * (to.y - from.y), from.z + f * (to.z - from.z)]),
                Some(arc) => Box::new(move |f| arc.point_at(from, to, f).map_or([from.x, from.y, from.z], |q| [q.x, q.y, q.z])),
            };
            let long = m.arc.map_or((to.x - from.x).hypot(to.y - from.y).max((to.z - from.z).abs()), |arc| { let (r, s) = arc.radius_sweep(from, to); r * s });
            let n = (long / 0.05).ceil().max(1.0) as usize;
            out.extend((0..=n).map(|i| At { q: turns.iter().fold(point(i as f64 / n as f64), |q, t| t.go(q)), r: a.radius, ball: a.ball, above }));
        }
    }
    out
}

/// How much the reference grows each cutter and lifts each floor it asks for: more than the gaps between its places.
const NEAR: f64 = 4e-4;
const LOW: f64 = 0.01;

/// Does metal stand over `tip` anywhere in the disc of radius `d` about it? Read point by point.
fn metal(turns: &[Turn], all: &[At], d: f64, tip: Point3) -> bool {
    let near: Vec<&At> = all.iter().filter(|a| (a.q[0] - tip.x).hypot(a.q[1] - tip.y) < d + a.r + 1.0).collect();
    let solid = |x: f64, y: f64| {
        let ends = [0.0, 30.0].map(|z| turns.iter().fold([0.0, 0.0, z], |q, t| t.go(q))[2]);
        let q = turns.iter().rev().fold([x, y, 0.0], |q, t| t.back(q));
        if q[0].abs() >= 50.0 || q[1].abs() >= 20.0 {
            return false;
        }
        let (mut lo, mut hi) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        for a in &near {
            let (far, r) = ((a.q[0] - x).hypot(a.q[1] - y), a.r + NEAR);
            if far <= r {
                let lift = if a.ball { r - (r * r - far * far).sqrt() } else { 0.0 };
                if a.above { hi = hi.min(a.q[2] + lift) } else { lo = lo.max(a.q[2] - lift) }
            }
        }
        hi > lo.max(tip.z) + LOW
    };
    let rings = [1.0, 0.9999, 0.998, 0.99, 0.95, 0.85, 0.7, 0.5, 0.25, 0.0];
    rings.iter().any(|f| (0..240).any(|k| {
        let a = f64::from(k) * std::f64::consts::TAU / 240.0;
        solid(tip.x + f * d * a.cos(), tip.y + f * d * a.sin())
    }))
}

struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn of(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.unit() * (hi - lo)
    }

    fn cuts(&mut self) -> Vec<Ahead> {
        let n = 1 + (self.unit() * 3.0) as usize;
        (0..n).map(|_| {
            let (z, ball) = (self.of(3.0, 28.0), self.unit() < 0.3);
            let a = p(self.of(-55.0, 40.0), self.of(-20.0, 20.0), z);
            let moves = match (self.unit() * 4.0) as u32 {
                0 => vec![feed(a, p(a.x + self.of(5.0, 60.0), a.y, z))],
                1 => vec![feed(a, p(self.of(-55.0, 55.0), self.of(-20.0, 20.0), self.of(3.0, 28.0)))],
                2 => {
                    let o = Point2::new(a.x + self.of(-12.0, 12.0), a.y + self.of(-12.0, 12.0));
                    let (r, w) = ((a.x - o.x).hypot(a.y - o.y), self.of(0.0, 6.0));
                    let b = p(o.x + r * w.cos(), o.y + r * w.sin(), z);
                    vec![Move { arc: Some(ArcMove::xy(o, self.unit() < 0.5)), ..feed(a, b) }]
                }
                _ => vec![feed(p(a.x, a.y, 40.0), a)],
            };
            cut(self.of(3.0, 9.0), ball, moves)
        }).collect()
    }
}

/// Random cuts in each setup, turns and rapids. A rapid that the plain reading finds in metal is never cleared, and nearly
/// each one with 0.05 mm of air round it is.
#[test]
fn no_rapid_that_a_plain_reading_finds_in_metal_is_cleared() {
    let mut dice = Dice(0x8921_9916_0001);
    let (mut hits, mut clear, mut cleared, mut over_cuts) = (0, 0, 0, 0);
    for round in 0..160 {
        let n = 1 + round % 2;
        let turns: Vec<Turn> = (0..n).map(|i| Turn {
            deg: [30.0, -47.0, 90.0, 0.0, dice.of(-180.0, 180.0)][(dice.unit() * 5.0) as usize],
            flip: (round / 2 + i) % 3 == 0,
            shift: [dice.of(-30.0, 30.0), dice.of(-30.0, 30.0), dice.of(-5.0, 5.0)],
        }).collect();
        let ops: Vec<Vec<Ahead>> = (0..=n).map(|_| dice.cuts()).collect();
        let all: Vec<At> = ops.iter().enumerate().flat_map(|(i, ops)| places(ops, &turns[i..])).collect();
        let solids = block(&turns);
        let mut ops = ops.into_iter();
        let plan = plan(ops.next().unwrap_or_default(), turns.iter().map(Turn::clone).map(Turn::matrix).zip(ops).collect());
        for k in 0..12 {
            // At a side or a corner of the block, or at a cut.
            let from = if k % 2 == 0 {
                let on = [[dice.of(-52.0, 52.0), 20.0, 0.0], [50.0, dice.of(-22.0, 22.0), 0.0], [-50.0, -20.0, 0.0]][k / 2 % 3];
                turns.iter().fold(on, |q, t| t.go(q))
            } else {
                all[(dice.unit() * all.len() as f64) as usize].q
            };
            let r = dice.of(1.0, 6.0);
            let (a, far) = (dice.of(0.0, std::f64::consts::TAU), dice.of(0.0, r + 1.0));
            let tip = p(from[0] + far * a.cos(), from[1] + far * a.sin(), dice.of(2.0, 29.0));
            let held = held(&plan, &solids, r, tip);
            if metal(&turns, &all, r - 0.01, tip) {
                hits += 1;
                assert!(held, "round {round}: a mill of {r} mm at {tip:?} goes into metal and is cleared");
            } else if !metal(&turns, &all, r + 0.05, p(tip.x, tip.y, tip.z - 0.05)) {
                clear += 1;
                cleared += usize::from(!held);
                over_cuts += usize::from(!held && metal(&turns, &[], r, tip));
            }
        }
    }
    println!("in metal {hits}, clear {clear}, of these cleared {cleared}, {over_cuts} of them only by the cuts");
    assert!(hits > 500 && clear > 300, "{hits} in metal, {clear} clear");
    assert!(cleared * 100 >= clear * 90, "{cleared} of {clear}");
    assert!(over_cuts > 40, "{over_cuts}");
}

/// The wall of a channel of the first setup, 0.05 mm at each side of it, at some turns. The tool of 6 mm, the channel of 10 mm.
#[test]
fn the_wall_of_a_channel_of_an_earlier_setup_stands_where_the_turn_puts_it() {
    for deg in [0.0, 30.0, -47.0, 90.0, 180.0, 17.3] {
        let turns = [Turn { deg, flip: false, shift: [4.0, -7.0, 1.0] }];
        let channel = || vec![cut(5.0, false, vec![feed(p(-30.0, 0.0, 12.0), p(30.0, 0.0, 12.0))])];
        let plan = plan(channel(), vec![(turns[0].matrix(), Vec::new())]);
        let at = |x: f64, y: f64, z: f64| { let q = turns[0].go([x, y, z]); p(q[0], q[1], q[2]) };
        for (y, z, stands) in [(1.95, 12.0, false), (-1.95, 12.0, false), (2.05, 12.0, true), (-2.05, 12.0, true), (0.0, 11.95, true)] {
            assert_eq!(held(&plan, &block(&turns), 3.0, at(3.0, y, z)), stands, "{deg} degrees, Y{y} Z{z}");
        }
    }
}

/// A slot 4 mm deep, seen from below: it is a hollow in the underside, and 26 mm of metal stand over it.
#[test]
fn a_cut_from_below_or_from_the_side_opens_nothing() {
    let slot = || vec![cut(8.0, false, vec![feed(p(-30.0, 0.0, 26.0), p(30.0, 0.0, 26.0))])];
    let over = Turn { deg: 30.0, flip: true, shift: [0.0, 0.0, 30.0] };
    assert!(held(&plan(slot(), vec![(over.matrix(), Vec::new())]), &block(&[over]), 3.0, p(0.0, 0.0, 12.0)));
    // Back again: the slot is open to the top.
    let twice = [over, Turn { deg: -20.0, ..over }];
    let plan_back = plan(slot(), vec![(twice[0].matrix(), Vec::new()), (twice[1].matrix(), Vec::new())]);
    assert!(!held(&plan_back, &block(&twice), 3.0, p(0.0, 0.0, 26.0)));
    assert!(held(&plan_back, &block(&twice), 3.0, p(0.0, 0.0, 25.9)));
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("a side turn");
    assert!(turned(&slot()[0], &[side]).is_none());
    // One thousandth of a degree is a lean.
    let (s, c) = 0.001_f64.to_radians().sin_cos();
    let lean = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]], [0.0; 3]).expect("a lean");
    assert!(turned(&slot()[0], &[lean]).is_none());
}

/// What the read cannot turn is left out: a leaning move, a rotary one, an arc in a vertical plane, and an arc that the noise of
/// the turn makes a full circle.
#[test]
fn a_move_that_the_turn_can_change_cuts_nothing() {
    let line = feed(p(-30.0, 0.0, 12.0), p(30.0, 0.0, 12.0));
    let arc = |plane| Some(ArcMove::in_plane(Point2::new(0.0, 0.0), true, plane));
    let sweep = |m: &Move| m.arc.map_or(0.0, |a| a.radius_sweep(m.from, m.to).1);
    let quarter = Move { arc: arc(crate::cl::ArcPlane::Xy), ..feed(p(10.0, 0.0, 12.0), p(0.0, 10.0, 12.0)) };
    // The ends are at one angle: no sweep.
    let speck = |ccw| Move { arc: Some(ArcMove::xy(Point2::new(0.0, 0.0), ccw)), ..feed(p(10.0, 0.0, 12.0), p(10.0 + 4e-15, 0.0, 12.0)) };
    assert_eq!((sweep(&speck(true)), sweep(&speck(false))), (0.0, 0.0));
    let kept = |m: Move, deg: f64| turned(&cut(3.0, false, vec![m]), &[Turn { deg, flip: false, shift: [31.7, 12.9, 0.0] }.matrix()]).expect("upright").moves;
    for deg in 0..360 {
        let deg = f64::from(deg) + 0.37;
        assert_eq!((kept(line, deg).len(), kept(quarter, deg).len()), (1, 1));
        for m in [Move { axis: Some([0.6, 0.0, 0.8]), ..line }, Move { rotary: Some(10.0), ..line }, Move { arc: arc(crate::cl::ArcPlane::Xz), ..line }] {
            assert!(kept(m, deg).is_empty());
        }
        for m in [true, false].into_iter().flat_map(|ccw| kept(speck(ccw), deg)) {
            assert!(sweep(&m) < 1e-5, "{deg} degrees: {m:?}");
        }
    }
}

/// A slot whose feed comes out of a lean, in the setup before and in the setup itself. It turns on the way, so it opens nothing;
/// the same feed after an upright rapid does.
#[test]
fn a_feed_out_of_a_lean_opens_nothing() {
    let turn = Turn { deg: 30.0, flip: false, shift: [4.0, -7.0, 1.0] };
    let line = feed(p(-30.0, 0.0, 12.0), p(30.0, 0.0, 12.0));
    let to = |axis| Move { axis, ..Move::new(MoveKind::Rapid, p(-30.0, 0.0, 50.0), p(-30.0, 0.0, 50.0), None) };
    let up = Some([0.0, 0.0, 1.0]);
    let slot = |start, axis| vec![cut(5.0, false, vec![to(start), Move { axis, ..line }])];
    for (start, axis, stands) in [(Some([1.0, 0.0, 0.0]), up, true), (Some([1.0, 0.0, 0.0]), None, true), (up, None, false), (None, up, false)] {
        let before = plan(slot(start, axis), vec![(turn.matrix(), Vec::new())]);
        let q = turn.go([3.0, 0.0, 12.0]);
        assert_eq!(held(&before, &block(&[turn]), 3.0, p(q[0], q[1], q[2])), stands, "before: {start:?}, {axis:?}");
        let own = plan(Vec::new(), vec![(turn.matrix(), slot(start, axis))]);
        assert_eq!(held(&own, &block(&[turn]), 3.0, p(3.0, 0.0, 12.0)), stands, "own: {start:?}, {axis:?}");
    }
}

/// A plan with no turn, and one whose copies see other cuts, give no read: the caller keeps its finding.
#[test]
fn a_plan_of_one_setup_or_of_a_folder_gives_no_read() {
    let turn = || vec![(Turn { deg: 30.0, flip: false, shift: [0.0; 3] }.matrix(), Vec::new())];
    assert!(plan(Vec::new(), Vec::new()).at_the_carried_place(|_| ()).is_none());
    assert!(plan(Vec::new(), turn()).at_the_carried_place(|_| ()).is_some());
    assert!(PriorPlan { in_folder: true, ..plan(Vec::new(), turn()) }.at_the_carried_place(|_| ()).is_none());
    assert!(PriorPlan { copies: vec![plan(Vec::new(), turn())], ..plan(Vec::new(), turn()) }.at_the_carried_place(|_| ()).is_none());
}
