//! #6684: the 3D Finish boundary pass's own spindle speed. On the 20 x 20
//! x 10 mm block of #5591, a stated `boundary_rpm` changes the speed
//! before the pass's first cutting move and back to the operation's own
//! after the pass's retract, off the surface (the rpm makes the pass take
//! the raster's retract hop to the first line); the default post writes
//! both changes with their dwell. Absent, every path and stamp stays what it was; an
//! rpm with the pass off is inert. An rpm outside the mounted machine's
//! spindle range is refused by name at generate time, and an rpm that is
//! not a positive number is refused by its field name.
//!
//! Gate map: covers app::operation (finish3d_boundary, generate's Finish3D
//! arm, job, params digest, sane), app::commands (field_refusal),
//! app::posting, app::project (params, entity, spindle_dto),
//! camcraft_post::post (dump, engine, spindle_change), assets/posts/fanuc.cps.
//! Provenance: our own regression of the maintainer's request (#5591);
//! analytic block fixture; no vendor material consulted.

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::Machine;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::{model, posting, tools, world};
use flecs_ecs::prelude::World;

const TOOL: &str = "BN-0600";
const TOP: f64 = 10.0;
const PASS_FEED: f64 = 250.0;
/// Not the 9000 rpm of BN-0600, so the posted text tells the two speeds apart.
const PASS_RPM: f64 = 7000.0;

fn document() -> (World, History) {
    let world = world::new_world();
    let mut h = History::default();
    let part = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, TOP));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let stock = StockShape::Box { dx: 28.0, dy: 28.0, dz: 12.0 };
    let loc = Location { pos: Point3::new(10.0, 10.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, stock, loc).unwrap());
    let tool = tools::catalog().into_iter().find(|(name, _)| *name == TOOL).unwrap().1;
    h.execute(&world, AddTool::new(&world, TOOL, tool).unwrap());
    (world, h)
}

fn params(on: bool, rpm: Option<f64>) -> OpParams {
    let mut p = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D {
        pattern, tolerance, stepover, clearance_z, top_z, bottom_z, feed, boundary_pass, boundary_feed, boundary_rpm, ..
    } = &mut p
    else {
        panic!("expected the 3D Finish seed");
    };
    (*pattern, *tolerance, *stepover, *feed) = (FinishPattern::Parallel, 0.05, Some(2.0), 800.0);
    (*boundary_pass, *boundary_feed, *boundary_rpm) = (on, Some(PASS_FEED), rpm);
    *clearance_z = Height::fixed(18.0);
    *top_z = Height::fixed(TOP);
    *bottom_z = Height::fixed(0.0);
    p
}

fn operation_with(world: &World, h: &mut History, p: OpParams) -> Operation {
    h.execute(world, CreateOperation::new(world, "Finish", TOOL, SrcRef::Entity("part".into()), p).unwrap());
    let entity = model::find_by_name(world, "Finish").unwrap();
    model::operation_of(world, &entity).unwrap()
}

fn stamp(world: &World, op: &Operation) -> operation::GenStamp {
    operation::current_stamp(world, TOOL, &op.src, &op.params, "Finish", op.setup.as_deref()).unwrap()
}

fn in_pass(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.feed.is_some_and(|f| (f - PASS_FEED).abs() < 1e-9)
}

fn generate(world: &World, op: &Operation) -> Toolpath {
    operation::generate(world, op, "Finish").unwrap().0
}

#[test]
fn a_stated_rpm_runs_the_pass_at_its_speed_and_the_lines_at_the_tools() {
    let (world, mut h) = document();
    let op = operation_with(&world, &mut h, params(true, Some(PASS_RPM)));
    let path = generate(&world, &op);
    let first = path.moves.iter().position(|m| m.kind != MoveKind::Rapid).expect("a cutting move");
    let last = path.moves.iter().rposition(in_pass).expect("the boundary pass");
    assert!(path.moves[..first].iter().all(|m| m.kind == MoveKind::Rapid), "the change is before the first cut");
    assert!(in_pass(&path.moves[first]) || path.moves[first].kind == MoveKind::Plunge, "the first cut enters the pass: {:?}", path.moves[first]);
    // The change back waits for the pass's retract: the move after the
    // first rapid past the pass, so it and its dwell stand off the surface.
    let retract = last + 1 + path.moves[last + 1..].iter().position(|m| m.kind == MoveKind::Rapid).expect("the pass retracts");
    let changes: Vec<(usize, Option<f64>)> = path.spindle.iter().map(|c| (c.at, c.rpm)).collect();
    assert_eq!(changes, [(first, Some(PASS_RPM)), (retract + 1, None)], "the pass's speed, then the operation's own");
    assert!(path.spindle.iter().all(|c| c.from == path.moves[c.at].from), "each change sits on its move");
    let pass_end = path.moves[last].to.z;
    assert!(path.spindle[1].from.z > pass_end + 1e-3, "the change back is off the surface: {:?} at the pass end z {pass_end}", path.spindle[1]);
    assert!(!path.moves[last + 1..=retract].iter().any(in_pass), "no cut of the pass after the change back");

    // The posted program (the default Fanuc post): the tool's S, the pass's
    // S with its dwell, then the tool's again with its dwell.
    h.execute(&world, GenerateOperation::new(&world, "Finish").expect("generate"));
    let posted = posting::post_setup_unwritten(&world).expect("the program posts");
    let words: Vec<&str> = posted.program.lines().filter(|l| l.starts_with('S') || l.starts_with("G4 ")).collect();
    assert_eq!(words.len(), 5, "{}", posted.program);
    assert_eq!((words[0], words[1], words[2], words[4]), ("S9000 M3", "S7000 M3", "G4 P2000", "G4 P2000"), "{}", posted.program);
    assert_eq!(words[0], words[3], "back to the tool's speed: {}", posted.program);

    // The dwell of the change back runs above the pass's last point, not
    // on the finished wall: the last Z word before its S line.
    let lines: Vec<&str> = posted.program.lines().collect();
    let back = lines.iter().enumerate().filter(|(_, l)| l.starts_with('S')).nth(2).expect("the change back").0;
    let z = lines[..back]
        .iter()
        .rev()
        .find_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')).and_then(|v| v.parse::<f64>().ok()))
        .expect("a Z before the change back");
    assert!(z > pass_end + 1e-3, "the posted G4 after the pass stands at Z{z}, the pass ends at Z{pass_end}: {}", posted.program);
}

#[test]
fn absent_keeps_every_path_and_stamp_and_an_rpm_with_the_pass_off_is_inert() {
    let (world, mut h) = document();
    let mut op = operation_with(&world, &mut h, params(true, None));
    let (auto_stamp, auto) = (stamp(&world, &op), generate(&world, &op));
    assert!(auto.spindle.is_empty(), "no rpm, no change: {:?}", auto.spindle);
    op.params = params(true, Some(PASS_RPM));
    let (rpm_stamp, rpm) = (stamp(&world, &op), generate(&world, &op));
    assert_ne!(auto_stamp, rpm_stamp, "a stated rpm moves the stamp");
    // The rpm changes the link alone: the straight feed from the pass to
    // the first line becomes the raster's own retract hop, so that the
    // change back stands in air. The pass and the lines keep every move.
    let (a, b) = (auto.moves.iter().rposition(in_pass).unwrap(), rpm.moves.iter().rposition(in_pass).unwrap());
    assert_eq!((a, &auto.moves[..=a]), (b, &rpm.moves[..=b]), "the pass keeps its moves");
    assert_eq!(auto.moves[a + 1].kind, MoveKind::Feed, "without the rpm the pass links straight: {:?}", auto.moves[a + 1]);
    assert_eq!(rpm.moves[b + 1].kind, MoveKind::Rapid, "with the rpm the pass retracts: {:?}", rpm.moves[b + 1]);
    assert!(rpm.moves.ends_with(&auto.moves[a + 2..]), "the lines keep their moves");
    assert!(
        rpm.notes.iter().any(|n| n.ends_with("retracts (the pass's own spindle speed changes in air)")),
        "the note says why the link retracts: {:?}",
        rpm.notes
    );
    op.params = params(false, None);
    let (off_stamp, off) = (stamp(&world, &op), generate(&world, &op));
    op.params = params(false, Some(PASS_RPM));
    let (inert_stamp, inert) = (stamp(&world, &op), generate(&world, &op));
    assert_eq!(off_stamp, inert_stamp, "an inert rpm keeps the stamp");
    assert_eq!((off.moves, off.spindle), (inert.moves, inert.spindle), "an inert rpm changes nothing");
}

/// With stock to leave (#8072) the path is planned low and lifted back:
/// each change must be lifted with its move, or the post refuses it.
#[test]
fn with_stock_to_leave_each_change_stays_on_its_move_and_the_program_posts() {
    let (world, mut h) = document();
    let mut p = params(true, Some(PASS_RPM));
    let OpParams::Finish3D { stock_to_leave, .. } = &mut p else {
        panic!("expected the 3D Finish seed");
    };
    *stock_to_leave = 0.3;
    let op = operation_with(&world, &mut h, p);
    let path = generate(&world, &op);
    assert_eq!(path.spindle.len(), 2, "{:?}", path.spindle);
    assert!(path.spindle.iter().all(|c| c.is_sane(&path.moves)), "each change sits on its move: {:?}", path.spindle);
    h.execute(&world, GenerateOperation::new(&world, "Finish").expect("generate"));
    let posted = posting::post_setup_unwritten(&world).expect("the program posts");
    let s: Vec<&str> = posted.program.lines().filter(|l| l.starts_with('S')).collect();
    assert_eq!(s, ["S9000 M3", "S7000 M3", "S9000 M3"], "{}", posted.program);
}

/// The rpm and the stepdown stand side by side in the digest: the same
/// number in one or in the other is two different operations.
#[test]
fn an_rpm_and_a_stepdown_of_the_same_number_have_their_own_stamps() {
    let (world, mut h) = document();
    let mut op = operation_with(&world, &mut h, params(true, Some(5.0)));
    let rpm = stamp(&world, &op);
    op.params = params(true, None);
    let OpParams::Finish3D { stepdown, .. } = &mut op.params else {
        panic!("expected the 3D Finish seed");
    };
    *stepdown = Some(5.0);
    assert_ne!(rpm, stamp(&world, &op), "a rpm of 5 is not a stepdown of 5");
}

#[test]
fn an_rpm_outside_the_machines_range_is_refused_by_name_at_generate() {
    let (world, mut h) = document();
    let mill = Machine { model: "TestBench mill".into(), spindle_max: Some(6000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "mill.mch".into(), Some(mill)).expect("mill"));
    let op = operation_with(&world, &mut h, params(true, Some(PASS_RPM)));
    let why = operation::generate(&world, &op, "Finish").expect_err("refused").to_string();
    assert!(why.contains("Finish: the boundary pass runs 7000 rpm, above the machine's 6000"), "{why}");
    assert!(why.contains("set the boundary pass rpm inside the machine's range, or clear it"), "{why}");
}

#[test]
fn an_rpm_that_is_not_a_speed_refuses_by_field_name() {
    let (world, _h) = document();
    let create = |rpm: f64| CreateOperation::new(&world, "Bad", TOOL, SrcRef::Entity("part".into()), params(true, Some(rpm)));
    for bad in [0.0, -5.0] {
        let e = create(bad).err().expect("bad boundary_rpm refused");
        assert!(e.to_string().contains("boundary_rpm"), "{bad}: {e}");
    }
    assert!(create(f64::NAN).is_err(), "a NaN rpm is refused");
}

/// The chip-load job of the delta review (#8143 beside #6684): the block in
/// Mild steel, BN-0600 in carbide (2 flutes, 9000 rpm), feed `feed`,
/// boundary feed `pass_feed`, plunge 20.
fn chip_job(op_rpm: Option<f64>, pass_rpm: f64, feed: f64, pass_feed: f64) -> World {
    use camcraft_app::commands::{ChangeTool, EditOperationParams, SetStockMaterial};
    let (world, mut h) = document();
    h.execute(&world, SetStockMaterial::new(&world, Some(tools::WorkMaterial::MildSteel)).expect("steel stock"));
    let tool = model::find_by_name(&world, TOOL).and_then(|t| model::tool_of(&world, &t)).expect("tool");
    let carbide = tools::Tool { tool_material: Some(tools::ToolMaterial::Carbide), ..tool };
    h.execute(&world, ChangeTool::new(&world, TOOL, carbide).expect("carbide"));
    let mut p = params(true, Some(pass_rpm));
    let OpParams::Finish3D { feed: f, plunge_feed, boundary_feed, .. } = &mut p else {
        panic!("expected the 3D Finish seed");
    };
    (*f, *plunge_feed, *boundary_feed) = (feed, 20.0, Some(pass_feed));
    operation_with(&world, &mut h, p);
    if op_rpm.is_some() {
        h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "Finish", op_rpm).expect("operation speed"));
    }
    h.execute(&world, GenerateOperation::new(&world, "Finish").expect("generate"));
    world
}

/// A boundary pass at 600 rpm with F200 cuts 0.1667 mm per tooth, x4.17 of
/// the steel table: refused by name, at the pass's own speed.
#[test]
fn the_chip_gate_judges_the_boundary_pass_at_its_own_speed() {
    let world = chip_job(None, 600.0, 200.0, 200.0);
    let said = camcraft_app::chip_pair::problems(&world);
    eprintln!("{said:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Finish: boundary feed 200 of the boundary pass at 600 rpm (the pass's own speed) is 0.1667 mm/tooth"), "{said:?}");
    assert!(said[0].contains("(x4.17) - lower the boundary feed, or change the boundary pass rpm"), "{said:?}");
    let why = posting::post_setup_unwritten(&world).expect_err("refused");
    assert!(why.contains("boundary feed 200 of the boundary pass at 600 rpm"), "{why}");

    // Boundary rpm 100, boundary feed 800: 4 mm per tooth, named at 100 rpm.
    let world = chip_job(None, 100.0, 200.0, 800.0);
    let said = camcraft_app::chip_pair::problems(&world);
    assert!(said.len() == 1 && said[0].starts_with("Finish: boundary feed 800 of the boundary pass at 100 rpm (the pass's own speed) is 4.0000 mm/tooth"), "{said:?}");
}

/// The operation at 600 rpm with F20 (0.0167 mm per tooth) and the pass at
/// 9000 rpm with F200 (0.0111): each inside the table, so the program posts.
#[test]
fn a_fast_boundary_pass_beside_a_slow_operation_posts() {
    let world = chip_job(Some(600.0), 9000.0, 20.0, 200.0);
    assert_eq!(camcraft_app::chip_pair::problems(&world), Vec::<String>::new());
    assert_eq!(camcraft_app::chip_pair::warning_texts(&world, None), Vec::<String>::new());
    let posted = posting::post_setup_unwritten(&world).expect("the program posts");
    let s: Vec<&str> = posted.program.lines().filter(|l| l.starts_with('S')).collect();
    assert_eq!(s, ["S600 M3", "S9000 M3", "S600 M3"], "{}", posted.program);
}

/// The 20 x 20 x 10 mm block with its four upright corners chamfered by `c`
/// mm: an octagonal prism, CCW seen from outside.
fn chamfered_block(c: f64) -> camcraft_app::geometry::Mesh {
    use camcraft_app::geometry::{Mesh, Triangle};
    let (s, z) = (20.0, TOP);
    let ring = [(c, 0.0), (s - c, 0.0), (s, c), (s, s - c), (s - c, s), (c, s), (0.0, s - c), (0.0, c)];
    let at = |i: usize, h: f64| Point3::new(ring[i % 8].0, ring[i % 8].1, h);
    let mut facets = Vec::new();
    for i in 0..8 {
        facets.push(Triangle::new(at(i, 0.0), at(i + 1, 0.0), at(i + 1, z)));
        facets.push(Triangle::new(at(i, 0.0), at(i + 1, z), at(i, z)));
        if (1..7).contains(&i) {
            facets.push(Triangle::new(at(0, z), at(i, z), at(i + 1, z)));
            facets.push(Triangle::new(at(0, 0.0), at(i + 1, 0.0), at(i, 0.0)));
        }
    }
    Mesh::from_facets(facets)
}

/// Review 8297501943, SHOULD-FIX 1: over the stock that an earlier 3D Finish
/// left, link certification may turn the hop from the pass to the first line
/// into a feed along the surface. With the pass's own rpm that hop stays a
/// retract, so the change back stands in air and the job posts.
#[test]
fn after_an_earlier_finish_the_pass_keeps_its_retract_and_posts() {
    for c in [2.0, 3.0] {
        let world = world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", chamfered_block(c)));
        let stock = StockShape::Box { dx: 28.0, dy: 28.0, dz: 12.0 };
        let loc = Location { pos: Point3::new(10.0, 10.0, 0.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, stock, loc).unwrap());
        let tool = tools::catalog().into_iter().find(|(name, _)| *name == TOOL).unwrap().1;
        h.execute(&world, AddTool::new(&world, TOOL, tool).unwrap());
        for (name, rpm) in [("Earlier", None), ("Finish", Some(600.0))] {
            let mut p = params(rpm.is_some(), rpm);
            let OpParams::Finish3D { top_z, .. } = &mut p else { panic!("expected the 3D Finish seed") };
            *top_z = Height::fixed(11.0);
            h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Entity("part".into()), p).unwrap());
            h.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("chamfer {c}, {name}: {e}")));
        }
        let path = model::toolpath_of(&world, &model::find_by_name(&world, "Finish").unwrap()).expect("a cached path").path;
        assert_eq!(path.spindle.len(), 2, "chamfer {c}: the pass's speed and the change back: {:?}", path.spindle);
        let back = path.spindle[1].at;
        assert_eq!(path.moves[back - 1].kind, MoveKind::Rapid, "chamfer {c}: the change back follows a rapid");
        let posted = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("chamfer {c}: {e}"));
        assert!(posted.program.lines().any(|l| l == "S600 M3"), "chamfer {c}: {}", posted.program);
    }
}
