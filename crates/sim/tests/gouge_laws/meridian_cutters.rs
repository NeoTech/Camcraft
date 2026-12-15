//! #3370: the solid law reads a meridian cutter's own outline: a tapered
//! ball nose, a flat-tip taper, a roundover bit and a cove bit each find a
//! gouge that is there and pass a clear move past a part wall, and a pilot
//! bearing that touches the wall is steel on the part, not a cut.
//! Provenance: plane geometry of the spun side view (the tool meridian of
//! #3367); our own code, per the Clean-Room Protocol.
//!
//! Gate map: covers the meridian cutters of camcraft_sim::verify::{probe,
//! solid}.

use super::undercut_laws::mv;
use camcraft_sim::cl::{MoveKind, Toolpath};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{solid_hits, Cutter, SolidLaw, Warning};
use camcraft_tools::form_mill::{settle, FormPreset, FormSpec};
use camcraft_tools::meridian::Bound;
use camcraft_tools::taper::TaperTip;
use camcraft_tools::tools::{Tool, ToolKind};
use camcraft_tools::undercut::cutter;

const LAW: SolidLaw = SolidLaw { step: 0.25, allow: 0.01, hole_walls: false };
/// How far the wall stands off the cutter, or into it, mm.
const GAP: f64 = 0.05;

/// The part: a closed block x 0..30, y -30..30, z -25..0. Its wall at x
/// = 0 faces the cutter, which rides along y at x = -d.
fn block() -> Vec<Triangle> {
    let (x0, x1, y0, y1, z0, z1) = (0.0, 30.0, -30.0, 30.0, -25.0, 0.0);
    let p = Point3::new;
    let mut v = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        v.push(Triangle { a, b, c });
        v.push(Triangle { a, b: c, c: d });
    };
    quad(p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0));
    quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1));
    quad(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0));
    quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1));
    quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1));
    quad(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0));
    v
}

/// One feed along the wall with the axis `d` off it and the tip `h`
/// under the part's top: the cutter's band `[0, h]` faces the wall.
fn ride(d: f64, h: f64) -> Toolpath {
    Toolpath::new(vec![mv(MoveKind::Feed, (-d, -10.0, -h), (-d, 10.0, -h))])
}

/// The tool's true radius at height `z` above its tip, read from the
/// tools crate's meridian (an independent reading of the same outline)
/// with a split far finer than the gap.
fn rho(t: &Tool, z: f64) -> f64 {
    let m = t.meridian().expect("a sound meridian");
    let atoms = m.atoms(Bound::Outer, 1e-6).expect("atoms");
    atoms.iter().filter(|a| a.z0 <= z && z <= a.z1).map(|a| a.rho(z)).fold(0.0, f64::max)
}

fn taper(d: f64, angle: f64, fl: f64, form: TaperTip, td: f64, cr: f64) -> Tool {
    Tool { corner_r: cr, tip_form: form, tip_diameter: td, ..cutter(ToolKind::Taper, d, fl, d, 30.0, angle) }
}

fn form(preset: FormPreset, pilot_len: f64) -> Tool {
    let mut t = cutter(ToolKind::FormMill, 1.0, 1.0, 12.7, 30.0, 0.0);
    t.form = Some(FormSpec::from_preset(preset, pilot_len).expect("preset"));
    settle(&mut t);
    t
}

/// The tool's outline faces the wall up to height `h`: a wall `GAP` off
/// its radius there is clear, and the flat cylinder of its diameter
/// (the reading before #3370) convicts it; a wall `GAP` into it gouges.
fn judges_its_outline(name: &str, t: &Tool, h: f64) {
    let (wall, r) = (block(), rho(t, h));
    let c = Cutter::of(t);
    assert!(c.outline.is_some(), "{name}: the cutter reads the outline");
    assert!(solid_hits(&ride(r + GAP, h), &wall, &c, &LAW).is_empty(), "{name}: a wall {GAP} mm off the outline is clear");
    assert_eq!(
        solid_hits(&ride(r + GAP, h), &wall, &Cutter::flat(&t.geom()), &LAW),
        vec![Warning::Gouge { at: 0 }],
        "{name}: the flat cylinder over-reports the same move"
    );
    assert_eq!(
        solid_hits(&ride(r - GAP, h), &wall, &c, &LAW),
        vec![Warning::Gouge { at: 0 }],
        "{name}: a wall {GAP} mm into the outline is a gouge"
    );
}

#[test]
fn a_tapered_ball_nose_is_judged_by_its_outline() {
    let t = taper(10.0, 10.0, 20.0, TaperTip::Ball, 0.0, 1.0);
    judges_its_outline("tapered ball nose", &t, 8.0);
}

#[test]
fn a_flat_tip_taper_is_judged_by_its_outline() {
    let t = taper(10.0, 60.0, 15.0, TaperTip::Flat, 4.0, 0.5);
    judges_its_outline("flat-tip taper", &t, 2.0);
    // The flat face reaches 2 mm out at the tip, where the sharp cone of
    // the same angle has almost no radius: that reading missed the gouge.
    let (wall, h) = (block(), 0.3);
    let path = ride(rho(&t, h) - GAP, h);
    let sharp = Cutter { outline: None, ..Cutter::of(&t) };
    assert!(solid_hits(&path, &wall, &sharp, &LAW).is_empty(), "the sharp cone sits inside the flat tip");
    assert_eq!(solid_hits(&path, &wall, &Cutter::of(&t), &LAW), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn a_roundover_bit_is_judged_by_its_concave_outline() {
    let t = form(FormPreset::Roundover { radius: 6.35, pilot_radius: 3.0, height: 9.5 }, 0.0);
    judges_its_outline("roundover", &t, 4.0);
}

#[test]
fn a_cove_bit_is_judged_by_its_convex_outline() {
    let t = form(FormPreset::Cove { radius: 6.35, pilot_radius: 3.0, height: 9.5 }, 0.0);
    judges_its_outline("cove", &t, 4.0);
}

#[test]
fn a_pilot_on_the_wall_is_steel_on_the_part_not_a_gouge() {
    let t = form(FormPreset::Roundover { radius: 6.35, pilot_radius: 3.0, height: 9.5 }, 3.0);
    let c = Cutter::of(&t);
    assert!((c.pilot_top() - 3.0).abs() <= 1e-9, "the pilot band ends at its length");
    // The part's top stands inside the pilot band: only the pilot faces
    // the wall, and it presses GAP into it.
    let (wall, h) = (block(), 1.5);
    let pilot_r = rho(&t, h);
    assert_eq!(solid_hits(&ride(pilot_r - GAP, h), &wall, &c, &LAW), vec![Warning::ShankHit { at: 0, part: true }]);
    assert!(solid_hits(&ride(pilot_r + GAP, h), &wall, &c, &LAW).is_empty(), "a pilot clear of the wall");
}
