//! Unit pins of a tangent lead under the post gate's workholding law
//! (#8079 round 7): which boxes, which frame, and what is never proved
//! clear. The whole wiring is pinned by `rotary_flow_lead_beside`.
//! Our own fixtures; no vendor material consulted.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::multiaxis::LeadSteel;
use crate::multiaxis::axis::Axis;
use camcraft_tools::holder_profile::HolderStack;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn ball() -> crate::tools::ToolGeom {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t.geom()).expect("catalog ball")
}

fn rot(name: &str, axis: [f64; 3], turns_part: bool) -> AxisLimits {
    AxisLimits { name: name.into(), rotary: true, axis: Some(axis), turns_part: Some(turns_part), ..Default::default() }
}

/// A 3 mm feed along the axis `dir` at 10 mm out along `u`, the tool on `u`.
fn feed(dir: [f64; 3], u: [f64; 3]) -> Toolpath {
    let at = |s: f64| p3(10.0 * u[0] + s * dir[0], 10.0 * u[1] + s * dir[1], 10.0 * u[2] + s * dir[2]);
    Toolpath::new(vec![Move::new(MoveKind::Rapid, at(0.0), at(0.0), None).with_axis(u), Move::new(MoveKind::Feed, at(0.0), at(3.0), Some(100.0)).with_axis(u)])
}

fn gate<'a>(tool: (&'a crate::tools::ToolGeom, &'a HolderStack), steel: (&'a [FixtureBox], &'a [FixtureBox]), dir: [f64; 3]) -> LeadGate<'a> {
    LeadGate {
        tool,
        steel,
        axis: (Some(verify::RotaryAxis { origin: p3(0.0, 0.0, 0.0), dir }), false),
        spindle: None,
        meshes: &[],
        machine: None,
        stamp: (None, 0.05, "Rotary Flow"),
    }
}

#[test]
fn each_box_is_read_where_it_stands_and_the_part_that_strikes_is_named() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let tool = (&geom, &holder);
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    assert!(gate(tool, (&[], &[]), x).law().is_none(), "no workholding, no law");
    // Over +Z and over +Y, 55 to 80 mm out: the holder's height.
    let up = [FixtureBox { min: p3(-20.0, -10.0, 70.0), max: p3(20.0, 10.0, 90.0) }];
    let side = [FixtureBox { min: p3(-20.0, 70.0, -10.0), max: p3(20.0, 90.0, 10.0) }];
    for (steel, u, strikes, what) in [
        ((&up[..], &[][..]), z, true, "a turning box over the tool"),
        ((&up[..], &[][..]), y, false, "a turning box off the pose"),
        ((&[][..], &up[..]), y, true, "a fixed box stands on the spindle side, whatever the station"),
        ((&[][..], &side[..]), y, false, "a fixed box the turned part's radial points at"),
    ] {
        let g = gate(tool, steel, x);
        let why = g.law().expect("workholding").strikes(&feed(x, u));
        assert_eq!(why.is_some(), strikes, "{what}: {why:?}");
        assert!(why.is_none_or(|w| w.contains("holder would strike the workholding") && w.contains("by the post gate's own check")), "{what}");
    }
    // The spindle housing over the holder.
    let far = [FixtureBox { min: p3(-20.0, 25.0, 110.0), max: p3(20.0, 60.0, 400.0) }];
    let bare = gate(tool, (&[], &far), x);
    assert_eq!(bare.strikes(&feed(x, z)), None);
    let housed = LeadGate { spindle: Some((40.0, 100.0)), ..bare };
    assert!(housed.strikes(&feed(x, z)).is_some_and(|w| w.contains("spindle housing")), "{:?}", housed.strikes(&feed(x, z)));
}

#[test]
fn fixed_steel_on_stacked_rotaries_is_never_proved_clear_of_a_lead() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let x = [1.0, 0.0, 0.0];
    let far = [FixtureBox { min: p3(900.0, 900.0, 900.0), max: p3(901.0, 901.0, 901.0) }];
    let on = |a: bool, c: bool| ("m".to_owned(), vec![rot("A", x, a), rot("C", [0.0, 0.0, 1.0], c)]);
    let (cradle, split) = (on(true, true), on(false, true));
    let read = |m, steel| LeadGate { machine: Some(m), ..gate((&geom, &holder), steel, x) }.strikes(&feed(x, [0.0, 0.0, 1.0]));
    assert!(read(&cradle, (&[], &far)).is_some_and(|w| w.contains("stacked rotaries")));
    assert_eq!(read(&cradle, (&far, &[])), None, "what turns with the part is read by the pose alone");
    assert_eq!(read(&split, (&[], &far)), None, "a head and a table do not stack");
}

/// Under the axis a pose reads B -180 or 180 by the sign of a zero alone
/// (#8085). A lone A posts a small turn there the short way; on any other
/// chain the letters run the long way, the tool end over end along the axis.
#[test]
fn a_turn_under_the_axis_is_read_the_way_the_machine_posts_it() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let (s, c) = 2f64.to_radians().sin_cos();
    let (u, w) = ([1e-15, s, -c], [-1e-15, -s, -c]);
    let at = |v: [f64; 3]| p3(0.0, 10.0 * v[1], 10.0 * v[2]);
    let path = Toolpath::new(vec![Move::new(MoveKind::Rapid, at(u), at(u), None).with_axis(u), Move::new(MoveKind::Feed, at(u), at(w), Some(100.0)).with_axis(w)]);
    let beside = [-90.0, 60.0].map(|x| FixtureBox { min: p3(x, -10.0, -20.0), max: p3(x + 30.0, 10.0, 20.0) });
    let long = gate((&geom, &holder), (&[], &beside), [1.0, 0.0, 0.0]);
    let short = LeadGate { axis: (long.axis.0, true), ..long };
    assert_eq!(short.strikes(&path), None, "a lone A turns upright over the axis");
    assert!(long.strikes(&path).is_some(), "end over end the tool meets the steel along the axis");
}

/// On the spindle's C the tool stands on +X and the part turns under it:
/// a fixed box there is struck from any station, which only the C words say.
#[test]
fn on_the_spindle_s_c_fixed_steel_is_read_at_the_station_the_machine_holds() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let z = [0.0, 0.0, 1.0];
    let station = [FixtureBox { min: p3(70.0, -10.0, -20.0), max: p3(90.0, 10.0, 20.0) }];
    let path = feed(z, [0.0, 1.0, 0.0]);
    let line = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) };
    let g = LeadGate { stamp: (Some(line), 0.05, "Rotary Flow"), ..gate((&geom, &holder), (&[], &station), z) };
    assert!(g.strikes(&path).is_some_and(|w| w.contains("holder")), "{:?}", g.strikes(&path));
    // A line that is no spindle's cannot be stamped: never proved clear.
    // With no workholding too: the stamp would refuse the whole op.
    let lying = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let g = LeadGate { stamp: (Some(lying), 0.05, "Rotary Flow"), steel: (&[], &[]), ..g };
    let g = g.law().expect("the C is judged with no workholding");
    assert!(g.strikes(&path).is_some_and(|w| w.contains("the spindle's C cannot hold it")));
}
