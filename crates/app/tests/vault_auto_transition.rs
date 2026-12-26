//! #9290: a Circular vault with Pass start Auto, through the application:
//! create, generate, post. With a Helix transition, also with stock over
//! Top Z, no feed cuts more than one stepdown. The whole table of the issue is
//! in `camcraft-motion` (`holes::circular_vault_transition`).
//! Provenance: the job of the issue (60 x 60 x 20 block, R20 vault,
//! EM-1000-4FL), with no part model; no vendor material.
//!
//! Gate map: covers app::operation::generate (Circular vault, Auto).

use camcraft_app::cl::{ArcPlane, Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::links::Link;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};
use serde_json::json;

const TOOL: &str = "EM-1000-4FL";
const TOP: f64 = 20.0;
/// The pitch of the height grid, mm, and its cells on each side.
const CELL: f64 = 0.5;
const HALF: i32 = 41;

fn params(entry: &str, transition: Option<Entry3D>, helix: f64) -> OpParams {
    let c = json!({
        "center": [0.0, 0.0], "radius": 20.0, "vault": true, "stepover": 4.0,
        "stock_to_leave": 0.0, "clearance_z": 35.0, "top_z": TOP, "bottom_z": 8.0,
        "stepdown": 2.0, "feed": 800.0, "plunge_feed": 200.0, "climb": true,
        "entry": entry, "helix_radius": helix,
    });
    let mut p = project::params_from_json(&json!({ "circular": c })).expect("Circular parameters");
    let OpParams::Circular { links, .. } = &mut p else { panic!("a Circular") };
    links.approach.plunge_height = 5.0;
    links.transition = transition;
    p
}

/// The moves of the job, which posts, and the notes of its path.
fn posted(params: OpParams, over: f64) -> (Vec<Move>, Vec<String>) {
    let what = format!("{params:?}");
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: TOP + over };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Stock, params).expect("create"));
    let command = GenerateOperation::new(&world, "C1").expect("generate");
    h.execute(&world, command);
    posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("the job does not post: {e}\n{what}"));
    let op = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &op).expect("path");
    (tp.path.moves.clone(), tp.path.notes.clone())
}

/// Points of a move at most 0.25 mm apart, both ends included.
fn samples(m: &Move) -> Vec<[f64; 3]> {
    let dz = m.to.z - m.from.z;
    let steps = |len: f64| (len.hypot(dz) / 0.25).ceil().max(1.0) as usize;
    let Some(arc) = m.arc.filter(|a| a.plane == ArcPlane::Xy) else {
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let n = steps(dx.hypot(dy));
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
    let n = steps(r * sweep);
    (0..=n)
        .map(|i| i as f64 / n as f64)
        .map(|t| {
            let (s, c) = (a0 + sweep * t).sin_cos();
            [cx + r * c, cy + r * s, m.from.z + dz * t]
        })
        .collect()
}

/// The most standing stock at one point of a feed, mm.
fn deepest(moves: &[Move], stock_top: f64) -> f64 {
    let side = (2 * HALF + 1) as usize;
    let mut h = vec![stock_top; side * side];
    let r = 4.95;
    let reach = |v: f64| (((v - r) / CELL).ceil() as i32).max(-HALF)..=(((v + r) / CELL).floor() as i32).min(HALF);
    let mut most = 0.0_f64;
    for m in moves {
        for [x, y, z] in samples(m) {
            for j in reach(y) {
                for i in reach(x) {
                    if (f64::from(i) * CELL - x).hypot(f64::from(j) * CELL - y) > r {
                        continue;
                    }
                    let cell = &mut h[(j + HALF) as usize * side + (i + HALF) as usize];
                    if m.kind != MoveKind::Rapid {
                        most = most.max(*cell - z);
                    }
                    *cell = cell.min(z);
                }
            }
        }
    }
    most
}

/// Group 1 of the issue, for each link between the levels. With Keep down the
/// first helix of a ring started at the level above: 3.07 to 3.15 mm deep.
#[test]
fn a_posted_auto_vault_with_a_helix_transition_cuts_one_stepdown() {
    for (entry, helix) in [("plunge", 1.0), ("plunge", 2.0), ("ramp", 1.0), ("ramp", 2.0), ("helix", 1.0)] {
        for level in [Link::Clearance, Link::KeepDown] {
            for over in [0.0, 3.0] {
                let mut p = params(entry, Some(Entry3D::Helix), helix);
                let OpParams::Circular { links, .. } = &mut p else { panic!("a Circular") };
                links.level = level;
                let (moves, _) = posted(p, over);
                let d = deepest(&moves, TOP + over);
                assert!(d > 1.0, "the path cuts the stock");
                assert!(d <= 2.0 + 1e-3, "{entry}, helix radius {helix}, {level:?}, {over} mm over Top Z: {d:.3} mm deep");
            }
        }
    }
}

/// Group 2 of the issue: stock 3 mm over Top Z, with no transition. No feed
/// cuts more than the first level that the note names.
#[test]
fn a_posted_auto_vault_under_high_stock_cuts_what_its_note_names() {
    let (moves, notes) = posted(params("plunge", None, 1.0), 3.0);
    assert!(notes.iter().any(|n| n.contains("first level engages 2.000 mm")), "{notes:?}");
    let d = deepest(&moves, TOP + 3.0);
    assert!(d <= 2.0 + 1e-3, "a feed cuts {d:.3} mm, the note names 2.000 mm");
}
