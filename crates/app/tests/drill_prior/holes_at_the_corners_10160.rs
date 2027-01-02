//! #10160: Setup1 reams, taps or thread-mills four holes near the corners, through the block of 100 x 40 x 30. The middle of the block
//! stands, so a place 30 beside is on that one block, and a hop there is clear. The same with a cutter whose head is wider than its neck: a
//! counterbore in the holes, and a T-slot cutter in one slot.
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
    /// A head of 8 mm on a neck of 5 mm, in a holder that is so wide.
    Counterbore(u32),
    /// One slot along X in the middle, from the end at X- to X30, and the undercut in it, with a holder that is so wide. It has no holes.
    TSlot(u32),
}

/// `at` through the block and down to `floor`, for a tool of that radius.
fn through(at: &[(f64, f64)], radius: f64, floor: f64) -> Vec<Hole> {
    at.iter().map(|(x, y)| Hole { xy: Point2::new(*x, *y), radius, entry_z: 30.0, floor_z: floor, through: true, stepped: false }).collect()
}

/// The two operations of Setup1. For the holes `at`, a drill makes them, 3 mm under the block, and then the tool of `by` goes in.
fn first(d: &mut Doc, by: By, at: &[(f64, f64)]) -> [&'static str; 2] {
    if let By::TSlot(holder) = by {
        return undercut_to_x30(d, f64::from(holder));
    }
    let bore = if matches!(by, By::Tap | By::ThreadMill) { crate::thread_support::R_M8 } else { 2.9 };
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
        By::Counterbore(_) | By::TSlot(_) => {
            let holder_d = if let By::Counterbore(holder) = by { f64::from(holder) } else { 0.0 };
            let headed = Tool { diameter: 8.0, flute_len: 40.0, shank_d: 5.0, shank_len: 20.0, holder_d, ..catalog_tool("CB-1100") };
            (headed, drilled(4.0, 0.0, CycleChoice::Auto))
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
    ["Bores", "Holes"]
}

/// The slot for the neck, 10 mm wide, and the undercut of 14 mm. The two go down to the table and end in the block.
fn undercut_to_x30(d: &mut Doc, holder: f64) -> [&'static str; 2] {
    d.activate("Setup1");
    undercut(d, 0.0, (30.0, 0.0), 14.0, holder);
    for name in ["Neck", "Under"] {
        let w = &d.world;
        let mut params = model::operation_of(w, &model::find_by_name(w, name).expect("op")).expect("op").params;
        match &mut params {
            OpParams::Slot { b, .. } => b.x = 30.0,
            OpParams::SlotUndercut(under) => under.b.x = 30.0,
            _ => unreachable!("{name}"),
        }
        d.history.execute(w, EditOperationParams::new(w, name, params).expect("params"));
        d.generate(name);
    }
    d.activate("Setup2");
    ["Neck", "Under"]
}

/// The model at the end of the block, past the undercut.
fn short_part(d: &mut Doc) {
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("the model"));
    let part = camcraft_app::geometry::cube(Point3::new(40.0, -5.0, 0.0), Point3::new(50.0, 5.0, 6.0));
    d.history.execute(w, ImportModel::from_mesh("part", part));
}

/// Is the hop of Setup2 along Y-35 held? Its slot is on the first block, and copy 2 of the slot is `beside` it. `narrow`: Setup1 also cuts
/// the block to 20 wide.
fn held((by, at): (By, &[(f64, f64)]), narrow: bool, from: StockSource, beside: f64) -> bool {
    let what = format!("{by:?}-{}-{narrow}-{from:?}-{beside}", at.len());
    let mut d = block(narrow, from);
    if matches!(by, By::TSlot(_)) {
        short_part(&mut d);
    }
    trimmed_by(narrow).iter().for_each(|op| d.generate(op));
    let [one, two] = first(&mut d, by, at);
    d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
    let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
    folder_of(&mut d, "Slot", 2, beside);
    ["Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
    for ahead in [one, two, "Slot"] {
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

#[test]
fn counterbored_holes_near_the_corners_leave_one_block() {
    leave_one_block(By::Counterbore(20));
}

/// Three pairs of holes. Between two pairs the block stands with a holder of 20 mm. One of 50 mm goes over all of it, and the head and the
/// neck are the same.
#[test]
fn the_holder_of_a_counterbore_counts() {
    let pairs: Vec<(f64, f64)> = [-42.0, 0.0, 42.0].iter().flat_map(|x| [-14.0, 14.0].map(|y| (*x, y))).collect();
    for from in [StockSource::FromPrevious, StockSource::Own] {
        for (holder, want) in [(20, false), (50, true)] {
            assert_eq!(held((By::Counterbore(holder), &pairs), false, from, 30.0), want, "{from:?}, a holder of {holder}");
        }
    }
}

/// A T-slot cutter has no traverse in its path, so it has one box, as before #10160. Behind an own stock, a holder as wide as the head
/// leaves the two sides of the block, and one of 50 mm leaves nothing. A carried stock has no proof after such a cutter (#9809), so each job
/// there stays held.
#[test]
fn an_undercut_in_the_middle_leaves_one_block_and_its_holder_counts() {
    for (holder, narrow, beside, want) in [(10, false, 30.0, false), (50, false, 30.0, true), (10, false, 45.0, true), (10, true, 30.0, true)] {
        let what = format!("a holder of {holder}, {beside} beside, cut narrow {narrow}");
        assert_eq!(held((By::TSlot(holder), &[]), narrow, StockSource::Own, beside), want, "{what}");
        assert!(held((By::TSlot(holder), &[]), narrow, StockSource::FromPrevious, beside), "carried, {what}");
    }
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
