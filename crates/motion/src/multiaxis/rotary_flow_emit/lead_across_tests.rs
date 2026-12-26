//! #8079 (the pre-review's SF1, SF2 and SF3): the move across the plunge
//! cylinder that a tangent arc or tangent line takes to stand over its
//! own start, at the emitter's own planner.
//!
//! A pass that turns about the X axis at R 9 (a ring), the hop at R 14,
//! a 2 mm ball, a 3 mm tangent line. The lead's start stands 3 mm back
//! along the ring's tangent, so the tool moves across the cylinder by
//! about 12 degrees before it comes down.
//!
//! - Every point across stands ON the hop cylinder, never over it (issue
//!   rule 2), and the plunge comes down along the join's radial.
//! - A plate just outside the hop cylinder, over the middle of the move
//!   across, stands farther than the ball from the index's landing, the
//!   plunge, the lead and a straight move from the landing to the lead's
//!   start - only the move across comes within a ball of it. As part,
//!   the swept-ball proof refuses the lead; as a "Do not touch" item, the
//!   keep-out does. Without it the same lead is written.
//! - The lead-out's rise and move back across (round 2's SF1): a plate
//!   over the middle of the move back is refused the same two ways.
//! - The tool column under the move across (round 2's SF2): from the
//!   program's opening the tool moves across the clearance cylinder, over
//!   the hop. A plate under that move, off its side, stands outside the
//!   ball but inside the flute: the column refuses the lead. That plate
//!   alone does not tell the whole read from one that leaves the move
//!   across out of the column (the pre-review's M9): the lead's own
//!   column covers the same sheet there.
//! - The column OVER the move across (round 3's S2): a plate 3.5 mm over
//!   the clearance on the radial of the last point across stands in the
//!   tool's shank as it moves across. The whole read refuses the lead;
//!   M9's read, a straight step from the top to the lead's start, reaches
//!   only `hop - R_start + r` over that step and writes it.
//! - Each move of a lead-out from its join is read by the floor (round
//!   3's S1, the mirror of the lead-in's pin below).

use crate::geometry::{Point3, Triangle};
use crate::multiaxis::RotaryLead;
use crate::tools::ToolGeom;
use crate::verify::{AvoidItem, AvoidSpec, Cutter};

use super::super::super::axis::Axis;
use super::super::super::rotary_flow_unwrap::basis;
use super::super::super::rotary_keepout::Keepout;
use super::super::super::rotary_lead::Body;
use super::super::super::tilt::AxisControl;
use super::super::Emitter;
use super::column_tests::stub;
use super::{LeadPlan, LeadRead, Rise};

const HOP: f64 = 14.0;
const R: f64 = 1.0;
const LINE: RotaryLead = RotaryLead::TangentLine { length: 3.0 };

fn axis() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) }
}

fn ring() -> Vec<Point3> {
    (0..8).map(|k| f64::from(k) * 0.05).map(|th| Point3::new(0.0, 9.0 * th.cos(), 9.0 * th.sin())).collect()
}

fn rho(q: Point3) -> f64 {
    q.y.hypot(q.z)
}

fn boxes(f: &[Triangle]) -> Vec<[f64; 6]> {
    f.iter()
        .map(|t| {
            let (xs, ys, zs) = ([t.a.x, t.b.x, t.c.x], [t.a.y, t.b.y, t.c.y], [t.a.z, t.b.z, t.c.z]);
            let lo = |v: [f64; 3]| v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = |v: [f64; 3]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            [lo(xs), lo(ys), lo(zs), hi(xs), hi(ys), hi(zs)]
        })
        .collect()
}

/// A 0.2 mm square plate about `c`, square to the radial there.
fn plate(c: Point3) -> Vec<Triangle> {
    let n = Point3::new(0.0, c.y / rho(c), c.z / rho(c));
    let u = Point3::new(0.0, -n.z, n.y);
    let at = |s: f64, t: f64| Point3::new(c.x + t * 0.1, c.y + s * 0.1 * u.y, c.z + s * 0.1 * u.z);
    vec![Triangle::new(at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0)), Triangle::new(at(-1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0))]
}

/// The lead-in onto the ring from the hop, read against `model` (the
/// swept ball only) and the keep-out `keep`.
fn plan_in(model: &[Triangle], keep: Option<&Keepout>) -> Result<LeadPlan, String> {
    let ax = axis();
    let b = basis(&ax).map_err(|e| e.to_string())?;
    let c = AxisControl::default();
    let bx = boxes(model);
    let read = LeadRead { lead: LINE, hop: HOP, model: (model, &bx), tol: 0.01, column: None, reach: None, off: None };
    let mut e = Emitter::new(&ax, &b, &c, R, HOP, 500.0, 200.0).named("Rotary Guided").keeping(keep);
    let pass = ring();
    e.aim(&pass).map_err(|e| e.to_string())?;
    e.plan_in(read, &pass, HOP)
}

/// The plate over the middle of the move across, 0.5 mm outside the hop.
fn over_the_move_across() -> Vec<Triangle> {
    let plan = plan_in(&[], None).expect("the lead stands with no part");
    let mid = plan.across[plan.across.len() / 2];
    plate(Point3::new(mid.x, mid.y * (HOP + 0.5) / rho(mid), mid.z * (HOP + 0.5) / rho(mid)))
}

#[test]
fn the_move_across_rides_the_hop_cylinder_and_the_plunge_comes_down_the_join_radial() {
    let plan = plan_in(&[], None).expect("the lead stands");
    assert!(plan.across.len() > 2, "the move across is chorded on the cylinder: {:?}", plan.across);
    for q in &plan.across {
        assert!(rho(*q) <= HOP + 1e-9 && rho(*q) >= HOP - 0.01, "R {} is not on the hop cylinder", rho(*q));
    }
    let (up, start) = (*plan.across.last().unwrap(), plan.pts[0]);
    assert!((up.z - start.z).abs() < 1e-9 && up.y > start.y, "the plunge runs along the join's radial (+Y): {up:?} -> {start:?}");
    assert!((start.z + 3.0).abs() < 0.01, "the line starts 3 mm back along the ring: {start:?}");
    // The lead-out mirrors it: it rises along the join's radial and runs
    // back across ON the cylinder; the retract's own move ends over the
    // pass end.
    let ax = axis();
    let b = basis(&ax).unwrap();
    let c = AxisControl::default();
    let read = LeadRead { lead: LINE, hop: HOP, model: (&[], &[]), tol: 0.01, column: None, reach: None, off: None };
    let mut e = Emitter::new(&ax, &b, &c, R, HOP, 500.0, 200.0);
    let pass = ring();
    let end = pass[pass.len() - 1];
    e.held = Some([0.0, end.y / 9.0, end.z / 9.0]);
    let out = e.plan_out(read, pass[pass.len() - 2], end, Rise::Hop(HOP)).expect("the lead-out stands");
    assert!(out.pts.len() > 3, "{:?}", out.pts);
    assert!(out.pts.iter().all(|q| rho(*q) <= HOP + 1e-9), "no lead-out point over the hop: {:?}", out.pts);
    assert!((rho(out.pts[1]) - HOP).abs() < 1e-9, "the rise ends on the hop cylinder");
}

#[test]
fn a_part_only_the_move_across_would_touch_is_proven_and_the_lead_is_not_written() {
    let model = over_the_move_across();
    let why = plan_in(&model, None).err().expect("the swept-ball proof reads the move across");
    assert!(why.contains("would gouge"), "{why}");
}

#[test]
fn a_do_not_touch_item_only_the_move_across_would_touch_keeps_the_plunge() {
    let tris = over_the_move_across();
    // A ball-short cutter: the keep-out reads the ball, not a column.
    let g = ToolGeom { radius: R, nose_radius: R, flute_len: 0.001, shank_radius: R, shank_len: 0.0, holder_radius: R, holder_len: 0.0 };
    let spec = AvoidSpec { items: vec![AvoidItem { label: "plate".into(), tris, edges: Vec::new() }], cutter: Cutter::flat(&g), clearance: 0.05 };
    let keep = Keepout::of(&spec, R, &|t| t.to_vec()).expect("an item is protected");
    let why = plan_in(&[], Some(&keep)).err().expect("the keep-out reads the move across");
    assert!(why.contains("'Do not touch'"), "{why}");
}

/// The lead-out off the ring onto the hop, read against `model` (the
/// swept ball only) and the keep-out `keep`.
fn plan_out(model: &[Triangle], keep: Option<&Keepout>) -> Result<LeadPlan, String> {
    let ax = axis();
    let b = basis(&ax).map_err(|e| e.to_string())?;
    let c = AxisControl::default();
    let bx = boxes(model);
    let read = LeadRead { lead: LINE, hop: HOP, model: (model, &bx), tol: 0.01, column: None, reach: None, off: None };
    let mut e = Emitter::new(&ax, &b, &c, R, HOP, 500.0, 200.0).named("Rotary Guided").keeping(keep);
    let pass = ring();
    let end = pass[pass.len() - 1];
    e.held = Some([0.0, end.y / 9.0, end.z / 9.0]);
    e.plan_out(read, pass[pass.len() - 2], end, Rise::Hop(HOP))
}

/// The plate over the middle of the lead-out's move back across, 0.5 mm
/// outside the hop.
fn over_the_move_back() -> Vec<Triangle> {
    let plan = plan_out(&[], None).expect("the lead-out stands with no part");
    let back: Vec<Point3> = plan.pts.iter().copied().filter(|q| rho(*q) > HOP - 0.02).collect();
    assert!(back.len() > 2, "the move back is chorded on the cylinder: {:?}", plan.pts);
    let mid = back[back.len() / 2];
    plate(Point3::new(mid.x, mid.y * (HOP + 0.5) / rho(mid), mid.z * (HOP + 0.5) / rho(mid)))
}

#[test]
fn a_part_or_a_do_not_touch_item_only_the_lead_out_s_move_back_would_touch_keeps_the_lift() {
    let model = over_the_move_back();
    let why = plan_out(&model, None).err().expect("the swept-ball proof reads the move back across");
    assert!(why.contains("would gouge"), "{why}");
    let g = ToolGeom { radius: R, nose_radius: R, flute_len: 0.001, shank_radius: R, shank_len: 0.0, holder_radius: R, holder_len: 0.0 };
    let spec = AvoidSpec { items: vec![AvoidItem { label: "plate".into(), tris: model, edges: Vec::new() }], cutter: Cutter::flat(&g), clearance: 0.05 };
    let keep = Keepout::of(&spec, R, &|t| t.to_vec()).expect("an item is protected");
    let why = plan_out(&[], Some(&keep)).err().expect("the keep-out reads the move back across");
    assert!(why.contains("'Do not touch'"), "{why}");
}

/// The clearance cylinder of the program's opening, over the hop.
const CLEAR: f64 = 24.0;
/// A 6 mm line: its move across the clearance spans about 14 degrees.
const LONG: RotaryLead = RotaryLead::TangentLine { length: 6.0 };

/// The program's opening lead-in onto the ring from the clearance,
/// read against `model` with the column of the short 2 mm ball tool
/// (`column_tests::stub`).
fn open_in(model: &[Triangle]) -> Result<LeadPlan, String> {
    let ax = axis();
    let b = basis(&ax).map_err(|e| e.to_string())?;
    let c = AxisControl::default();
    let bx = boxes(model);
    let read = LeadRead { lead: LONG, hop: HOP, model: (model, &bx), tol: 0.01, column: Some(Body::of(&stub())), reach: None, off: None };
    let mut e = Emitter::new(&ax, &b, &c, R, CLEAR, 500.0, 200.0);
    let pass = ring();
    e.aim(&pass).map_err(|e| e.to_string())?;
    e.plan_in(read, &pass, CLEAR)
}

#[test]
fn a_plate_under_the_move_across_off_its_side_is_read_by_the_tool_column() {
    let free = open_in(&[]).expect("the lead stands with no part");
    assert!(free.across.iter().all(|q| (rho(*q) - CLEAR).abs() < 0.02), "the move across rides the clearance: {:?}", free.across);
    // 0.85 mm under the move across, three quarters along it, and 0.85
    // mm off its side: 1.13 mm from the ball centre, in the flute's 1 mm
    // radius.
    let mid = free.across[free.across.len() * 3 / 4];
    let under = (CLEAR - 0.85) / rho(mid);
    let model = plate(Point3::new(mid.x + 0.85, mid.y * under, mid.z * under));
    let why = open_in(&model).err().expect("the tool column reads the plate");
    assert!(why.contains("a face overhangs the lead") && !why.contains("would gouge"), "the ball clears the plate; the column does not: {why}");
}

/// Round 2's blocker, read over each move: a pass whose first chord
/// climbs off R 9 at 0.1 rad. The 3 mm line back along it starts at R
/// 9.198, over the join, but passes R 8.955 on its way in, under it. The
/// floor reads the move's nearest point, so the lead is not written.
#[test]
fn a_tangent_line_whose_ends_stand_over_the_join_but_whose_middle_dips_under_it_is_refused() {
    let ax = axis();
    let b = basis(&ax).unwrap();
    let c = AxisControl::default();
    let read = LeadRead { lead: LINE, hop: HOP, model: (&[], &[]), tol: 0.01, column: None, reach: None, off: None };
    let mut e = Emitter::new(&ax, &b, &c, R, HOP, 500.0, 200.0);
    let t = Point3::new(0.0, 0.1_f64.sin(), 0.1_f64.cos());
    let pass: Vec<Point3> = (0..3).map(|k| Point3::new(0.0, 9.0 + 0.5 * f64::from(k) * t.y, 0.5 * f64::from(k) * t.z)).collect();
    e.aim(&pass).unwrap();
    let why = e.plan_in(read, &pass, HOP).err().expect("the line dips under its join");
    assert!(why.contains("the 3.000 mm tangent line lead dives to R 8.955 mm") && why.contains("at R 9.000 mm"), "{why}");
    let start = Point3::new(0.0, 9.0 - 3.0 * t.y, -3.0 * t.z);
    assert!(rho(start) > 9.19, "the line's start stands over the join: R {}", rho(start));
}

/// Round 3's S2: a plate 3.5 mm over the clearance on the radial of the
/// last point of the opening's move across, inside the shank. The ball
/// clears it; the tool column of the move across does not. A read that
/// left the move across out of the column (M9) would write this lead.
#[test]
fn a_plate_over_the_move_across_in_the_shank_is_read_by_the_column_of_the_move_across() {
    let free = open_in(&[]).expect("the lead stands with no part");
    let last = *free.across.last().expect("a move across");
    let over = (CLEAR + 3.5) / rho(last);
    let model = plate(Point3::new(last.x, last.y * over, last.z * over));
    let why = open_in(&model).err().expect("the column of the move across reads the plate");
    assert!(why.contains("a face overhangs the lead") && !why.contains("would gouge"), "the ball clears the plate; the column does not: {why}");
}

/// Round 3's S1, the mirror of the pin above on the lead-out: a pass
/// whose last chord dives toward the axis at 0.1 rad onto R 9. The 3 mm
/// line on along it ends at R 9.198, over the join, but passes R 8.955
/// on its way out. The floor reads the lead-out's first move, from the
/// join, so the lead is not written.
#[test]
fn a_tangent_line_out_whose_end_stands_over_the_join_but_whose_middle_dips_under_it_is_refused() {
    let ax = axis();
    let b = basis(&ax).unwrap();
    let c = AxisControl::default();
    let read = LeadRead { lead: LINE, hop: HOP, model: (&[], &[]), tol: 0.01, column: None, reach: None, off: None };
    let mut e = Emitter::new(&ax, &b, &c, R, HOP, 500.0, 200.0);
    let t = Point3::new(0.0, -0.1_f64.sin(), 0.1_f64.cos());
    let at = |k: f64| Point3::new(0.0, 9.0 + 0.5 * k * t.y, 0.5 * k * t.z);
    e.held = Some([0.0, 1.0, 0.0]);
    let why = e.plan_out(read, at(-1.0), at(0.0), Rise::Hop(HOP)).err().expect("the line dips under its join");
    assert!(why.contains("the 3.000 mm tangent line lead dives to R 8.955 mm") && why.contains("at R 9.000 mm"), "{why}");
    let end = Point3::new(0.0, 9.0 + 3.0 * t.y, 3.0 * t.z);
    assert!(rho(end) > 9.19, "the line's end stands over the join: R {}", rho(end));
}

/// Round 7: a leaned lead-in's body is read against a strict end as a
/// lead-out's is. A straight pass from X 3 at R 9: the 3 mm line starts on
/// the end at X 0, its R 1 body 1 mm past it. Leaned, that is written only
/// where the program with the lead off reaches as far; upright it is not read.
#[test]
fn a_leaned_lead_in_s_body_past_a_strict_end_is_held_to_lead_off_s_reach() {
    use super::super::super::rotary_lead::reach::Reach;
    let ax = axis();
    let b = basis(&ax).unwrap();
    let pass: Vec<Point3> = (0..8).map(|k| Point3::new(3.0 + f64::from(k), 0.0, 9.0)).collect();
    let plan = |lean: f64, off: (f64, f64)| {
        let c = AxisControl { lead_deg: lean, ..AxisControl::default() };
        let read = LeadRead { lead: LINE, hop: HOP, model: (&[], &[]), tol: 0.01, column: None, reach: Some(Reach::model((0.0, 40.0))), off: Some(off) };
        let mut e = Emitter::new(&ax, &b, &c, R, HOP, 500.0, 200.0);
        e.aim(&pass).map_err(|e| e.to_string())?;
        e.plan_in(read, &pass, HOP).map(|_| ())
    };
    let why = plan(10.0, (2.0, 11.0)).unwrap_err();
    assert!(why.contains("tool body reaches 1.000 mm past") && why.contains("farther than lead-off's body"), "{why}");
    assert_eq!(plan(10.0, (-1.5, 11.0)), Ok(()), "lead-off reaches farther");
    assert_eq!(plan(0.0, (2.0, 11.0)), Ok(()), "upright");
}
