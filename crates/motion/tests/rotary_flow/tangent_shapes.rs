//! #8079: the tangent arc and the tangent line of Rotary Flow, on the
//! ring band of the #6762 lead suite (an open 12-sided prism, two closed
//! rings, the Lift link; the passes ride R 9, the hop is R 14).
//!
//! - Tangent arc: the tool comes down along the join's radial onto the
//!   arc's start, `r` off the pass and `r` back along it; the arc's first
//!   move runs in toward the pass and its last meets the pass along it.
//!   The lead-out leaves along the pass, turns out, and rises along the
//!   join's radial.
//! - Tangent line: the lead-in is ONE straight move along the pass
//!   tangent onto the pass start; the lead-out one straight move on past
//!   the pass end.
//!
//! Each program passes the station and the swept-ball pins (the exact
//! segment-to-triangle oracle), the tool holds one pose through each
//! lead, and a lead that would gouge or does not fit under the hop is
//! not written: the pass keeps its plunge and the notes name it.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_lead,
//! rotary_lead_shape, rotary_lead_drive, rotary_flow_emit's lead) on
//! this crate's own fixtures.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow, AxisControl, RotaryLead};

use crate::fixture::*;

const BALL_R: f64 = 1.0;

fn ring_band(lead: RotaryLead) -> Result<Toolpath, String> {
    let facets = prism(12, R_ROOT, 0.0, 4.0);
    let chains = vec![ring(12, R_ROOT, 0.0), ring(12, R_ROOT, 4.0)];
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    q.pass_lead = lead;
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).map_err(|e| e.to_string())?;
    no_gouge(&path, &facets, BALL_R);
    no_swept_gouge(&path, &facets, BALL_R);
    Ok(path)
}

fn centres(path: &Toolpath) -> Vec<Point3> {
    path.moves.iter().map(|m| center_of(m, BALL_R).expect("every move states its pose")).collect()
}

fn sub(a: Point3, b: Point3) -> Point3 {
    p3(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn axpy(a: Point3, s: f64, d: Point3) -> Point3 {
    p3(a.x + s * d.x, a.y + s * d.y, a.z + s * d.z)
}

fn unit(a: Point3, b: Point3) -> Point3 {
    let d = sub(b, a);
    let l = d.dot(d).sqrt();
    p3(d.x / l, d.y / l, d.z / l)
}

fn dist(a: Point3, b: Point3) -> f64 {
    let d = sub(a, b);
    d.dot(d).sqrt()
}

/// The travel `t` at a join and the in-plane normal `m` of it on the
/// side of the held pose `n` (the frame the lead law reads).
fn frame(t: Point3, n: [f64; 3]) -> Point3 {
    let n = p3(n[0], n[1], n[2]);
    let m = axpy(n, -n.dot(t), t);
    let l = m.dot(m).sqrt();
    p3(m.x / l, m.y / l, m.z / l)
}

/// The pass starts (plunge landings) and ends of the lead-off program.
fn joins(off: &Toolpath) -> (Vec<Point3>, Vec<Point3>) {
    let c = centres(off);
    let starts = (0..c.len()).filter(|&i| off.moves[i].kind == MoveKind::Plunge).map(|i| c[i]).collect();
    let ends = (1..c.len())
        .filter(|&i| off.moves[i - 1].kind == MoveKind::Feed && cyl(c[i]).1 > cyl(c[i - 1]).1 + 1.0)
        .map(|i| c[i - 1])
        .collect();
    (starts, ends)
}

/// The station `q` of `on`, read from the front (`first`) or the back.
fn at(c: &[Point3], q: Point3, first: bool) -> usize {
    let hit = |p: &Point3| dist(*p, q) < 1e-9;
    if first { c.iter().position(hit) } else { c.iter().rposition(hit) }.expect("the join is reached")
}

#[test]
fn the_tangent_arc_lead_in_starts_r_off_and_r_back_moves_in_and_turns_90_degrees_into_the_pass() {
    let r = 2.0;
    let off = ring_band(RotaryLead::None).unwrap();
    let on = ring_band(RotaryLead::TangentArc { radius: r }).unwrap();
    let (starts, ends) = joins(&off);
    assert_eq!((starts.len(), ends.len()), (6, 6), "six passes: {:?}", off.notes);
    let c = centres(&on);
    for (k, s) in starts.iter().enumerate() {
        let i = at(&c, *s, true);
        assert_eq!(on.moves[i].kind, MoveKind::Feed, "pass {}: the lead arrives at feed", k + 1);
        let p = (0..i).rev().find(|&j| on.moves[j].kind == MoveKind::Plunge).expect("the lead's plunge");
        let pose = on.moves[i].axis.expect("posed");
        let t = unit(c[i], c[i + 1]);
        let m = frame(t, pose);
        // The first move of the lead starts r off the pass and r back.
        let want = axpy(axpy(*s, -r, t), r, m);
        assert!(dist(c[p], want) < 1e-9, "pass {}: the arc starts at {:?}, not r off and r back {want:?}", k + 1, c[p]);
        let first = unit(c[p], c[p + 1]);
        assert!(first.dot(m) < -0.99, "pass {}: the arc's first move runs in toward the pass: {first:?}", k + 1);
        let last = unit(c[i - 1], c[i]);
        assert!(last.dot(t) > 0.99, "pass {}: the arc meets the pass along it: {last:?}", k + 1);
        // A quarter turn about the centre r off the join.
        let centre = axpy(*s, r, m);
        assert!((p..=i).all(|j| (dist(c[j], centre) - r).abs() < 1e-9), "pass {}: the arc is a circle of r", k + 1);
        // Down along the join's radial from the move across at the hop.
        assert_eq!(on.moves[p - 1].kind, MoveKind::Rapid, "pass {}: the tool moves across in the air", k + 1);
        let down = unit(c[p - 1], c[p]);
        let n = p3(pose[0], pose[1], pose[2]);
        assert!(down.dot(n) < -1.0 + 1e-9, "pass {}: the plunge runs along the join's radial: {down:?}", k + 1);
        assert!((p - 1..=i).all(|j| on.moves[j].axis == Some(pose)), "pass {}: the pose turns during the lead-in", k + 1);
    }
    for (k, e) in ends.iter().enumerate() {
        let i = at(&c, *e, false);
        let pose = on.moves[i].axis.expect("posed");
        let t = unit(c[i - 1], c[i]);
        let m = frame(t, pose);
        assert!(unit(c[i], c[i + 1]).dot(t) > 0.99, "pass {}: the lead-out leaves along the pass", k + 1);
        let top = (i + 1..c.len()).find(|&j| dist(c[j], axpy(axpy(*e, r, t), r, m)) < 1e-9);
        let top = top.unwrap_or_else(|| panic!("pass {}: the lead-out ends r on and r out", k + 1));
        assert!(unit(c[top - 1], c[top]).dot(m) > 0.99, "pass {}: the lead-out turns out", k + 1);
        let n = p3(pose[0], pose[1], pose[2]);
        assert!(unit(c[top], c[top + 1]).dot(n) > 1.0 - 1e-9, "pass {}: then rises along the join's radial", k + 1);
        assert!((i..=top + 1).all(|j| on.moves[j].axis == Some(pose)), "pass {}: the pose turns during the lead-out", k + 1);
    }
    let want = "tangent arc leads of 2.000 mm radius - 6 lead-ins and 6 lead-outs written";
    assert!(on.notes.iter().any(|n| n.contains(want)), "{:?}", on.notes);
}

#[test]
fn the_tangent_line_lead_is_one_straight_move_along_the_pass_tangent() {
    let l = 3.0;
    let off = ring_band(RotaryLead::None).unwrap();
    let on = ring_band(RotaryLead::TangentLine { length: l }).unwrap();
    let (starts, ends) = joins(&off);
    let c = centres(&on);
    for (k, s) in starts.iter().enumerate() {
        let i = at(&c, *s, true);
        let t = unit(c[i], c[i + 1]);
        // The plunge lands on the line's start; the next move is the
        // whole line, at feed, onto the pass start.
        assert_eq!((on.moves[i - 1].kind, on.moves[i].kind), (MoveKind::Plunge, MoveKind::Feed), "pass {}", k + 1);
        assert!(dist(c[i - 1], axpy(*s, -l, t)) < 1e-9, "pass {}: the line starts l back along the tangent", k + 1);
        assert!(unit(c[i - 1], c[i]).dot(t) > 1.0 - 1e-12, "pass {}: the line runs along the tangent", k + 1);
        let pose = on.moves[i].axis;
        assert!((i - 2..=i).all(|j| on.moves[j].axis == pose), "pass {}: the pose turns during the lead-in", k + 1);
    }
    for (k, e) in ends.iter().enumerate() {
        let i = at(&c, *e, false);
        let t = unit(c[i - 1], c[i]);
        assert!(dist(c[i + 1], axpy(*e, l, t)) < 1e-9, "pass {}: one line l on past the end", k + 1);
        let n = on.moves[i].axis.map(|a| p3(a[0], a[1], a[2])).expect("posed");
        assert!(unit(c[i + 1], c[i + 2]).dot(n) > 1.0 - 1e-9, "pass {}: then rises along the join's radial", k + 1);
    }
    let want = "tangent line leads of 3.000 mm length - 6 lead-ins and 6 lead-outs written";
    assert!(on.notes.iter().any(|n| n.contains(want)), "{:?}", on.notes);
}

#[test]
fn a_tangent_arc_that_does_not_fit_under_the_hop_keeps_every_plunge_and_lift_and_says_so() {
    let off = ring_band(RotaryLead::None).unwrap();
    // The passes ride R 9 under the hop at R 14: a 6 mm arc starts at R 15.
    let on = ring_band(RotaryLead::TangentArc { radius: 6.0 }).unwrap();
    assert_eq!(on.moves, off.moves, "every pass keeps today's plunge and lift");
    for want in ["pass 1 of band 1 keeps its plunge - the tangent arc lead-in is not written", "does not fit under the hop"] {
        assert!(on.notes.iter().any(|n| n.contains(want)), "no note says {want:?}: {:?}", on.notes);
    }
}

/// The #6762 gouge fixture: a fin square to the pass 1.3 mm behind pass
/// 1's start. The radial plunge clears it; a 1 mm tangent arc (reaching
/// 1 mm back) and a 1 mm tangent line do not. The guard refuses each,
/// the pass keeps its plunge, and the note names it.
#[test]
fn a_tangent_arc_or_line_that_would_gouge_keeps_the_plunge_and_names_the_pass() {
    let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    let off = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
    let c = centres(&off);
    let i = off.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
    let (c0, t) = (c[i], unit(c[i], c[i + 1]));
    let n = unit(p3(0.0, 0.0, c0.z), c0);
    let w = p3(t.y * n.z - t.z * n.y, t.z * n.x - t.x * n.z, t.x * n.y - t.y * n.x);
    let fin = |a: f64, b: f64| axpy(axpy(axpy(c0, -1.3, t), a, n), b, w);
    let mut fenced = facets.clone();
    fenced.push(Triangle::new(fin(-0.5, -1.5), fin(1.5, -1.5), fin(1.5, 1.5)));
    fenced.push(Triangle::new(fin(-0.5, -1.5), fin(1.5, 1.5), fin(-0.5, 1.5)));
    for (lead, shape) in [(RotaryLead::TangentArc { radius: 1.0 }, "tangent arc"), (RotaryLead::TangentLine { length: 1.0 }, "tangent line")] {
        q.pass_lead = lead;
        let on = rotary_flow(&chains, &fenced, &stated_axis(), &q, &AxisControl::default()).unwrap();
        no_gouge(&on, &fenced, BALL_R);
        no_swept_gouge(&on, &fenced, BALL_R);
        let want = format!("pass 1 of band 1 keeps its plunge - the {shape} lead-in is not written");
        assert!(on.notes.iter().any(|n| n.contains(&want) && n.contains("gouge")), "{shape}: {:?}", on.notes);
        let j = on.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
        assert!(dist(centres(&on)[j], c0) < 1e-9, "{shape}: pass 1 plunges onto its start");
        // Without the fin the same lead is written.
        let clear = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
        no_swept_gouge(&clear, &facets, BALL_R);
        assert!(!clear.notes.iter().any(|n| n.contains("pass 1 of band 1 keeps its plunge")), "{shape}: {:?}", clear.notes);
    }
}

/// Rotary Flow's axial reach (round 2's SF3): on the helical groove a
/// pass turns about the axis AND runs along it, so a lead at the groove's
/// first and last turns can reach past the model's ends. A 1 mm tangent
/// arc lead-out off pass 1 would stand 0.164 mm short of station 0: it
/// is not written, the pass keeps its lift, and no centre of the program
/// stands past either end of the model.
#[test]
fn a_tangent_arc_past_the_groove_s_end_keeps_the_lift_and_names_the_model_s_end() {
    let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    q.pass_lead = RotaryLead::TangentArc { radius: 1.0 };
    let on = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
    no_gouge(&on, &facets, BALL_R);
    no_swept_gouge(&on, &facets, BALL_R);
    let want = "pass 1 of band 1 keeps its lift - the tangent arc lead-out is not written: the 1.000 mm tangent arc lead reaches axial station -0.164 mm, 0.164 mm past the model's end at 0.000 mm";
    assert!(on.notes.iter().any(|n| n.contains(want)), "{:?}", on.notes);
    let (lo, hi) = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| (l.min(z), h.max(z)));
    let past = centres(&on).iter().map(|c| (lo - c.z).max(c.z - hi)).fold(f64::NEG_INFINITY, f64::max);
    assert!(past <= 1e-9, "a centre stands {past} mm past an end of the model");
    // The leads away from the ends are written.
    assert!(on.notes.iter().any(|n| n.contains("tangent arc leads of 1.000 mm radius") && !n.contains("- 0 lead-ins")), "{:?}", on.notes);
}

/// The tool body's farthest reach past the low and the high end of
/// `lo..hi` along world Z, at each move's pose: the ball, then the rim of
/// each band of `ball(2.0)` (flute and shank R 1 to 60 mm, holder R 10 to
/// 80 mm over the tip) at its two ends.
fn body_past(path: &Toolpath, (lo, hi): (f64, f64)) -> (f64, f64) {
    let bands = [(0.0, 30.0, 1.0), (30.0, 60.0, 1.0), (60.0, 80.0, 10.0)];
    let mut out = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for m in &path.moves {
        let (Some(c), Some(u)) = (center_of(m, BALL_R), m.axis) else { continue };
        let s = (1.0 - u[2] * u[2]).max(0.0).sqrt();
        out = (out.0.max(lo - (c.z - BALL_R)), out.1.max(c.z + BALL_R - hi));
        for (a, b, w) in bands {
            for t in [a, b] {
                let z = c.z + (t - BALL_R) * u[2];
                out = (out.0.max(lo - (z - w * s)), out.1.max(z + w * s - hi));
            }
        }
    }
    out
}

/// #8079 round 4 (the pre-review's S2): leaned 10 degrees on a 5-axis
/// machine, the tool's body stands along the axis past its ball centre by
/// more than its radius, so the 6 and 10 mm tangent lines off the groove,
/// whose centres keep within its ends, carried the body 0.149 and 0.179
/// mm farther past the low end than lead-off's body. A lead whose tilted
/// body would stand past a strict end farther than lead-off's does is not
/// written, by name; the rest are.
#[test]
fn a_leaned_tangent_line_whose_body_would_reach_past_the_groove_s_end_farther_than_lead_off_keeps_the_plunge() {
    let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
    let span = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| (l.min(z), h.max(z)));
    let tool = ball(2.0);
    let lean = AxisControl { lead_deg: 10.0, lag_deg: 0.0, max_tilt_deg: None };
    let run = |lead| {
        let mut q = params(&tool, Some(0.9));
        (q.pass_lead, q.clearance, q.retract, q.lean_about_axis) = (lead, 14.0, None, false);
        rotary_flow(&chains, &facets, &stated_axis(), &q, &lean).unwrap()
    };
    let off = body_past(&run(RotaryLead::None), span);
    let mut named = 0;
    for length in [6.0, 10.0] {
        let on = run(RotaryLead::TangentLine { length });
        no_gouge(&on, &facets, BALL_R);
        let got = body_past(&on, span);
        assert!(got.0 <= off.0 + 1e-9 && got.1 <= off.1.max(0.0) + 1e-9, "line {length}: body past the ends {got:?}, lead-off {off:?}");
        named += on.notes.iter().filter(|n| n.contains("tangent line lead's tool body reaches") && n.contains("farther than lead-off's body")).count();
    }
    assert!(named > 0, "the leads the body law stands down are named");
    // A 1 mm line's body stays within lead-off's: its leads are written as before.
    let one = run(RotaryLead::TangentLine { length: 1.0 });
    assert!(!one.notes.iter().any(|n| n.contains("tool body reaches")), "{:?}", one.notes);
    assert!(one.notes.iter().any(|n| n.contains("tangent line leads of 1.000 mm length - 4 lead-ins and 4 lead-outs written")), "{:?}", one.notes);
}
