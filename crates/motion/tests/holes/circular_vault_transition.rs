//! #9290: a Circular vault with Pass start Auto cuts at most one stepdown
//! with a Helix transition and with stock over Top Z. No helix goes under the bowl of the outer rings. The judge
//! reads a true XY height grid, so a helix that is off the centre counts
//! only where its own disc goes.
//! Provenance: the job of the issue (R20 vault, D10, stepover 4, stepdown
//! 2); our own height-grid judge; no vendor material.
//!
//! Gate map: covers motion::machining2d::circular (vault, Auto).

use camcraft_motion::cl::{ArcPlane, Move, MoveKind};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{CircularParams, PassStart, circular};

const TOP: f64 = 20.0;
const EPS: f64 = 1e-3;
/// The pitch of the height grid, mm.
const CELL: f64 = 0.25;
/// Cells on each side of the centre: past the rim at 20 mm.
const HALF: i32 = 82;

fn job(entry: Entry3D, transition: Option<Entry3D>, helix: f64, over: f64) -> CircularParams {
    let mut links = Links { transition, ..Links::PLANAR };
    links.approach.plunge_height = 5.0;
    links.approach.stock_top = Some(TOP + over);
    if over > 0.0 {
        links.approach.material_top = Some(TOP + over);
    }
    CircularParams {
        center: Point2::new(0.0, 0.0),
        radius: 20.0,
        bottom_z: 8.0,
        top_z: TOP,
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown: 2.0,
        clearance_z: 30.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        vault: true,
        pass_start: PassStart::Auto,
        entry,
        helix_radius: helix,
        links,
    }
}

/// Points of a move at most 0.2 mm apart, both ends included.
fn samples(m: &Move) -> Vec<[f64; 3]> {
    let dz = m.to.z - m.from.z;
    let Some(arc) = m.arc.filter(|a| a.plane == ArcPlane::Xy) else {
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let n = (dx.hypot(dy).hypot(dz) / 0.2).ceil().max(1.0) as usize;
        return (0..=n)
            .map(|i| i as f64 / n as f64)
            .map(|t| [m.from.x + dx * t, m.from.y + dy * t, m.from.z + dz * t])
            .collect();
    };
    let (cx, cy) = (arc.center.x, arc.center.y);
    let r = (m.from.x - cx).hypot(m.from.y - cy);
    let a0 = (m.from.y - cy).atan2(m.from.x - cx);
    let mut sweep = (m.to.y - cy).atan2(m.to.x - cx) - a0;
    if arc.ccw && sweep <= 1e-12 {
        sweep += std::f64::consts::TAU;
    } else if !arc.ccw && sweep >= -1e-12 {
        sweep -= std::f64::consts::TAU;
    }
    let n = ((r * sweep).hypot(dz) / 0.2).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| i as f64 / n as f64)
        .map(|t| {
            let (s, c) = (a0 + sweep * t).sin_cos();
            [cx + r * c, cy + r * s, m.from.z + dz * t]
        })
        .collect()
}

/// What a path does to the block.
#[derive(Debug, Default)]
struct Cut {
    /// The most standing stock at one point of a feed, mm.
    deepest: f64,
    at: [f64; 3],
    /// How far a feed goes under the bowl, mm.
    under: f64,
    /// The most stock at one point of a rapid, mm.
    rapid: f64,
}

fn read(p: &CircularParams, moves: &[Move]) -> Cut {
    let side = (2 * HALF + 1) as usize;
    let mut h = vec![p.links.approach.stock_top.unwrap_or(p.top_z); side * side];
    let r = 0.5 * p.tool_diameter - 0.05;
    let mut cut = Cut::default();
    let reach = |v: f64| {
        let lo = (((v - r) / CELL).ceil() as i32).max(-HALF);
        let hi = (((v + r) / CELL).floor() as i32).min(HALF);
        lo..=hi
    };
    for m in moves {
        for [x, y, z] in samples(m).into_iter().map(|[x, y, z]| [x - p.center.x, y - p.center.y, z]) {
            for j in reach(y) {
                for i in reach(x) {
                    let (cx, cy) = (f64::from(i) * CELL, f64::from(j) * CELL);
                    if (cx - x).hypot(cy - y) > r {
                        continue;
                    }
                    let cell = &mut h[(j + HALF) as usize * side + (i + HALF) as usize];
                    let bite = *cell - z;
                    if bite <= 0.0 {
                        continue;
                    }
                    if m.kind == MoveKind::Rapid {
                        cut.rapid = cut.rapid.max(bite);
                    } else if bite > cut.deepest {
                        (cut.deepest, cut.at) = (bite, [x, y, z]);
                    }
                    cut.under = cut.under.max(p.bowl_z(cx.hypot(cy)) - z);
                    *cell = z;
                }
            }
        }
    }
    cut
}

/// Each row of `rows` cuts at most `limit`, and no rapid meets stock. All
/// rows are named in one failure.
fn within(limit: f64, rows: Vec<(String, CircularParams)>) {
    let mut bad = Vec::new();
    for (name, p) in rows {
        let c = match circular(&Region::empty(), &p) {
            Ok(path) => read(&p, &path.moves),
            Err(why) => {
                // A helix wider than the stepover can cross the next ring.
                let why = format!("{why:?}");
                assert!(p.helix_radius * 2.0 > p.stepover, "{name}: {why:.200}");
                assert!(why.contains("crosses the descent of an earlier ring"), "{name}: {why:.200}");
                continue;
            }
        };
        if c.deepest > limit + EPS || c.rapid > EPS || c.under > EPS {
            bad.push(format!("{name}: {c:?}"));
        }
    }
    assert!(bad.is_empty(), "over {limit} mm:\n{}", bad.join("\n"));
}

/// Group 1 of the issue, with its controls, at three plunge heights: a
/// helix that starts low over the last level meets the core beside it.
#[test]
fn a_helix_transition_of_an_auto_vault_cuts_one_stepdown() {
    let mut rows = Vec::new();
    for (entry, name) in [(Entry3D::Plunge, "plunge"), (Entry3D::Helix, "helix"), (Entry3D::Ramp, "ramp")] {
        for radius in [1.0, 2.0, 4.0] {
            for height in [5.0, 0.5, 0.0] {
                for level in [Link::Clearance, Link::KeepDown] {
                    let mut p = job(entry, Some(Entry3D::Helix), radius, 0.0);
                    p.links.approach.plunge_height = height;
                    p.links.level = level;
                    rows.push((format!("{name} radius {radius} height {height} {level:?}"), p));
                }
            }
        }
    }
    within(2.0, rows);
}

/// Group 2 of the issue: stock 3 mm over Top Z, which each ring steps.
#[test]
fn stock_over_top_z_is_stepped_on_each_ring_of_an_auto_vault() {
    let rows = [(Entry3D::Plunge, None, 1.0), (Entry3D::Ramp, None, 1.0), (Entry3D::Helix, None, 1.0), (Entry3D::Ramp, Some(Entry3D::Helix), 2.0)]
        .into_iter()
        .map(|(e, t, r)| (format!("{e:?} {t:?} radius {r}"), job(e, t, r, 3.0)))
        .collect();
    within(2.0, rows);
}

/// Entries with no transition, for the bowl and the depth.
#[test]
fn an_auto_vault_with_no_transition_cuts_one_stepdown() {
    let rows = [(Entry3D::Plunge, 1.0), (Entry3D::Helix, 1.0), (Entry3D::Helix, 2.0), (Entry3D::Helix, 4.0), (Entry3D::Ramp, 1.0)]
        .into_iter()
        .map(|(e, r)| (format!("{e:?} radius {r}"), job(e, None, r, 0.0)))
        .collect();
    within(2.0, rows);
}

/// The same law with other settings: a centre off the 1e-6 mm lattice, a
/// finer pitch, a coarse pitch, equal steps, a deeper stepdown, a tool that
/// does not cut at its centre.
#[test]
fn other_settings_keep_one_stepdown_and_the_bowl() {
    type Change = fn(&mut CircularParams);
    let changes: [(&str, Change); 7] = [
        ("off the lattice", |p| p.center = Point2::new(1.0 / 7.0, 10.0 / 3.0)),
        ("fine pitch", |p| (p.links.helix_pitch, p.links.approach.helix_pitch) = (0.5, 0.5)),
        ("coarse pitch", |p| (p.links.helix_pitch, p.links.approach.helix_pitch) = (6.0, 6.0)),
        ("equal steps", |p| p.links.approach.equal_steps = true),
        ("stepdown 1.5", |p| p.stepdown = 1.5),
        ("no centre cut, plunge", |p| {
            p.links.approach.center_cutting = false;
            (p.entry, p.links.transition, p.helix_radius) = (Entry3D::Plunge, None, 1.5);
        }),
        ("no centre cut, ramp", |p| {
            p.links.approach.center_cutting = false;
            p.entry = Entry3D::Ramp;
        }),
    ];
    for (what, change) in changes {
        let mut rows = Vec::new();
        let mut limit = 0.0;
        for (entry, radius) in [(Entry3D::Plunge, 2.0), (Entry3D::Helix, 1.0), (Entry3D::Helix, 4.0), (Entry3D::Ramp, 4.0)] {
            let mut p = job(entry, Some(Entry3D::Helix), radius, 0.0);
            change(&mut p);
            limit = p.stepdown;
            rows.push((format!("{what}: {entry:?} radius {radius}"), p));
        }
        within(limit, rows);
    }
}
