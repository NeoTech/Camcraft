//! #10159: one Plasma Profile whose contours can need different sides (`common/dxf_mixed.rs`). It has a side
//! for each chain, so the text names the chains that ask, and a side for each of them. It is followed up to the post.
//! Gate map: covers app::operation (dxf_answer, dxf_sides, contour_sketch_pick, plasma_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::dxf_sketch::layouts::{faults, posted_faults};
use super::dxf_sketch::mixed::{all_end_right, Job, Kind, Op};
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
    let (dir, world, mut h) = setup_sketch_plasma_world("10159-mixed", &drawn[0].1);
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

#[test]
fn a_person_who_does_what_the_text_of_a_plasma_profile_says_gets_each_contour_right() {
    all_end_right("Plasma Profile", Kind::Rows, made);
}
