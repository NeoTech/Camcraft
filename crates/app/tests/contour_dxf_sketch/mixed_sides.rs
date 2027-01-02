//! #10159: one 2D Contour or 2D Chamfer whose contours can need different sides (`common/dxf_mixed.rs`).
//! One Side goes to each contour of an operation. So the text names a side only when it is right for each of
//! them, and else it says which contours go into which operation. Each text is followed up to the post.
//! Gate map: covers app::operation (dxf_answer, dxf_sides, contour_sketch_pick, chamfer_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::broken_outline::{sheet, CONE};
use super::layouts::{faults, posted_faults, HOLES_OR_PARTS};
use super::mixed::{all_end_right, jobs, thin_ring, Job, Kind, Op};
use super::open_contours::{drawing, lines};
use super::way_out::with_side;
use super::*;

const ROLES: [&str; 3] = ["cut", "holes", "stays"];

/// The sheet with the drawings of `job`.
fn world_of(job: &Job, out: &[usize], contour: bool) -> (World, History) {
    let drawn = job.drawings(out);
    // The tests run at one time, and each call removes its folder.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (dir, world, mut h) = sheet(&format!("mixed-{contour}-{n}"), &drawn[0].1);
    let _ = std::fs::remove_dir_all(&dir);
    for (name, dxf) in &drawn[1..] {
        run(&world, &mut h, ImportDxf::from_bytes(&world, None, &format!("{name}.dxf"), dxf.as_bytes(), &DxfOptions::default()), "the second drawing");
    }
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    (world, h)
}

fn params_of(world: &World, job: &Job, op: &Op, contour: bool) -> OpParams {
    let mut params = with_side(contour, op.side.unwrap_or(Side::Auto));
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = op.rows.iter().map(|(i, side)| {
            let (pick, _) = job.pick(world, *i);
            let FeatureSel::SketchChain(chain) = pick.feature else { panic!("a chain") };
            ChainOverride { entity: pick.entity, chain, side: Some(if *side == Side::Inside { ChainSide::Inside } else { ChainSide::Outside }), reverse: false }
        }).collect();
    }
    params
}

/// What is wrong with the operations `ops` of `job`, in their moves and in the post; `Err` with the one that asks.
fn made(job: &Job, ops: &[Op], out: &[usize], contour: bool) -> Result<Vec<String>, (usize, String)> {
    let (world, mut h) = world_of(job, out, contour);
    let (r, clear) = if contour { (2.0, 2.0) } else { (0.6, 1.1) };
    let mut wrong = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let name = format!("Cut{i}");
        let src = SrcRef::Selection(op.picks.iter().map(|i| job.pick(&world, *i).0).collect());
        run(&world, &mut h, CreateOperation::new(&world, &name, if contour { TOOL } else { CONE }, src, params_of(&world, job, op, contour)), "operation");
        match GenerateOperation::new(&world, &name) {
            Ok(cut) => h.execute(&world, cut),
            Err(e) => {
                assert!(posting::post_setup_unwritten(&world).is_err(), "an operation that asks does not post");
                return Err((i, e.to_string()));
            }
        }
        let path = model::toolpath_of(&world, &model::find_by_name(&world, &name).expect("op")).expect("toolpath").path;
        wrong.extend(faults(&path.moves, &job.shapes(&op.picks), &ROLES, r, clear));
        wrong.extend(faults(&path.moves, &job.others(&op.picks), &[], r, clear));
    }
    let all: Vec<usize> = ops.iter().flat_map(|op| op.picks.iter().copied()).collect();
    match posting::post_setup_unwritten(&world) {
        Ok(posted) => wrong.extend(posted_faults(&posted, &job.shapes(&all), &ROLES, r, [0.0; 2])),
        Err(e) => wrong.push(format!("it does not post: {e}")),
    }
    Ok(wrong)
}

#[test]
fn a_person_who_does_what_the_text_of_a_contour_says_gets_each_contour_right() {
    all_end_right("2D Contour", Kind::Side, |job, ops, out| made(job, ops, out, true));
}

#[test]
fn a_person_who_does_what_the_text_of_a_chamfer_says_gets_each_contour_right() {
    all_end_right("2D Chamfer", Kind::Side, |job, ops, out| made(job, ops, out, false));
}

/// The measure finds the cut of the finding: Inside for the operation is wrong for the outline of plate 1.
#[test]
fn one_side_for_the_job_of_the_finding_is_a_wrong_cut() {
    let job = &jobs()[0];
    for contour in [true, false] {
        for side in [Side::Inside, Side::Outside] {
            let wrong = made(job, &[Op { picks: job.picks.clone(), side: Some(side), rows: Vec::new() }], &[], contour).expect("a stated side is cut");
            assert!(!wrong.is_empty(), "{contour} {side:?}");
        }
    }
}

/// A chain that has a side of its own does not get the Side of the operation. So it asks for no operation of
/// its own, and the Side that the text names leaves it as it is.
#[test]
fn a_contour_with_a_side_of_its_own_needs_no_operation_of_its_own() {
    let job = &jobs()[0];
    let mut op = Op { picks: job.picks.clone(), side: None, rows: vec![(0, Side::Outside), (1, Side::Inside)] };
    let (_, text) = made(job, std::slice::from_ref(&op), &[], true).expect_err("the hole of plate 2 asks");
    assert!(text.contains(HOLES_OR_PARTS) && !text.contains("Operation 1"), "{text}");
    assert!(text.contains("goes to each contour that has no side of its own in Per-chain overrides"), "{text}");
    op.side = Some(Side::Inside);
    assert_eq!(made(job, &[op], &[], true), Ok(Vec::new()));
}

/// Two groups ask, and the only other contour has a side of its own: it is the rest, and it keeps its side.
#[test]
fn a_contour_with_a_side_of_its_own_is_the_rest_beside_two_groups() {
    let jobs = jobs();
    let job = jobs.iter().find(|j| j.tag == "plate 1 whole, and a plate in a frame").expect("the job");
    let rows = vec![(1, Side::Inside)];
    let op = Op { picks: vec![1, 3, 4], side: None, rows: rows.clone() };
    let (_, text) = made(job, &[op], &[], true).expect_err("the plate in the frame asks");
    assert!(text.contains("Operation 1: Closed loop 5 (holes) of 'plate'. Operation 2: Closed loop 2 (cut) of 'plate'. "), "{text}");
    assert!(text.contains(" Operation 3: all the rest of this operation, with Side on Auto."), "{text}");
    let one = |pick, side| Op { picks: vec![pick], side: Some(side), rows: Vec::new() };
    let rest = Op { picks: vec![1], side: None, rows };
    assert_eq!(made(job, &[one(4, Side::Inside), one(3, Side::Outside), rest], &[], true), Ok(Vec::new()));
}

/// https://github.com/NeoTech/Camcraft/pull/10377#pullrequestreview-6587562345: "take one of the two out of the
/// drawing" makes a disc of a thin ring. The way out is one operation for each edge.
#[test]
fn the_two_edges_of_a_thin_ring_are_right_in_two_operations() {
    let job = thin_ring();
    for contour in [true, false] {
        let both = Op { picks: job.picks.clone(), ..Op::default() };
        let (_, text) = made(&job, &[both], &[], contour).expect_err("the ring can be an outline that is drawn twice");
        // A 2D Chamfer can refuse two contours in one place before it reads the side.
        assert!(text.contains("state their sides: Outside for the outer one and Inside for the inner one, in two operations") || text.contains("2D Chamfer needs nonconflicting"), "{text}");
        let one = |pick, side| Op { picks: vec![pick], side: Some(side), rows: Vec::new() };
        assert_eq!(made(&job, &[one(0, Side::Outside), one(1, Side::Inside)], &[], contour), Ok(Vec::new()), "contour {contour}");
    }
}

/// A line of an other drawing refuses each Side but Auto. With "set Side to Inside" for the hole, and "choose Side
/// Auto" for the line, the two texts are a loop. So the line stays in an operation on Auto.
#[test]
fn a_line_to_cut_along_stays_in_an_operation_on_auto() {
    let jobs = jobs();
    let job = jobs.iter().find(|j| j.tag == "the holes of two plates").expect("the job");
    let src = |world: &World, line: bool, holes: bool| {
        let (_, sketch) = sketch::find(world, "line").expect("the line");
        let run = GeoSel { entity: "line".into(), feature: FeatureSel::SketchChain(sketch.data.chains().open[0].id) };
        let holes = job.picks.iter().filter(|_| holes).map(|i| job.pick(world, *i).0);
        SrcRef::Selection(holes.chain(line.then_some(run)).collect())
    };
    let (world, mut h) = world_of(job, &[], true);
    let dxf = drawing(&lines("mark", &[[20.0, 120.0, 120.0, 120.0]]));
    run(&world, &mut h, ImportDxf::from_bytes(&world, None, "line.dxf", dxf.as_bytes(), &DxfOptions::default()), "the line");
    run(&world, &mut h, CreateOperation::new(&world, "Both", TOOL, src(&world, true, true), with_side(true, Side::Auto)), "both");
    let text = GenerateOperation::new(&world, "Both").err().expect("the holes ask").to_string();
    assert!(text.contains("Operation 1: each picked contour on layer 'holes' of 'plate'. ") && text.contains("Operation 2: all the rest of this operation, with Side on Auto."), "{text}");
    assert!(!text.contains("Operation 3"), "{text}");
    for (name, line, holes, side) in [("One", false, true, Side::Inside), ("Two", true, false, Side::Auto)] {
        run(&world, &mut h, CreateOperation::new(&world, name, TOOL, src(&world, line, holes), with_side(true, side)), name);
        run(&world, &mut h, GenerateOperation::new(&world, name), name);
    }
}
