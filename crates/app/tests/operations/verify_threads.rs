//! #9979: a generation gives the verifier's scan of the shank and the holder the threads that its own parts may use, and the path and the findings are the same for each number.
//!
//! Provenance: our own made-up relief; no vendor material, no user file.
//!
//! Gate map (#9979): covers app::operation (member), motion::parallel, sim::threads, sim::verify.

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::{model, world};
use camcraft_motion::parallel;

/// A 24 x 18 mm plate, 20 mm high, with a hill in a waved ground: a closed shell.
fn relief() -> Vec<Triangle> {
    const N: [usize; 2] = [12, 9];
    let top = |i: usize, j: usize| {
        let (x, y) = (i as f64 / N[0] as f64, j as f64 / N[1] as f64);
        let hill = (-((x - 0.5).powi(2) + (y - 0.45).powi(2)) / 0.05).exp();
        Point3::new(x * 24.0 - 12.0, y * 18.0 - 9.0, 8.0 + 11.0 * hill + 0.4 * (x * 9.0).sin() * (y * 7.0).cos())
    };
    let low = |i: usize, j: usize| Point3::new(top(i, j).x, top(i, j).y, 0.0);
    let mut quads = Vec::new();
    for i in 0..N[0] {
        for j in 0..N[1] {
            quads.push([top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1)]);
            quads.push([low(i, j), low(i, j + 1), low(i + 1, j + 1), low(i + 1, j)]);
        }
    }
    for i in 0..N[0] {
        quads.push([low(i, 0), low(i + 1, 0), top(i + 1, 0), top(i, 0)]);
        quads.push([low(i + 1, N[1]), low(i, N[1]), top(i, N[1]), top(i + 1, N[1])]);
    }
    for j in 0..N[1] {
        quads.push([low(0, j + 1), low(0, j), top(0, j), top(0, j + 1)]);
        quads.push([low(N[0], j), low(N[0], j + 1), top(N[0], j + 1), top(N[0], j)]);
    }
    quads.iter().flat_map(|q| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])]).collect()
}

/// A 3D Finish of the relief with a short ball: its shank meets the hill.
#[test]
fn a_generation_gives_its_threads_to_the_scan_of_the_shank() {
    let world = world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", Mesh::from_facets(relief())));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 24.0, dy: 18.0, dz: 20.0 }, Location::default()).expect("stock"));
    let base = catalog().into_iter().next().map(|(_, t)| t).expect("catalog tool");
    let ball = Tool { kind: ToolKind::BallNose, diameter: 3.0, flutes: Some(2), flute_len: 5.0, shank_d: 6.0, shank_len: 30.0, holder_d: 30.0, holder_len: 40.0, corner_r: 0.0, nose_radius: 0.0, tip_angle: 0.0, rpm: 12000.0, ..base };
    h.execute(&world, AddTool::new(&world, "T1 BALL", ball).expect("ball"));
    let mut p = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D { pattern, stepdown, tolerance, stepover, clearance_z, top_z, bottom_z, .. } = &mut p else {
        panic!("3D Finish seed");
    };
    (*pattern, *stepdown, *tolerance, *stepover) = (FinishPattern::Parallel, None, 0.02, Some(2.0));
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(35.0), Height::fixed(20.0), Height::fixed(1.0));
    h.execute(&world, CreateOperation::new(&world, "Relief", "T1 BALL", SrcRef::Entity("PART".into()), p).expect("op"));
    let op = model::operation_of(&world, &model::find_by_name(&world, "Relief").expect("op")).expect("operation");
    // A pool of its own: no other test of this binary reads its size.
    let make = |threads: usize, batch: bool| {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().expect("pool");
        let job = operation::collect_job(&world, &op, "Relief").expect("job");
        pool.install(|| {
            let _batch = batch.then(parallel::BatchScope::install);
            let (path, warns) = operation::run_job(job).expect("generate");
            (path.moves, warns, camcraft_sim::threads::last_scan())
        })
    };
    let (moves, warns, used) = make(1, false);
    assert_eq!(used, 1);
    assert!(!warns.is_empty(), "the shank meets the hill");
    for (threads, batch, want) in [(3, false, 3), (8, false, 8), (3, true, 1)] {
        let (m, w, used) = make(threads, batch);
        assert_eq!(used, want, "{threads} threads, in a batch {batch}");
        assert_eq!((&m, &w), (&moves, &warns), "{threads} threads, in a batch {batch}");
    }
}
