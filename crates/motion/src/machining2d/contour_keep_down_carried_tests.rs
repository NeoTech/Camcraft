//! #8596 regression pins: 2D Contour pass link Keep down with carried stock
//! (`stock_top > top_z`). When `stock_top` stands over `top_z`, the first
//! level is `top_z` itself (`levels::cut_levels_under`), so the second level
//! (`top_z - stepdown`) must NOT skip the `cut_above` proof.
//! Provenance: our own height-grid reading of the issue's pocket+island case.

use super::{UNCUT_ABOVE, cut_above};
use crate::approach::KEEP_DOWN_DIVE_REFUSAL;
use crate::cl::MoveKind;
use crate::geo2d::{Loop, Point2, Region};
use crate::links::{Link, Links};
use crate::machining2d::{ContourParams, Lead, Side, contour};
use crate::machining3d::Entry3D;

const PITCH: f64 = 0.5;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .expect("rect")
}

fn pocket_with_island() -> Region {
    Region::new(vec![rect(-25.0, -25.0, 25.0, 25.0), rect(-8.0, -5.0, 6.0, 9.0)]).expect("region")
}

fn params(carried: f64, stepdown: f64, entry: Entry3D, transition: Option<Entry3D>, lead: f64) -> ContourParams {
    let mut links = Links { level: Link::Clearance, pass: Link::KeepDown, transition, ..Links::PLANAR };
    links.approach.plunge_height = 2.0;
    links.approach.stock_top = Some(carried);
    links.approach.material_top = Some(carried);
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: carried + 10.0,
        retract_z: carried + 5.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Linear { length: lead },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Check the deepest axial engagement of any level feed strictly below
/// `top_z` against the stock left by all earlier moves (0.5 mm height grid).
fn deepest_below_top(p: &ContourParams) -> (usize, f64, bool) {
    let tp = contour(&pocket_with_island(), p).expect("contour");
    let refused = tp.notes.iter().any(|n| n.starts_with(KEEP_DOWN_DIVE_REFUSAL));
    let lo = -30.0;
    let n = ((60.0 / PITCH).ceil() as usize) + 1;
    let top = p.entry_top();
    let mut h = vec![top; n * n];
    let r = p.tool_diameter * 0.5 - 0.05;
    let mut worst = (usize::MAX, 0.0_f64);
    let idx = |v: f64| ((v - lo) / PITCH).round().clamp(0.0, (n - 1) as f64) as usize;
    for (i, m) in tp.moves.iter().enumerate() {
        let level_below_top = m.kind == MoveKind::Feed && m.from.z.max(m.to.z) < p.top_z - 1e-6;
        for (a, b) in m.segments3(0.05) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            let steps = (len / PITCH).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let (cx, cy, cz) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
                let (i0, i1, j0, j1) = (idx(cx - r), idx(cx + r), idx(cy - r), idx(cy + r));
                let mut deep = 0.0_f64;
                for j in j0..=j1 {
                    for ii in i0..=i1 {
                        let (x, y) = (lo + ii as f64 * PITCH, lo + j as f64 * PITCH);
                        if (x - cx).hypot(y - cy) <= r {
                            let k = j * n + ii;
                            deep = deep.max(h[k] - cz);
                            h[k] = h[k].min(cz);
                        }
                    }
                }
                if level_below_top && deep > worst.1 {
                    worst = (i, deep);
                }
            }
        }
    }
    (worst.0, worst.1, refused)
}

#[test]
fn cut_above_requires_proof_on_the_second_level_under_carried_stock() {
    let (a, e) = (Point2::new(0.1, -22.0), Point2::new(-7.9, -8.0));
    for (carried, stepdown) in [(5.0, 2.0), (1.0, 3.0)] {
        let p = params(carried, stepdown, Entry3D::Ramp, None, 0.1);
        assert!(cut_above(&p, &[], a, e, 0.0), "carried {carried}, step {stepdown}: Top Z is the first level");
        assert!(
            !cut_above(&p, &[], a, e, -stepdown),
            "carried {carried}, step {stepdown}: second level must require proof from the level above"
        );
    }
}

#[test]
fn keep_down_second_level_under_carried_stock_never_cuts_deeper_than_one_stepdown() {
    for (carried, stepdown, entry, transition, lead) in [
        (5.0, 2.0, Entry3D::Ramp, None, 0.1),
        (1.0, 3.0, Entry3D::Ramp, None, 0.1),
        (5.0, 2.0, Entry3D::Plunge, Some(Entry3D::Ramp), 2.0),
        (5.0, 2.0, Entry3D::Plunge, Some(Entry3D::Helix), 2.0),
    ] {
        let p = params(carried, stepdown, entry, transition, lead);
        let (at, deep, refused) = deepest_below_top(&p);
        assert!(
            refused || deep <= stepdown + 0.05,
            "carried {carried}, step {stepdown}, {entry:?}/{transition:?}: move {at} cuts {deep:.3} mm deep (> {stepdown:.3})"
        );
        let tp = contour(&pocket_with_island(), &p).expect("contour");
        assert!(
            refused || deep <= stepdown + 0.05 || tp.notes.iter().any(|n| n.contains(UNCUT_ABOVE)),
            "expected lift note or refusal"
        );
    }
}
