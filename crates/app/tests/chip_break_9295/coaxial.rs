//! #9295 (second pre-review of #9508): the holes of one Auto operation that stand on one axis,
//! from the generator to every shipped post. A shallow hole that Auto drills in one plunge is a
//! canned cycle, and the deeper hole after it with a stated retract is plain moves; with the
//! retract plane at R, 12 posts lost the deeper hole with no message, and the two HEIDENHAIN
//! posts refused the job at every plane.
//!
//! The rule that is pinned: every post that writes the job with no retract stated writes it with
//! one, and each hole of the operation is in the program with its own bottom at its own XY.
//!
//! Provenance: our own fixtures (common::solid_part). No vendor material.

use super::common::solid_part::{cap, circle, plate, plate_cell, rect, walls};
use super::grid::{params, post, posts, world_of, world_on, Job};
use super::hole_reader::each_hole_is_cut;
use super::{holes_of, path};
use camcraft_app::cl::{ChipBreak, CycleKind};
use camcraft_app::commands::{CreatePatternFolder, GenerateOperation, History, SetPatternInstanceEnabled};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Triangle;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::pattern_folder::folders;
use camcraft_app::posting::verify_report;
use camcraft_app::schema::{PatternKind, PatternOrder};
use flecs_ecs::prelude::World;

const RETRACT: f64 = 0.2;

fn job(thick: f64) -> Job {
    Job { tool: "DR-0600", dia: 6.0, thick, r_over: 2.0, bottom: 0.0, cycle: CycleChoice::Auto, peck: 2.0, inch: false }
}

/// The Auto operation over `holes`, with the retract plane `over` the top of the part (`None`:
/// the clearance plane).
fn auto(j: &Job, list: &[Hole], over: Option<f64>, retract: Option<f64>, stated_dwell: f64) -> OpParams {
    let mut p = params(j);
    if let OpParams::Drill { bottom_z, retract_z, holes, chip_break, dwell, .. } = &mut p {
        (*bottom_z, *dwell, *chip_break) = (None, stated_dwell, ChipBreak { retract });
        *retract_z = over.map(|o| Height::fixed(j.thick + o));
        *holes = list.to_vec();
    }
    p
}

/// Post the job of `world` (which takes a retract and says if the machine is the Picomax 55)
/// with every shipped post, with none stated and with a retract: the posts that write it are the
/// same, all 19 mill posts among them, and each hole is in each program.
fn every_post_cuts_each_hole(tag: &str, all: &[(String, String)], world: impl Fn(Option<f64>, bool) -> World) {
    let [plain, stated] = [None, Some(RETRACT)].map(|r| [world(r, false), world(r, true)]);
    let mut wrote = 0;
    for (stem, cps) in all {
        let which = usize::from(stem.starts_with("heidenhain"));
        let run = |w: &World, r: &str| post(w, cps, &format!("axis-{tag}-{r}-{stem}"));
        let Ok(before) = run(&plain[which], "plain") else {
            assert!(run(&stated[which], "stated").is_err(), "{stem}, {tag}: refuses the document either way");
            continue;
        };
        let after = run(&stated[which], "stated").unwrap_or_else(|e| panic!("{stem}, {tag}: posts with no retract stated and refuses with one: {e}"));
        for (program, w) in [(&before, &plain[which]), (&after, &stated[which])] {
            each_hole_is_cut(program, &holes_of(&path(w))).unwrap_or_else(|e| panic!("{stem}, {tag}: {e}\n{program}"));
        }
        assert!(!after.split_whitespace().any(|w| w == "G73"), "{stem}, {tag}: a canned chip-break cycle:\n{after}");
        wrote += 1;
    }
    assert_eq!(wrote, 19, "{tag}: the shipped mill posts");
}

/// A bracket: two plates of 30 x 30 mm, the lower `low` and the upper `up` thick, `gap` apart, on
/// one web at X15 to X25, with a 6 mm hole on X0 Y0 through both.
fn bracket(up: f64, gap: f64, low: f64) -> Vec<Triangle> {
    let (z1, z2, top) = (low, low + gap, low + gap + up);
    let eye = circle((0.0, 0.0), 3.0, 48);
    let (plate, web) = (rect(-15.0, -15.0, 15.0, 15.0), rect(15.0, -15.0, 25.0, 15.0));
    let outline = [(-15.0, -15.0), (15.0, -15.0), (25.0, -15.0), (25.0, 15.0), (15.0, 15.0), (-15.0, 15.0)];
    let mut f = Vec::new();
    for (lo, hi) in [(0.0, z1), (z2, top)] {
        walls(&outline, lo, hi, true, &mut f);
        walls(&eye, lo, hi, false, &mut f);
    }
    walls(&web, z1, z2, true, &mut f);
    for (z, is_top) in [(0.0, false), (z1, true), (z2, false), (top, true)] {
        cap(&plate, Some(&eye), z, is_top, &mut f);
    }
    cap(&web, None, 0.0, false, &mut f);
    cap(&web, None, top, true, &mut f);
    f
}

/// The pre-review's job with nothing typed: Detect holes finds the two eyes of a bracket on one
/// axis, Auto drills the upper one in one plunge and pecks the lower one. Each retract plane.
#[test]
fn each_eye_of_a_detected_two_eye_bracket_is_in_every_program_at_every_retract_plane() {
    let (up, gap, low) = (4.0, 4.0, 12.0);
    let j = job(up + gap + low);
    let typed = [(20.0, 16.0), (12.0, 0.0)].map(|(entry_z, floor_z)| Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z, floor_z, through: true, stepped: false });
    let build = |p: OpParams, picomax: bool| world_on(&j, p, picomax, bracket(up, gap, low), 60.0, Some(45.0)).unwrap_or_else(|e| panic!("{e}"));
    let seed = build(auto(&j, &typed, None, None, 0.0), false);
    let found = operation::detect_holes(&seed, "D1", &auto(&j, &[], None, None, 0.0), None, &SrcRef::Entity("plate".into())).expect("detect");
    let OpParams::Drill { holes, .. } = found.params else { panic!("a Drill") };
    assert_eq!(holes.iter().map(|h| (h.entry_z, h.floor_z)).collect::<Vec<_>>(), [(20.0, 16.0), (12.0, 0.0)], "the upper eye, then the lower one");
    let all = posts();
    for over in [None, Some(2.0), Some(8.0)] {
        let world = |r: Option<f64>, picomax: bool| build(auto(&j, &holes, over, r, 0.0), picomax);
        let t = path(&world(Some(RETRACT), false));
        assert_eq!(t.cycles.iter().map(|c| (c.kind, c.chip_break.retract)).collect::<Vec<_>>(), [(CycleKind::Drill, None), (CycleKind::Peck, Some(RETRACT))]);
        every_post_cuts_each_hole(&format!("eyes-{over:?}"), &all, world);
    }
}

/// Typed holes on one axis: two and three of them, in the orders that put a canned hole before,
/// between and after the pecked ones, with the retract plane at R (where the 12 posts lost a
/// hole) and above it.
#[test]
fn each_hole_of_one_axis_is_in_every_program_in_every_order() {
    // Depths that Auto gives a 6 mm drill: 4 the Drill, 10 and 15 the Peck, 30 the Deep cycle.
    let orders: [&[f64]; 7] = [&[4.0, 15.0], &[15.0, 4.0], &[4.0, 6.0, 15.0], &[4.0, 15.0, 6.0], &[15.0, 4.0, 10.0], &[30.0, 10.0], &[4.0, 30.0, 10.0]];
    let (j, all) = (job(40.0), posts());
    std::thread::scope(|s| {
        for (i, depths) in orders.iter().enumerate() {
            let (j, all) = (&j, &all);
            s.spawn(move || {
                let list: Vec<Hole> = depths.iter().map(|d| Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 40.0, floor_z: 40.0 - d, through: false, stepped: false }).collect();
                for over in [2.0, 8.0] {
                    let world = |r: Option<f64>, picomax: bool| long_drill(j, auto(j, &list, Some(over), r, 0.0), picomax).unwrap_or_else(|e| panic!("{depths:?}: {e}"));
                    every_post_cuts_each_hole(&format!("{i}-{over}"), all, world);
                }
            });
        }
    });
}

/// The plate of [`world_of`] with a long-series drill: the catalog's jobber does not reach 30 mm.
fn long_drill(j: &Job, p: OpParams, picomax: bool) -> Result<World, String> {
    let mut f = Vec::new();
    plate(&rect(-30.0, -30.0, 30.0, 30.0), Some((&circle((0.0, 0.0), 4.0, 48), 0.0)), 0.0, j.thick, &mut f);
    world_on(j, p, picomax, f, 60.0, Some(45.0))
}

/// The shallow hole of the pair with a dwell: as plain moves it would lose the dwell, so the
/// generator refuses it by name. With no dwell, with no retract and alone it generates.
#[test]
fn a_dwell_that_the_program_would_lose_is_refused_by_the_generator_by_name() {
    let j = job(40.0);
    let list = [4.0, 15.0].map(|d| Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 40.0, floor_z: 40.0 - d, through: false, stepped: false });
    let run = |list: &[Hole], retract: Option<f64>, dwell: f64| world_of(&j, auto(&j, list, Some(2.0), retract, dwell), false);
    let why = run(&list, Some(RETRACT), 0.5).expect_err("refused");
    assert!(why.contains("hole 1: it stands on the axis of hole 2") && why.contains("would lose its dwell at the bottom - set the dwell to 0"), "{why}");
    let linuxcnc = super::linuxcnc();
    for (list, retract, dwell) in [(&list[..], Some(RETRACT), 0.0), (&list[..], None, 0.5), (&list[..1], Some(RETRACT), 0.5)] {
        let world = run(list, retract, dwell).expect("a way round");
        let program = post(&world, &linuxcnc, "dwell").expect("posts");
        each_hole_is_cut(&program, &holes_of(&path(&world))).unwrap_or_else(|e| panic!("{e}\n{program}"));
        assert_eq!(program.contains("G82"), dwell > 0.0, "the dwell is in the program where one is stated:\n{program}");
    }
}

/// The copies of a pattern can put two holes on one axis that one copy does not have, and the
/// generator sees one copy. The part has three through holes in a row; the operation pecks the
/// first one and drills the second one a short way, and the copy is one hole on, so the pecked
/// hole of copy 2 follows the shallow hole of copy 1 on its axis (and cuts no metal that the
/// drawn part keeps). Each hole of both copies is in every program; the shallow hole's dwell,
/// which would be lost, is refused by name in `verify` and at the post, with the way round.
#[test]
fn the_copies_of_a_pattern_lose_no_hole_and_no_dwell_on_one_axis() {
    const PITCH: f64 = 20.0;
    let j = job(40.0);
    let list = [(-PITCH, 15.0), (0.0, 4.0)].map(|(x, d)| Hole { xy: Point2::new(x, 0.0), radius: 4.0, entry_z: 40.0, floor_z: 40.0 - d, through: false, stepped: false });
    let patterned = |order: PatternOrder, retract: Option<f64>, seconds: f64, picomax: bool| {
        // The outer wall carries the corners of the cells, so the caps meet it vertex to vertex.
        let edge = [-30.0, -10.0, 10.0, 30.0];
        let outer: Vec<_> = edge.iter().map(|x| (*x, -30.0)).chain(edge.iter().rev().map(|x| (*x, 30.0))).collect();
        let mut f = Vec::new();
        walls(&outer, 0.0, j.thick, true, &mut f);
        for x in [-PITCH, 0.0, PITCH] {
            plate_cell(&rect(x - 10.0, -30.0, x + 10.0, 30.0), Some((&circle((x, 0.0), 4.0, 48), 0.0)), 0.0, j.thick, &mut f);
        }
        let world = world_on(&j, auto(&j, &list, Some(2.0), retract, seconds), picomax, f, 60.0, Some(45.0)).unwrap_or_else(|e| panic!("{e}"));
        let mut h = History::default();
        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: PITCH };
        h.execute(&world, CreatePatternFolder::new(&world, &row, order, &["D1".to_owned()]).expect("folder"));
        h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
        world
    };
    // By part, each copy is a section of its own, and a section keeps its canned hole and its dwell.
    for (order, seconds) in [(PatternOrder::ByTool, 0.0), (PatternOrder::ByTool, 0.5), (PatternOrder::ByPart, 0.5)] {
        let loses = seconds > 0.0 && order == PatternOrder::ByTool;
        let [plain, stated] = [None, Some(RETRACT)].map(|r| [patterned(order, r, seconds, false), patterned(order, r, seconds, true)]);
        let one = holes_of(&path(&plain[0]));
        let copy = one.iter().map(|h| super::hole_reader::Hole { xy: [h.xy[0] + PITCH, h.xy[1]], r: h.r, zs: h.zs.clone() });
        let both: Vec<_> = one.iter().cloned().chain(copy).collect();
        assert_eq!(both[1].xy, both[2].xy, "copy 2 starts on the axis that copy 1 ends on");
        // `verify` says what every post refuses, once, and nothing where nothing is lost.
        for (worlds, lost) in [(&plain, false), (&stated, loses)] {
            for w in worlds {
                let said: Vec<_> = verify_report(w).problems.into_iter().filter(|p| p.contains("plain moves lose")).collect();
                assert_eq!(said.len(), usize::from(lost), "{order:?}, dwell {seconds}: {said:?}");
                assert!(said.iter().all(|p| p.starts_with("D1 (") && p.contains("the hole at X0.000 Y0.000 to Z36.000") && p.contains("lose its dwell at the bottom")), "{said:?}");
            }
        }
        let mut wrote = 0;
        for (stem, cps) in posts() {
            let which = usize::from(stem.starts_with("heidenhain"));
            let Ok(before) = post(&plain[which], &cps, &format!("copies-plain-{stem}")) else { continue };
            // The hop alone differs between the two paths, and the reader looks at the cuts.
            each_hole_is_cut(&before, &both).unwrap_or_else(|e| panic!("{stem}, none stated: {e}\n{before}"));
            let after = post(&stated[which], &cps, &format!("copies-stated-{stem}"));
            if loses {
                let why = after.expect_err("the dwell of copy 1's shallow hole");
                assert!(why.contains("lose its dwell at the bottom - refused: drill that hole in an operation of its own, set the dwell to 0"), "{stem}: {why}");
            } else {
                let after = after.unwrap_or_else(|e| panic!("{stem}: {e}"));
                each_hole_is_cut(&after, &both).unwrap_or_else(|e| panic!("{stem}: {e}\n{after}"));
            }
            wrote += 1;
        }
        assert_eq!(wrote, 19, "{order:?}, dwell {seconds}: the shipped mill posts");
        if loses {
            // With copy 2 switched off nothing is lost: only the copies that post are asked.
            let world = &stated[0];
            let folder = folders(world)[0].0.clone();
            let mut h = History::default();
            h.execute(world, SetPatternInstanceEnabled::new(world, &folder, 2, false).expect("copy 2 off"));
            h.execute(world, GenerateOperation::new(world, "D1").expect("generate"));
            assert!(!verify_report(world).problems.iter().any(|p| p.contains("plain moves lose")));
            let program = post(world, &super::linuxcnc(), "copy-off").expect("posts");
            each_hole_is_cut(&program, &one).unwrap_or_else(|e| panic!("{e}\n{program}"));
            assert!(program.contains("G82"), "the dwell is in the program:\n{program}");
        }
    }
}
