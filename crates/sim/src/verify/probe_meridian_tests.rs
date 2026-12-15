//! #3367: the tool meridian's convex atoms are the solids the solid law
//! builds today ([`Cutter::atoms`]), for each mill kind. Our own test.

use camcraft_tools::meridian::{Bound, MeridianAtom};
use camcraft_tools::undercut::cutter;

use super::probe::{Atom, Cutter};
use crate::tools::{Tool, ToolKind};

const TOL: f64 = 1e-9;

fn mill(kind: ToolKind, d: f64, corner_r: f64, tip_angle: f64, fl: f64) -> Tool {
    Tool { corner_r, ..cutter(kind, d, fl, d * 0.5, 30.0, tip_angle) }
}

fn cases() -> Vec<(&'static str, Tool)> {
    vec![
        ("end mill", mill(ToolKind::EndMill, 10.0, 0.0, 0.0, 20.0)),
        ("ball", mill(ToolKind::BallNose, 10.0, 5.0, 0.0, 20.0)),
        ("short ball", mill(ToolKind::BallNose, 10.0, 5.0, 0.0, 3.0)),
        ("bull", mill(ToolKind::BullNose, 10.0, 2.0, 0.0, 20.0)),
        ("short bull", mill(ToolKind::BullNose, 10.0, 3.0, 0.0, 2.0)),
        ("drill", mill(ToolKind::Drill, 8.0, 0.0, 118.0, 30.0)),
        ("flat-bottom drill", mill(ToolKind::Drill, 8.0, 0.0, 180.0, 30.0)),
        ("chamfer", mill(ToolKind::Taper, 10.0, 0.0, 90.0, 20.0)),
        ("tall cone", mill(ToolKind::Taper, 10.0, 0.0, 30.0, 5.0)),
        ("t-slot", cutter(ToolKind::TSlot, 20.0, 5.0, 10.0, 10.0, 0.0)),
        ("keyseat", cutter(ToolKind::Keyseat, 25.0, 3.0, 10.0, 15.0, 0.0)),
        ("dovetail", cutter(ToolKind::Dovetail, 20.0, 5.0, 8.0, 10.0, 60.0)),
        ("dovetail 0.254", Tool { corner_r: 0.254, ..cutter(ToolKind::Dovetail, 19.05, 9.525, 8.0, 30.0, 60.0) }),
        ("dovetail 3.0", Tool { corner_r: 3.0, ..cutter(ToolKind::Dovetail, 19.05, 9.525, 8.0, 30.0, 60.0) }),
        ("dovetail arc-top", Tool { corner_r: 2.0, ..cutter(ToolKind::Dovetail, 20.0, 3.0, 8.0, 10.0, 60.0) }),
        ("lollipop", cutter(ToolKind::Lollipop, 10.0, 6.0, 4.0, 20.0, 0.0)),
    ]
}

fn same_solid(name: &str, m: &MeridianAtom, c: &Atom) {
    assert!((m.z0 - c.z0).abs() <= TOL, "{name}: z0 {} vs {}", m.z0, c.z0);
    assert!((m.z1 - c.z1).abs() <= TOL, "{name}: z1 {} vs {}", m.z1, c.z1);
    for i in 0..=64 {
        let z = m.z0 + (m.z1 - m.z0) * f64::from(i) / 64.0;
        let (a, b) = (m.rho(z), c.rho(z));
        assert!((a - b).abs() <= TOL, "{name}: rho({z}) {a} vs {b}");
    }
}

#[test]
fn meridian_atoms_match_cutter_atoms_for_each_mill_kind() {
    for (name, tool) in cases() {
        let m = tool.meridian().unwrap_or_else(|e| panic!("{name}: {e}"));
        let cut = Cutter::of(&tool).atoms();
        for bound in [Bound::Outer, Bound::Inner] {
            let atoms = m.atoms(bound, 1e-3).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!atoms.is_empty() && atoms.len() <= cut.len(), "{name}: {} atoms vs {}", atoms.len(), cut.len());
            assert!(atoms.iter().all(|a| a.cutting), "{name}: every atom of a mill cuts");
            for (a, c) in atoms.iter().zip(&cut) {
                same_solid(name, a, c);
            }
            // What the meridian leaves out is the shank and the holder.
            for c in &cut[atoms.len()..] {
                assert!(c.z0 >= tool.flute_len - TOL, "{name}: a cutting atom at {} is missing", c.z0);
            }
        }
    }
}

/// #3902: pin BOTH `Cutter::of` (clears tip_angle on a 180-deg drill) and
/// `Cutter::atoms` (treats tip_angle == 180.0 and >= 180.0 as flat even when
/// constructed directly) so mutating either line alone fails.
#[test]
fn flat_bottom_drill_180_is_flat_in_of_and_in_direct_cutter() {
    let flat_tool = mill(ToolKind::Drill, 8.0, 0.0, 180.0, 30.0);
    let from_tool = Cutter::of(&flat_tool);
    assert_eq!(from_tool.tip_angle, 0.0, "Cutter::of must clear tip_angle for 180-deg drill");
    assert_eq!(from_tool.tip_height(), 0.0);
    assert_eq!(from_tool.lift_at(3.0), 0.0);

    let g = flat_tool.geom();
    for angle in [180.0, 180.0 - 1e-10, 450.0] {
        let direct = Cutter { tip_angle: angle, ..Cutter::flat(&g) };
        assert_eq!(direct.tip_height(), 0.0, "direct Cutter with tip_angle={angle} must stay flat");
        assert_eq!(direct.lift_at(3.0), 0.0, "direct Cutter lift_at with tip_angle={angle}");
    }
}

// #3370: a meridian cutter (a form mill, a flat- or ball-tip taper) is
// its own outline: the outer split of the tools crate, atom for atom.

fn form(preset: camcraft_tools::form_mill::FormPreset, pilot_len: f64) -> Tool {
    let mut t = cutter(ToolKind::FormMill, 1.0, 1.0, 12.7, 30.0, 0.0);
    t.form = camcraft_tools::form_mill::FormSpec::from_preset(preset, pilot_len).ok();
    camcraft_tools::form_mill::settle(&mut t);
    t
}

fn taper(form: camcraft_tools::taper::TaperTip, td: f64, cr: f64) -> Tool {
    Tool { corner_r: cr, tip_form: form, tip_diameter: td, ..cutter(ToolKind::Taper, 10.0, 15.0, 10.0, 30.0, 60.0) }
}

fn shaped() -> Vec<(&'static str, Tool, f64)> {
    use camcraft_tools::form_mill::FormPreset as P;
    use camcraft_tools::taper::TaperTip;
    vec![
        ("roundover", form(P::Roundover { radius: 6.35, pilot_radius: 6.35, height: 9.5 }, 3.0), 3.0),
        ("cove", form(P::Cove { radius: 6.35, pilot_radius: 6.35, height: 9.5 }, 3.0), 3.0),
        ("ogee", form(P::Ogee { radius: 4.0, radius2: 4.0, step: 1.5, pilot_radius: 6.35, height: 12.7 }, 3.0), 3.0),
        ("v-groove", form(P::VGroove { angle: 90.0, tip_radius: 0.0, diameter: 12.7, height: 6.35 }, 0.0), 0.0),
        ("bead", form(P::Bead { radius: 6.35, step: 1.6, pilot_radius: 6.35, height: 9.5 }, 0.0), 0.0),
        ("flat-tip taper", taper(TaperTip::Flat, 4.0, 0.5), 0.0),
        ("ball-tip taper", taper(TaperTip::Ball, 0.0, 1.0), 0.0),
    ]
}

#[test]
fn a_meridian_cutter_is_its_outer_split_with_its_pilot_apart() {
    for (name, tool, pilot) in shaped() {
        let m = tool.meridian().unwrap_or_else(|e| panic!("{name}: {e}"));
        let c = Cutter::of(&tool);
        assert!(c.outline.is_some(), "{name}: the cutter reads its outline");
        assert!((c.pilot_top() - pilot).abs() <= TOL, "{name}: pilot top {} vs {pilot}", c.pilot_top());
        let want: Vec<_> = m
            .atoms(Bound::Outer, Cutter::OUTLINE_SAG)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .into_iter()
            .filter(|a| a.z1 > a.z0)
            .collect();
        let cut = c.atoms();
        assert!(!want.is_empty() && want.len() <= cut.len(), "{name}: {} atoms vs {}", want.len(), cut.len());
        for (a, b) in want.iter().zip(&cut) {
            same_solid(name, a, b);
        }
        // The full radius stands at the outline's top for a form that
        // widens to it; the judged stack keeps an outline that fits.
        let top = want.iter().map(|a| a.z1).fold(0.0, f64::max);
        assert!(c.tip_height() > 0.0 && c.tip_height() <= top + TOL, "{name}: tip height {}", c.tip_height());
        assert_eq!(Cutter::judged(&tool.geom(), Some(c)), c, "{name}: the judged stack keeps a fitting outline");
    }
}

#[test]
fn a_meridian_outline_that_disagrees_with_the_geometry_is_dropped() {
    let (_, tool, _) = shaped().swap_remove(0);
    let c = Cutter::of(&tool);
    let mut g = tool.geom();
    g.flute_len += 0.5;
    assert_eq!(Cutter::judged(&g, Some(Cutter { flute_len: g.flute_len, ..c })).outline, None, "a longer flute than the outline");
    let mut g = tool.geom();
    g.radius += 0.5;
    assert_eq!(Cutter::judged(&g, Some(Cutter { radius: g.radius, ..c })).outline, None, "a wider tool than the outline");
    // A roundover widens to its full radius at the top of its arc.
    let r = c.radius;
    assert!((c.lift_at(r) - c.tip_height()).abs() <= TOL);
    assert!(c.lift_at(r * 0.5) <= c.lift_at(r));
}
