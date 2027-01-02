//! #10159: one Laser Profile whose contours can need different sides (`common/dxf_mixed.rs`). It has no side
//! to state: the answer is in the picks and in the drawing. Each text is followed up to the post.
//! Gate map: covers app::operation (dxf_way_out, dxf_sides, laser_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::laser_open_contours::layouts::{faults, posted_faults};
use super::laser_open_contours::mixed::{all_end_right, Job, Kind, Op};
use super::*;

const ROLES: [&str; 3] = ["cut", "holes", "stays"];

/// What is wrong with the one operation of `job`, in its moves and in its post; `Err` when it asks.
fn made(job: &Job, ops: &[Op], out: &[usize]) -> Result<Vec<String>, (usize, String)> {
    let [op] = ops else { panic!("one operation") };
    let drawn = job.drawings(out);
    let (world, mut h) = doc_of(&drawn[0].1);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 260.0, dy: 200.0, dz: 3.0 }, Location::default()).expect("stock"));
    for (name, dxf) in &drawn[1..] {
        h.execute(&world, ImportDxf::from_bytes(&world, None, &format!("{name}.dxf"), dxf.as_bytes(), &DxfOptions::default()).expect("the second drawing"));
        h.execute(&world, MoveSketch::new(&world, name, AT.0, AT.1, 0.0).expect("place the sketch"));
    }
    h.execute(&world, SelectPost::new(&world, PostRef::Named(POST.into())).expect("select the laser post"));
    let picks = op.picks.iter().map(|i| job.pick(&world, *i).0).collect();
    let path = match cut_picks(&world, &mut h, picks) {
        Ok(path) => path,
        Err(e) => {
            assert!(posting::post_setup_unwritten(&world).is_err(), "an operation that asks does not post");
            return Err((0, e));
        }
    };
    let back = |mut m: camcraft_app::cl::Move| {
        for q in [&mut m.from, &mut m.to] {
            (q.x, q.y) = (q.x - AT.0, q.y - AT.1);
        }
        if let Some(arc) = &mut m.arc {
            (arc.center.x, arc.center.y) = (arc.center.x - AT.0, arc.center.y - AT.1);
        }
        m
    };
    let moves: Vec<_> = path.moves.iter().copied().map(back).collect();
    let mut wrong = faults(&moves, &job.shapes(&op.picks), &ROLES, 0.1, 0.1);
    wrong.extend(faults(&moves, &job.others(&op.picks), &[], 0.1, 0.1));
    match posting::post_setup_unwritten(&world) {
        Ok(posted) => wrong.extend(posted_faults(&posted, &job.shapes(&op.picks), &ROLES, 0.1, [AT.0, AT.1])),
        Err(e) => wrong.push(format!("it does not post: {e}")),
    }
    Ok(wrong)
}

#[test]
fn a_person_who_does_what_the_text_of_a_laser_profile_says_gets_each_contour_right() {
    all_end_right("Laser Profile", Kind::Picks, made);
}
