//! How a hole pattern posts on this control, in the two shapes the stream can
//! arrive in. The drilling mode is modal and every block from it to `G80` that
//! states X, Y, Z, R, A, B or C machines the hole it names (Brother
//! TC-31A/…/S2A NC programming manual 5.3.4, 5.3.5), while `G80`, `G00`-`G03`,
//! `M06` and `G100` all cancel it (5.4.20 Note 1).
//!
//!   * The generator walks the tool between the holes (the hop, the traverse, the
//!     descent) - then each hole gets its own cycle block, the rapids are posted as
//!     the stream says, and the traverse stands above the R plane. That is the
//!     house hop law (#994) and the shape the app's own drill operations produce.
//!   * The stream hands the holes over back to back - then the post seats the
//!     cycle on the section's retract plane and one block carries the whole
//!     pattern with a bare `X… Y…` per further hole (`Z`/`R`/`F` re-stated only
//!     where they change). Locked by the post's own recorded stream, not here:
//!     `crates/post/tests/script_goldens/script_brother_a00.rs`'s `drill_pattern`.
//!
//! Both shapes state the return level on every cycle block: `G98` (the initial
//! point, which is what lets the control do the traverse of a whole group at the
//! seated height) by default, or `G99` (the R plane) when the owner asks for it -
//! and in that mode the post refuses to group, because a repeat would cross to the
//! next hole at drilling depth.
//!
//! Provenance: the machine's own manual for the cycle rules; our own fixtures for
//! the geometry. No vendor post file.
//!
//! Gate map (M4.4): covers post::post, app::posting, app::operation, motion::drilling.
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use std::collections::BTreeMap;
use std::path::PathBuf;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, IDENTITY_Q};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::options::OptionValue;
use camcraft_app::posting;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOP: f64 = 20.0;
const OP: &str = "Drill1";
const TOOL: &str = "DR-0600";

fn post_script() -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/brother-a00.cps"),
    )
    .expect("shipped brother post")
}

/// Three holes on one floor and a fourth, deeper one: the pattern a plate of
/// clearance holes with one counterbore-able corner really is.
fn holes() -> Vec<Hole> {
    let at = |x: f64, y: f64, floor: f64| Hole {
        xy: Point2::new(x, y),
        radius: 3.0,
        entry_z: TOP,
        floor_z: floor,
        through: false,
        stepped: false,
    };
    vec![
        at(0.0, 0.0, TOP - 12.0),
        at(20.0, 0.0, TOP - 12.0),
        at(0.0, 20.0, TOP - 12.0),
        at(20.0, 20.0, TOP - 6.0),
    ]
}

/// `retract` states the operation's retract plane. Stated, the generator walks the
/// tool to it between the holes and the post follows those rapids; unstated, the
/// holes arrive back to back and the post seats the cycle itself.
fn params(retract: Option<f64>) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: retract.map(Height::fixed),
        top_z: Height::fixed(TOP),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.5, // a G82, not a G81
        feed: 300.0,
        plunge_feed: 90.0,
        holes: holes(),
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

fn world(retract: Option<f64>) -> World {
    let world = new_world();
    let mut history = History::default();
    let tool = catalog()
        .into_iter()
        .find(|(name, _)| *name == TOOL)
        .map(|(_, t)| t)
        .expect("catalog DR-0600");
    history.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    // The stock is the source: a drill cuts into rough stock, and the verifier
    // has no finished model to gouge. 60 x 60, z -10 .. TOP, so every hole of
    // `holes()` is well inside it.
    let at = Location { pos: Point3::new(-10.0, -10.0, -10.0), rot: IDENTITY_Q };
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: TOP + 10.0 }, at).expect("stock"));
    history.execute(
        &world,
        CreateOperation::new(&world, OP, TOOL, SrcRef::Stock, params(retract)).expect("create drill"),
    );
    history.execute(&world, GenerateOperation::new(&world, OP).expect("generate drill"));
    world
}

fn posted(retract: Option<f64>, extra: Option<&BTreeMap<String, OptionValue>>) -> Vec<String> {
    let world = world(retract);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("camcraft-pattern-{}-{nonce}.nc", std::process::id()));
    let script = post_script();
    let posted = posting::post_script_with_script_options(&world, &path, &script, extra).expect("posts");
    let _ = std::fs::remove_file(&path);
    posted.program.lines().map(|l| l.trim().to_string()).collect()
}

/// The numeric value of the first word starting with `letter` on this line.
fn num(line: &str, letter: char) -> Option<f64> {
    line.split_whitespace()
        .find(|w| w.starts_with(letter))
        .and_then(|w| w[1..].parse::<f64>().ok())
}

/// The Z of the last `G00 Z` block written before `at`.
fn seat_z_before(lines: &[String], at: usize) -> Option<f64> {
    (0..at)
        .rev()
        .find_map(|i| if lines[i].split_whitespace().any(|w| w == "G00") { num(&lines[i], 'Z') } else { None })
}

#[test]
fn a_pattern_walks_between_its_holes_at_the_hop_and_never_at_the_r_plane() {
    // The generator writes the hop, the traverse and the descent between the holes
    // of a pattern, so the first rapid leaving a hole ends its group (#994) and the
    // program never crosses at the R plane the hole is drilled from. (The other
    // shape - a stream that hands the holes over back to back, so the post seats the
    // cycle itself and one block carries the whole pattern - is locked by the post's
    // own recorded stream: script_brother_a00::drill_pattern.)
    let lines = posted(Some(TOP + 2.0), None);
    let cycles: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].split_whitespace().any(|w| w == "G82"))
        .collect();
    assert_eq!(cycles.len(), 4, "one cycle block per hole, as the stream walks them: {lines:#?}");
    for &i in &cycles {
        assert!(lines[i].split_whitespace().any(|w| w == "G98"), "the return level is stated: {:?}", lines[i]);
        let r = num(&lines[i], 'R').expect("the cycle states its R plane");
        if i > cycles[0] {
            let seat = seat_z_before(&lines, i).expect("the traverse into this hole is stated");
            assert!(seat > r, "the tool crosses to a hole at {seat}, above its R plane {r}: {lines:#?}");
        }
    }
}

#[test]
fn the_r_point_return_level_posts_one_cycle_per_hole_seated_at_the_hop() {
    // G99 brings the tool back to the R plane after every hole, so a repeat would
    // cross to the next hole at drilling height. The post must not group then: one
    // block per hole, each with the traverse seated above R.
    let ov = BTreeMap::from([("cycleReturn".to_string(), OptionValue::Str("R".into()))]);
    let lines = posted(None, Some(&ov));
    let cycles: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].split_whitespace().any(|w| w == "G82"))
        .collect();
    assert_eq!(cycles.len(), 4, "one cycle block per hole: {lines:#?}");
    for (n, &i) in cycles.iter().enumerate() {
        assert!(
            lines[i].split_whitespace().any(|w| w == "G99"),
            "G99 is stated: {:?}",
            lines[i]
        );
        let r = num(&lines[i], 'R').expect("the cycle states its R plane");
        if n > 0 {
            let seat = seat_z_before(&lines, i).expect("the traverse is seated");
            assert!(seat > r, "hole {n} is entered from {seat}, above its R plane {r}: {lines:#?}");
        }
    }
    // No bare repeat block exists in this shape.
    assert!(
        !lines.iter().any(|l| l.starts_with('X') && !l.contains("G8")),
        "no modal repeat in the R-point mode: {lines:#?}"
    );
}
