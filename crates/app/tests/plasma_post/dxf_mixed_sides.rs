//! #10159: one Plasma Profile whose contours can need different sides (`common/dxf_mixed.rs`). It has a side
//! for each chain, so the text names the chains that ask, and a side for each of them. It is followed up to the post.
//! Gate map: covers app::operation (dxf_answer, dxf_sides, contour_sketch_pick, plasma_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::dxf_sketch::layouts::{faults, posted_faults};
use super::dxf_sketch::mixed::{all_end_right, thin_ring, Job, Kind, Op};
use super::dxf_sketch::{setup_sketch_plasma_world, stock_plasma_op, TORCH};

use camcraft_app::commands::{CreateOperation, DxfOptions, GenerateOperation, ImportDxf};
use camcraft_app::machining2d::Side;
use camcraft_app::model;
use camcraft_app::operation::{ChainOverride, ChainSide, FeatureSel, OpParams, SrcRef};
use camcraft_app::posting;

const ROLES: [&str; 3] = ["cut", "holes", "stays"];

/// What is wrong with the operations `ops` of `job`, in their moves and in the post; `Err` with the one that asks.
fn made(job: &Job, ops: &[Op], out: &[usize]) -> Result<Vec<String>, (usize, String)> {
    let drawn = job.drawings(out);
    // The tests run at one time, and each call removes its folder.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (dir, world, mut h) = setup_sketch_plasma_world(&format!("10159-mixed-{n}"), &drawn[0].1);
    let _ = std::fs::remove_dir_all(&dir);
    for (name, dxf) in &drawn[1..] {
        h.execute(&world, ImportDxf::from_bytes(&world, None, &format!("{name}.dxf"), dxf.as_bytes(), &DxfOptions::default()).expect("the second drawing"));
    }
    let mut wrong = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let name = format!("Cut{i}");
        let mut params = stock_plasma_op();
        for (row, side) in &op.rows {
            let (pick, _) = job.pick(&world, *row);
            let FeatureSel::SketchChain(chain) = pick.feature else { panic!("a chain") };
            let side = if *side == Side::Inside { ChainSide::Inside } else { ChainSide::Outside };
            params.chain_overrides.push(ChainOverride { entity: pick.entity, chain, side: Some(side), reverse: false });
        }
        let src = SrcRef::Selection(op.picks.iter().map(|i| job.pick(&world, *i).0).collect());
        h.execute(&world, CreateOperation::new(&world, &name, TORCH, src, OpParams::PlasmaProfile(params)).expect("op"));
        match GenerateOperation::new(&world, &name) {
            Ok(cut) => h.execute(&world, cut),
            Err(e) => {
                assert!(posting::post_setup_unwritten(&world).is_err(), "an operation that asks does not post");
                return Err((i, e.to_string()));
            }
        }
        let path = model::toolpath_of(&world, &model::find_by_name(&world, &name).expect("op")).expect("toolpath").path;
        wrong.extend(faults(&path.moves, &job.shapes(&op.picks), &ROLES, 0.75, 0.75));
        wrong.extend(faults(&path.moves, &job.others(&op.picks), &[], 0.75, 0.75));
    }
    let all: Vec<usize> = ops.iter().flat_map(|op| op.picks.iter().copied()).collect();
    match posting::post_setup_unwritten(&world) {
        Ok(posted) => wrong.extend(posted_faults(&posted, &job.shapes(&all), &ROLES, 0.75, [0.0; 2])),
        Err(e) => wrong.push(format!("it does not post: {e}")),
    }
    Ok(wrong)
}

/// The two edges of a thin ring, each with its own side, as the text for two contours on each other says.
#[test]
fn the_two_edges_of_a_thin_ring_are_right_with_their_own_sides() {
    let job = thin_ring();
    let mut op = Op { picks: job.picks.clone(), ..Op::default() };
    let (_, text) = made(&job, std::slice::from_ref(&op), &[]).expect_err("the ring can be an outline that is drawn twice");
    assert!(text.contains("Outside for the outer one and Inside for the inner one, in two operations, or in Per-chain overrides of a Plasma Profile"), "{text}");
    op.rows = vec![(0, Side::Outside), (1, Side::Inside)];
    assert_eq!(made(&job, &[op], &[]), Ok(Vec::new()));
}

#[test]
fn a_person_who_does_what_the_text_of_a_plasma_profile_says_gets_each_contour_right() {
    all_end_right("Plasma Profile", Kind::Rows, made);
}
