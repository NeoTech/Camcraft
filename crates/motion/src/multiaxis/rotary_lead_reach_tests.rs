//! #8079: the axial reach of a tangent arc or tangent line lead.

use super::{End, Reach, floor};
use crate::geometry::Point3;
use crate::multiaxis::RotaryLead;

const LINE: RotaryLead = RotaryLead::TangentLine { length: 60.0 };

#[test]
fn a_lead_point_past_an_end_is_refused_naming_the_end_and_the_reach() {
    // The model 0..40, the stock held from -8 to 48.
    let reach = Reach::stated((0.0, 40.0), (0.0, 40.0), Some((-8.0, 48.0)));
    assert_eq!(reach.lo.1, End::Held);
    let e = reach.holds(LINE, 0.0, [12.0, -60.0, 0.0]).unwrap_err();
    for want in ["the 60.000 mm tangent line lead reaches axial station -60.000 mm", "60.000 mm past the model's end, where the stock is held past it at 0.000 mm"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    assert!(reach.holds(LINE, 0.0, [0.0, 20.0, 40.0]).is_ok(), "a point on the end plane stands at the end");
    // The farthest point past either end is the one named.
    let e = reach.holds(RotaryLead::TangentArc { radius: 2.0 }, 0.0, [-1.0, 43.0]).unwrap_err();
    assert!(e.contains("tangent arc lead reaches axial station 43.000 mm, 3.000 mm past"), "{e}");
}

#[test]
fn each_end_says_what_stands_there() {
    let free = Reach::stated((0.0, 40.0), (0.0, 40.0), None);
    assert_eq!((free.lo.1, free.hi.1), (End::Free, End::Free));
    assert_eq!(Reach::model((0.0, 40.0)).lo.1, End::Model, "Rotary Flow states no free end");
    let win = Reach::stated((0.0, 40.0), (2.0, 40.0), Some((0.0, 45.0)));
    assert_eq!((win.lo.1, win.hi.1), (End::Window, End::Held));
    let e = win.holds(LINE, 0.0, [1.0]).unwrap_err();
    assert!(e.contains("past the stated axial window's end at 2.000 mm"), "{e}");
}

#[test]
fn the_half_circle_and_no_lead_are_not_read() {
    let reach = Reach::model((0.0, 40.0));
    assert!(reach.holds(RotaryLead::Tangential { radius: 2.0 }, 0.0, [-5.0]).is_ok());
    assert!(reach.holds(RotaryLead::None, 0.0, [-5.0]).is_ok());
    assert!(reach.holds(LINE, 0.0, [f64::NAN]).is_err(), "a station that does not read is refused");
}

/// Round 2's blocker: a tangent arc or line that dives toward the axis
/// past its join is refused by name; a level lead and the half circle
/// are not read.
#[test]
fn a_tangent_arc_or_line_nearer_the_axis_than_its_join_is_refused_naming_the_depth() {
    let line = RotaryLead::TangentLine { length: 6.0 };
    let e = floor(line, 11.326, [16.0, 7.031, 11.326]).unwrap_err();
    for want in ["the 6.000 mm tangent line lead dives to R 7.031 mm, 4.295 mm nearer the axis than its join with the pass at R 11.326 mm", "stays at or over its join's radius"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    let e = floor(RotaryLead::TangentArc { radius: 3.0 }, 11.326, [10.421]).unwrap_err();
    assert!(e.contains("the 3.000 mm tangent arc lead dives to R 10.421 mm, 0.905 mm nearer"), "{e}");
    // A level line along a cylinder stands at hypot(R, s) >= R.
    assert!(floor(line, 12.0, [12.0_f64.hypot(6.0), 16.0, 12.0]).is_ok());
    assert!(floor(line, 12.0, [12.0 - 1e-9]).is_ok(), "within the float allowance");
    assert!(floor(line, 12.0, [f64::NAN]).is_err(), "a radius that does not read is refused");
    for lead in [RotaryLead::Tangential { radius: 3.0 }, RotaryLead::None] {
        assert!(floor(lead, 11.326, [8.0]).is_ok(), "{lead:?} is not read by the floor");
    }
}

/// The user's ruling on #8652: past a free end a lead may reach as far as
/// the half circle at its join (`free`); past a held end, a window's end
/// or Rotary Flow's model end, not at all.
#[test]
fn past_a_free_end_a_lead_reaches_as_far_as_the_half_circle_at_its_join() {
    let free = Reach::stated((0.0, 40.0), (0.0, 40.0), None);
    let arc = RotaryLead::TangentArc { radius: 1.5 };
    assert!(free.holds(arc, 2.0, [-1.5, 10.0, 41.9]).is_ok(), "within 2 mm past either free end");
    let e = free.holds(LINE, 2.0, [-2.5]).unwrap_err();
    for want in ["2.500 mm past the model's free end at 0.000 mm", "no farther than the half circle at its join, 2.000 mm"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    let held = Reach::stated((0.0, 40.0), (0.0, 40.0), Some((-8.0, 40.0)));
    assert_eq!((held.lo.1, held.hi.1), (End::Held, End::Free));
    assert!(held.holds(arc, 2.0, [-0.5]).is_err(), "the chuck's side stays strict");
    assert!(held.holds(arc, 2.0, [41.5]).is_ok());
    assert!(Reach::model((0.0, 40.0)).holds(arc, 2.0, [-0.5]).is_err(), "Rotary Flow's model end stays strict");
    let win = Reach::stated((0.0, 40.0), (2.0, 40.0), None);
    assert!(win.holds(arc, 2.0, [1.5]).is_err(), "a window's end stays strict");
}

/// Round 3's N1 and N2: the floor's allowance is float dust, not a
/// tolerance - a 0.001 mm dive (the shifted ring's least) is refused -
/// and a dive the three decimals would print as nothing says so.
#[test]
fn the_floor_refuses_a_thousandth_and_names_a_dive_under_it() {
    let arc = RotaryLead::TangentArc { radius: 1.0 };
    let e = floor(arc, 8.834, [8.833]).unwrap_err();
    assert!(e.contains("dives to R 8.833 mm, 0.001 mm nearer the axis than its join with the pass at R 8.834 mm"), "{e}");
    let e = floor(arc, 10.617, [10.617 - 3e-4]).unwrap_err();
    assert!(e.contains("less than 0.001 mm nearer the axis"), "{e}");
    assert!(!e.contains("0.000 mm"), "{e}");
}

/// Round 4 (S2): under a lean a lead's body may stand past a strict end
/// no farther than lead-off's body does; within the end, anywhere; a
/// free end is read by `holds` alone; the half circle is not read.
#[test]
fn a_leaned_lead_s_body_past_a_strict_end_stays_within_lead_off_s() {
    let reach = Reach::model((0.0, 40.0));
    let line = RotaryLead::TangentLine { length: 6.0 };
    // Lead-off's body reaches stations -9 to 41: 9 mm past the low end, 1 past the high.
    let off = (-9.0, 41.0);
    let e = reach.body_holds(line, [(1.5, 11.0, 3.0)], off).unwrap_err();
    for want in ["the 6.000 mm tangent line lead's tool body reaches 9.500 mm past the model's end at 0.000 mm", "0.500 mm farther than lead-off's body"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    assert!(reach.body_holds(line, [(2.0, 11.0, 3.0), (20.0, 11.0, 3.0), (38.0, 1.0, 3.0)], off).is_ok(), "as far as lead-off's");
    let e = reach.body_holds(line, [(38.5, 1.0, 3.0)], off).unwrap_err();
    assert!(e.contains("1.500 mm past the model's end at 40.000 mm, 0.500 mm farther"), "{e}");
    // Lead-off's body within the end: the lead's may reach the end, no farther.
    assert!(reach.body_holds(line, [(39.0, 0.5, 1.0)], (1.0, 39.0)).is_ok(), "within the high end");
    assert!(reach.body_holds(line, [(39.5, 0.5, 1.0)], (1.0, 39.0)).unwrap_err().contains("0.500 mm past the model's end at 40.000 mm"));
    let free = Reach::stated((0.0, 40.0), (0.0, 40.0), None);
    assert!(free.body_holds(line, [(-1.0, 11.0, 3.0)], off).is_ok(), "a free end is the half circle's law");
    assert!(reach.body_holds(RotaryLead::Tangential { radius: 1.0 }, [(-1.0, 11.0, 3.0)], off).is_ok());
    assert!(reach.body_holds(line, [(f64::NAN, 1.0, 1.0)], off).is_err(), "a reach that does not read is refused");
}

/// Round 4 (S2): how far the body stands along the axis past its ball
/// centre - upright, its widest rim; leaned 10 degrees, the holder's rim
/// at the end of the holder the lean swings that way.
#[test]
fn the_body_stands_ahead_of_its_centre_by_its_rims_at_their_ends() {
    let body = super::super::Body::of(&stack_tool());
    let d = Point3::new(1.0, 0.0, 0.0);
    let back = Point3::new(-1.0, 0.0, 0.0);
    assert!((body.ahead(2.0, [0.0, 0.0, 1.0], d) - 10.0).abs() < 1e-12, "upright: the holder's R 10");
    let (s, c) = (10.0_f64.to_radians().sin(), 10.0_f64.to_radians().cos());
    let u = [-s, 0.0, c];
    assert!((body.ahead(2.0, u, d) - (28.0 * -s + 10.0 * c)).abs() < 1e-12, "toward the lean: the holder's foot");
    assert!((body.ahead(2.0, u, back) - (58.0 * s + 10.0 * c)).abs() < 1e-12, "away: the holder's top");
    assert!((body.ahead(2.0, [1.0, 0.0, 0.0], d) - 58.0).abs() < 1e-12, "along the axis: the top over the centre");
}

/// A ball R 2 on a shank R 3 (flute 10, shank 20) in a holder R 10, 30
/// long: its widest radius is 10, its top 60 mm over the tip.
fn stack_tool() -> crate::tools::Tool {
    let mut t = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
    (t.diameter, t.shank_d, t.holder_d, t.flute_len, t.shank_len, t.holder_len) = (4.0, 6.0, 20.0, 10.0, 20.0, 30.0);
    t
}
