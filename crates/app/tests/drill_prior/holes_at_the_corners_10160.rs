//! #10160: Setup1 reams, taps or thread-mills four holes near the corners, through the block of 100 x 40 x 30. The middle of the block
//! stands, so a place 30 beside is on that one block, and a hop there is clear.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.
//!
//! Gate map (#10160): covers app::rest (reach_box, cut_reading, one_part).

use camcraft_app::cl::ThreadHand;
use camcraft_app::drilling::{CycleChoice, Hole};

use super::*;

const CORNERS: [(f64, f64); 4] = [(-42.0, -14.0), (42.0, -14.0), (42.0, 14.0), (-42.0, 14.0)];

#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Reamer,
    Tap,
    ThreadMill,
}

/// `at` through the block and down to `floor`, for a tool of that radius.
fn through(at: &[(f64, f64)], radius: f64, floor: f64) -> Vec<Hole> {
    at.iter().map(|(x, y)| Hole { xy: Point2::new(*x, *y), radius, entry_z: 30.0, floor_z: floor, through: true, stepped: false }).collect()
}

/// The holes `at` of Setup1: a drill makes them, 3 mm under the block, and then the tool of `by`.
fn holes(d: &mut Doc, by: By, at: &[(f64, f64)]) {
    let bore = if by == By::Reamer { 2.9 } else { crate::thread_support::R_M8 };
    let drilled = |radius: f64, floor: f64, how: CycleChoice| {
        let mut params = drill(0.0, 35.0, 3.0);
        if let OpParams::Drill { holes, top_z, cycle, .. } = &mut params {
            (*holes, *top_z, *cycle) = (through(at, radius, floor), Height::fixed(35.0), how);
        }
        params
    };
    let long = |name: &str| Tool { flute_len: 60.0, ..catalog_tool(name) };
    let (tool, params) = match by {
        By::Reamer => (long("RM-0600"), drilled(3.0, 0.0, CycleChoice::Ream)),
        By::Tap => (long("TAP-M8"), drilled(bore, 0.0, CycleChoice::Tap)),
        By::ThreadMill => {
            let mut params = crate::thread_support::thread(bore, None, ThreadHand::Right, true);
            if let OpParams::Thread { holes, clearance_z, top_z, .. } = &mut params {
                (*holes, *clearance_z, *top_z) = (through(at, bore, 0.0), Height::fixed(55.0), Height::fixed(35.0));
            }
            (long("TM-0600-P125"), params)
        }
    };
    d.activate("Setup1");
    let w = &d.world;
    d.history.execute(w, AddTool::new(w, "Long", Tool { diameter: 2.0 * bore, ..long("DR-0600") }).expect("drill"));
    d.history.execute(w, AddTool::new(w, "Second", tool).expect("tool"));
    d.add("Bores", "Long", SrcRef::Entity("part".into()), drilled(bore, -3.0, CycleChoice::Drill));
    d.add("Holes", "Second", SrcRef::Entity("part".into()), params);
    // The bore of a thread reads the thread that comes after it.
    ["Bores", "Holes"].into_iter().for_each(|op| d.generate(op));
    d.activate("Setup2");
}

/// Is the hop of Setup2 along Y-35 held? Its slot is on the first block, and copy 2 of the slot is `beside` it. `narrow`: Setup1 also cuts
/// the block to 20 wide.
fn held((by, at): (By, &[(f64, f64)]), narrow: bool, from: StockSource, beside: f64) -> bool {
    let what = format!("{by:?}-{}-{narrow}-{from:?}-{beside}", at.len());
    let mut d = block(narrow, from);
    trimmed_by(narrow).iter().for_each(|op| d.generate(op));
    holes(&mut d, by, at);
    d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
    let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
    folder_of(&mut d, "Slot", 2, beside);
    ["Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
    for ahead in ["Bores", "Holes", "Slot"] {
        assert_eq!(answer(&d, ahead, &format!("{what}-{ahead}")).0, vec![], "{what}, {ahead}");
    }
    let (warnings, posted) = answer(&d, "Drill1", &what);
    assert_eq!(warnings.is_empty(), posted.is_ok(), "{what}: {warnings:?}, {posted:?}");
    !warnings.is_empty()
}

/// 30 beside is on the one block that is 40 wide. 45 beside, a second one can stand, and 30 beside too where the block was cut to 20.
fn leave_one_block(by: By) {
    let mut wrong = Vec::new();
    for from in [StockSource::FromPrevious, StockSource::Own] {
        for (narrow, beside, want) in [(false, 30.0, false), (false, 45.0, true), (true, 30.0, true)] {
            if held((by, &CORNERS), narrow, from, beside) != want {
                wrong.push(format!("{by:?}, {from:?}, {beside} beside, cut narrow {narrow}: held {}", !want));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn reamed_holes_near_the_corners_leave_one_block() {
    leave_one_block(By::Reamer);
}

#[test]
fn tapped_holes_near_the_corners_leave_one_block() {
    leave_one_block(By::Tap);
}

#[test]
fn thread_milled_holes_near_the_corners_leave_one_block() {
    leave_one_block(By::ThreadMill);
}

/// Two rows of holes from end to end: with the holder, their boxes have the whole block in them. No box alone has it, so each one counts. The
/// first hole is the same as in the jobs that post.
#[test]
fn two_rows_of_reamed_holes_leave_no_proof() {
    let rows: Vec<(f64, f64)> = [-14.0, 14.0].iter().flat_map(|y| [-42.0, -25.0, -8.0, 8.0, 25.0, 42.0].map(|x| (x, *y))).collect();
    assert_eq!(rows[0], CORNERS[0]);
    for from in [StockSource::FromPrevious, StockSource::Own] {
        assert!(held((By::Reamer, &rows), false, from, 30.0), "{from:?}");
    }
}
