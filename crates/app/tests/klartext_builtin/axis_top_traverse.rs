//! #5769: the live first-traverse recheck reads the entry order of the
//! script that writes the program. The Klartext post retracts with
//! `M140 MB MAX`, stops for the operator's check, makes the first X/Y
//! traverse at the top of the tool axis and descends in the column of the
//! start point (`traverseAtAxisTop`), so a clamp far from that column and
//! over the clearance height does not hold its post. A clamp in the column
//! does, and so does the same far clamp under a script that traverses at
//! the clearance height.
//!
//! Provenance: our own fixtures on the synthetic job of the parent file;
//! no vendor material.
//! Gate map: covers app::operation (first_traverse_live, first_traverse_entry),
//! app::posting, post::dialect, assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{GenerateOperation, History, TagFixture};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::generated_contour_and_face;

/// The clearance height of both operations is Z 25; the clamp tops out at Z 30.
const CLAMP_TOP: f64 = 30.0;
const HELD: &str = "under the fixture top at Z30.000";

fn clamp(world: &World, history: &mut History, name: &str, min: Point3, max: Point3) {
    let clamp = model::spawn(world, name);
    model::set_facets(world, &clamp, cube(min, max).facets.to_vec().into());
    model::set_rev(world, &clamp, 1);
    history.execute(world, TagFixture::new(world, name, None).expect("tagged"));
}

/// A clamp far off the stock (60 x 60 x 20) and off every move.
fn far_clamp(world: &World, history: &mut History) {
    clamp(world, history, "Clamp1", Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, CLAMP_TOP));
}

fn regenerate(world: &World, history: &mut History) {
    for op in ["Face1", "Contour1"] {
        history.execute(world, GenerateOperation::new(world, op).expect("regenerate"));
    }
}

fn program(world: &World, what: &str) -> String {
    posting::post_setup_unwritten(world).unwrap_or_else(|e| panic!("{what} must post: {e}")).program
}

/// The first X/Y traverse of each section runs at the top of the tool
/// axis after the operator's check, not at Z 25: the far clamp at Z 30
/// leaves the 119-line program as it is, mounted after the generation and
/// at a new generation.
#[test]
fn a_far_clamp_over_the_clearance_height_posts_where_the_script_traverses_at_the_axis_top() {
    let world = generated_contour_and_face();
    let bare = program(&world, "the bare job");
    assert_eq!(bare.lines().count(), 119, "{bare}");
    let blocks: Vec<&str> = bare.lines().collect();
    let retracts: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].ends_with("TOOL CALL 1 Z S3500")).collect();
    assert_eq!(retracts.len(), 2, "one tool call for each operation:\n{bare}");
    for call in retracts {
        let entry: Vec<&str> = blocks[call + 1..].iter().map(|b| b.split_once(' ').map_or("", |(_, w)| w)).filter(|w| !w.starts_with(';')).take(7).collect();
        assert_eq!(entry[0], "L M140 MB MAX", "{entry:?}");
        assert_eq!(entry[1], "M0", "{entry:?}");
        let xy = entry.iter().position(|w| w.starts_with("L X")).expect("the first X/Y traverse");
        assert!(!entry[..=xy].iter().any(|w| w.contains(" Z") || w.starts_with("L Z")), "no Z word before or in the first X/Y traverse: {entry:?}");
        assert!(entry[xy + 1].starts_with("L Z"), "then the descent: {entry:?}");
    }

    let mut history = History::default();
    far_clamp(&world, &mut history);
    assert_eq!(program(&world, "the job with a far clamp mounted after the generation"), bare);
    regenerate(&world, &mut history);
    assert_eq!(program(&world, "the job generated with the far clamp"), bare);
}

/// The descent runs in the column of the start point: a clamp that stands
/// in that column over the clearance height holds the post by name.
#[test]
fn a_clamp_in_the_start_column_still_holds_the_post_that_traverses_at_the_axis_top() {
    let world = generated_contour_and_face();
    let face = model::find_by_name(&world, "Face1").expect("op");
    let start = model::toolpath_of(&world, &face).expect("cached path").path.start().expect("a start");
    let tool = model::find_by_name(&world, "EM-0600-4FL").and_then(|t| model::tool_of(&world, &t)).expect("tool");
    let (flute, column) = (tool.diameter * 0.5, tool.diameter.max(tool.shank_d).max(tool.holder_d) * 0.5);
    assert!(column > flute + 1.0, "the holder is wider than the flute: {flute} / {column}");
    // Beside the start, on the side away from the stock (X and Y -30..30):
    // clear of the flute, so no move strikes it, and under the holder.
    let gap = (flute + column) * 0.5;
    let away = if start.x < 0.0 { -1.0 } else { 1.0 };
    let (near, far) = (start.x + away * gap, start.x + away * (gap + 10.0));
    for (shift, held) in [(0.0, true), (away * column, false)] {
        let world = generated_contour_and_face();
        let mut history = History::default();
        let (x0, x1) = (near.min(far) + shift, near.max(far) + shift);
        clamp(&world, &mut history, "Clamp1", Point3::new(x0, start.y - 5.0, 0.0), Point3::new(x1, start.y + 5.0, CLAMP_TOP));
        match posting::post_setup_unwritten(&world) {
            Err(err) if held => assert!(err.contains("Face1: ") && err.contains(HELD), "{err}"),
            Ok(_) if !held => {}
            other => panic!("shift {shift}: held {held}, but {:?}", other.map(|p| p.program)),
        }
    }
}

/// The order is the writing script's, and only a shipped post is taken at
/// its declaration. Under the Klartext mount the shipped text given at
/// post time writes the program; a copy that declares nothing, and a
/// user's edited copy that still declares it, are read at the clearance
/// height and the far clamp holds both operations.
#[test]
fn a_script_given_at_post_time_is_read_at_its_own_entry_order() {
    let world = generated_contour_and_face();
    let bare = program(&world, "the bare job");
    let mut history = History::default();
    far_clamp(&world, &mut history);
    let shipped = posting::builtin_post_text(super::POST).expect("heidenhain-klartext.cps");
    let declaration = "traverseAtAxisTop = true;";
    assert_eq!(shipped.matches(declaration).count(), 1, "the shipped post declares its entry order");
    let out = std::env::temp_dir().join(format!("camcraft_axis_top_{}.h", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let posted = posting::post_script(&world, &out, shipped).unwrap_or_else(|e| panic!("the shipped text posts: {e}"));
    assert_eq!(posted.program, bare);
    let _ = std::fs::remove_file(&out);

    let undeclared = shipped.replace(declaration, "");
    let edited = format!("{shipped}\n// a user's edit\n");
    for (what, text) in [("a copy that declares nothing", &undeclared), ("a user's edited copy", &edited)] {
        let err = posting::post_script(&world, &out, text).map(|p| p.program).expect_err(what);
        assert!(!out.exists(), "{what}: a refused post writes nothing");
        for op in ["Face1", "Contour1"] {
            assert!(err.contains(&format!("{op}: ")), "{what}, {op}: {err}");
        }
        assert!(err.contains(HELD), "{what}: {err}");
    }
}
