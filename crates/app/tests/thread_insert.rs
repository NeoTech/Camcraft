//! A wire thread insert (STI) declared on a Thread operation, end to end:
//! the model draws the hole at the insert's NOMINAL size, the operation
//! declares the STI minor and cuts the STI thread out to its major
//! circle. With the declaration the generator's verdict, the post gate
//! and the program simulation pass; without it - or with a nominal that
//! is not the model's wall - the same cut convicts.
//!
//! Provenance: our own synthetic fixture - an M3 x 0.5 insert (nominal
//! Ø3.0), its STI minor Ø3.1296 and depth 0.5413 x pitch (ISO 724, as the
//! generator cites it), a Ø3.15 tap drill inside the STI band. No part of
//! any real job.
//!
//! Gate map: covers app::operation (thread_op door, thread_rims,
//! tap_pair), sim::verify::thread_bore, sim::stock_sim::insert_bore,
//! app::stock_sim, app::posting.
//! Lane shape: runs in seconds.

mod thread_support;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{OpParams, SrcRef, ThreadInsert};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::Tool;

use thread_support::*;

/// The insert's nominal radius, as CAD draws the hole.
const NOMINAL: f64 = 1.5;
/// The STI minor radius the operation declares: (3.0 + 0.2165 x 0.5) / 2.
const STI_MINOR: f64 = 1.5648;
const MILL: &str = "TM-0240-P050";
const M3: ThreadInsert = ThreadInsert { nominal_diameter: 3.0, pitch: 0.5 };

fn mill() -> Tool {
    Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 15.0) }
}

/// The STI thread at the origin (or at `x`), declaring `insert`.
fn sti(x: f64, insert: Option<ThreadInsert>) -> OpParams {
    let mut p = thread(STI_MINOR, None, ThreadHand::Right, true);
    if let OpParams::Thread { holes, insert: i, infeed, .. } = &mut p {
        holes[0].xy = Point2::new(x, 0.0);
        *i = insert;
        *infeed = 0.1;
    }
    p
}

/// A disc whose hole is drawn at `model_radius`, tap-drilled Ø3.15 ahead
/// (inside the STI band), then threaded by `params`.
fn run(model_radius: f64, params: OpParams) -> (flecs_ecs::prelude::World, Vec<String>) {
    let (world, mut history) = bare_world(model_radius, &[(MILL, mill())]);
    drill_ahead(&world, &mut history, 3.15, DRILL_FLOOR);
    make(&world, &mut history, MILL, params);
    let blocks = blocking(&world);
    (world, blocks)
}

#[test]
fn a_declared_insert_bore_cuts_clean_to_the_sti_major() {
    let (world, blocks) = run(NOMINAL, sti(0.0, Some(M3)));
    assert_eq!(blocks, Vec::<String>::new());
    assert_clean(&world);
}

/// #9142: the bore that the simulation credits ends where the default path
/// ends: one pitch past the exit up to 4 starts, a quarter of the lead after.
#[test]
fn the_credited_bore_of_a_through_hole_ends_at_the_default_run() {
    for (starts, run) in [(1, 0.5), (4, 0.5), (5, 0.625), (8, 1.0)] {
        let mut p = sti(0.0, Some(M3));
        let mut exit = f64::NAN;
        if let OpParams::Thread { holes, passes, break_through, .. } = &mut p {
            holes[0].through = true;
            exit = holes[0].floor_z;
            passes.starts = starts;
            *break_through = None;
        }
        let bores = camcraft_app::operation::thread_op::insert_bores(&mill(), &p);
        assert_eq!(bores.len(), 1, "{starts} starts");
        assert!((bores[0].floor - (exit - run)).abs() < 1e-9, "{starts} starts: {} for the exit {exit}", bores[0].floor);
    }
}

#[test]
fn the_same_cut_without_the_declaration_convicts() {
    let (world, blocks) = run(NOMINAL, sti(0.0, None));
    assert!(blocks.iter().any(|w| w.contains("gouge") || w.contains("past the finish")), "{blocks:?}");
    let sim = simulate_document(&world).expect("the program simulates");
    assert!(sim.dev.gouge_cells > 0, "the program sim sees the cut past the drawn wall");
}

#[test]
fn a_nominal_that_is_not_the_models_wall_convicts() {
    // The model's hole is drawn at r 1.3: neither the insert's nominal
    // circle nor the STI minor's band holds it.
    let (_, blocks) = run(1.3, sti(0.0, Some(M3)));
    assert!(!blocks.is_empty(), "the thread cuts past a wall the insert does not name");
    // Declared off the drawn wall's centre by more than the band: the
    // nominal circle about the declared axis is not the model's wall.
    let (_, blocks) = run(NOMINAL, sti(0.15, Some(M3)));
    assert!(!blocks.is_empty(), "an off-centre declaration grants nothing");
}

#[test]
fn an_insert_at_another_pitch_is_refused_by_name() {
    let (world, _) = bare_world(NOMINAL, &[(MILL, mill())]);
    let bad = sti(0.0, Some(ThreadInsert { nominal_diameter: 3.0, pitch: 0.45 }));
    let err = match CreateOperation::new(&world, "Thread1", MILL, SrcRef::Entity("disc".into()), bad) {
        Ok(_) => panic!("the door was meant to refuse"),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("insert's pitch"), "{err}");
}

/// A disc with a through hole drawn at `radius`, walls in 96 flats.
fn disc_through(radius: f64) -> Mesh {
    let n = 96;
    let at = |r: f64, k: usize, z: f64| {
        let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let mut f = Vec::new();
    for k in 0..n {
        let (o, i) = (18.0, radius);
        quad(at(o, k, BOTTOM), at(o, k + 1, BOTTOM), at(o, k + 1, TOP), at(o, k, TOP), &mut f);
        quad(at(o, k, TOP), at(o, k + 1, TOP), at(i, k + 1, TOP), at(i, k, TOP), &mut f);
        quad(at(i, k + 1, BOTTOM), at(i, k, BOTTOM), at(i, k, TOP), at(i, k + 1, TOP), &mut f);
        quad(at(o, k + 1, BOTTOM), at(o, k, BOTTOM), at(i, k, BOTTOM), at(i, k + 1, BOTTOM), &mut f);
    }
    Mesh::from_facets(f)
}

/// Through STI hole cut in Setup1 (tap drill and thread both break through),
/// then Setup2 holding the part flipped (`FlipX`) with a waste-corner drill
/// so the program spans both setups.
fn flipped_through(insert: Option<ThreadInsert>) -> (flecs_ecs::prelude::World, History) {
    let long = Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 25.0) };
    let (world, mut h) = bare_world_of(disc_through(NOMINAL), &[(MILL, long)]);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, DRILL, tap_drill(3.15)).expect("drill"));
    let mut through = drill(3.15 * 0.5, BOTTOM);
    if let OpParams::Drill { holes, break_through, .. } = &mut through {
        holes[0].through = true;
        *break_through = Some(1.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Entity("disc".into()), through).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    let mut p = sti(0.0, insert);
    if let OpParams::Thread { holes, break_through, .. } = &mut p {
        holes[0].floor_z = BOTTOM;
        holes[0].through = true;
        *break_through = Some(0.5);
    }
    make(&world, &mut h, MILL, p);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let at = Location { pos: Point3::new(0.0, 0.0, BOTTOM), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM }, at).expect("stock"));
    let mut waste = drill(1.0, TOP - 5.0);
    if let OpParams::Drill { holes, .. } = &mut waste {
        holes[0].xy = Point2::new(19.0, 19.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Waste2", DRILL, SrcRef::Stock, waste).expect("waste op"));
    h.execute(&world, GenerateOperation::new(&world, "Waste2").expect("generate waste"));
    (world, h)
}

#[test]
fn a_through_insert_bore_is_held_by_its_declaration_once_the_part_is_turned_over() {
    // #9908: Setup2 reads the part flipped; Setup1's through STI bore opens
    // in both faces and is credited past the tap drill's break-through.
    let (world, _h) = flipped_through(Some(M3));
    assert_eq!(blocking(&world), Vec::<String>::new(), "the thread's own verdict");
    let sim = simulate_document(&world).expect("the program simulates");
    assert_eq!(sim.dev.gouge_cells, 0, "worst {} at {:?}", sim.dev.max_gouge, sim.dev.max_gouge_at);
    let gate = posting::verification_gate(&world);
    assert!(!gate.iter().any(|w| w.contains("gouge")), "{gate:?}");
    // Without the declaration, the same through cut convicts after the flip.
    let (world, _h) = flipped_through(None);
    let sim = simulate_document(&world).expect("the program simulates");
    assert!(sim.dev.gouge_cells > 0, "the turned-over verdict sees the cut past the drawn wall");
}

#[test]
fn a_blind_insert_bore_credits_its_entry_face_after_a_flip_and_not_its_opposite_face() {
    // Blind STI hole in Setup1 (top 20 -> floor 8, drill to 4), flipped in Setup2.
    let (world, mut h) = bare_world(NOMINAL, &[(MILL, mill())]);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    drill_ahead(&world, &mut h, 3.15, DRILL_FLOOR);
    make(&world, &mut h, MILL, sti(0.0, Some(M3)));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let at = Location { pos: Point3::new(0.0, 0.0, BOTTOM), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM }, at).expect("stock"));
    let mut waste = drill(1.0, TOP - 5.0);
    if let OpParams::Drill { holes, .. } = &mut waste {
        holes[0].xy = Point2::new(19.0, 19.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Waste2", DRILL, SrcRef::Stock, waste).expect("waste op"));
    h.execute(&world, GenerateOperation::new(&world, "Waste2").expect("generate waste"));
    let sim = simulate_document(&world).expect("flipped blind bore simulates");
    assert_eq!(sim.dev.gouge_cells, 0, "blind bore entry face credited on underside: {:?}", sim.dev.max_gouge_at);

    // Cutting from Setup2's opposite (solid) face into the blind bore's annulus must still convict.
    let mut back_cut = drill(3.15 * 0.5, TOP - 5.0);
    if let OpParams::Drill { holes, .. } = &mut back_cut {
        holes[0].xy = Point2::new(0.0, 0.0);
    }
    h.execute(&world, CreateOperation::new(&world, "BackGouge", DRILL, SrcRef::Stock, back_cut).expect("back op"));
    h.execute(&world, GenerateOperation::new(&world, "BackGouge").expect("generate back op"));
    let sim = simulate_document(&world).expect("program with back gouge simulates");
    assert!(sim.dev.gouge_cells > 0, "blind bore must not credit a cut from the opposite face");
}
