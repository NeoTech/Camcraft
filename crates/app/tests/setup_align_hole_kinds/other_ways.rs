//! #10170: the ways to a fixture of another setup that the stopped repairs of #10166, #10171,
//! #10182 and #10199 found, and the shapes that nobody can read. Each one asks at the post.
//! Provenance: the jobs of those branches, over the table of `one_question`.
use super::casting_round_a_jaw::jaw_at;
use super::import_into_casting::{JAW, plain_jaw, tag_for};
use super::one_question::{held, job, settled, yes};
use super::turn_fixture_casting::program;
use super::version_into_casting::{at, move_to};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{
    ActivateSetup, CreateSetup, DeleteEntity, ImportFixture, InsertPlate, PasteOperation, PlaceModVisePair, PlatePlacement, SetPlateGrid, SetSetupStockSource, TagFixture,
};
use camcraft_app::fixture_elsewhere::questions;
use camcraft_app::plate;
use camcraft_app::setup_stock::StockSource;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn activate(world: &World, h: &mut History, setup: &str) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
}

/// Held by the question about this body, and it posts after the yes.
fn asks(world: &World, h: &mut History, body: &str) -> Result<(), String> {
    settled(world, h);
    if !held(world, h, body) {
        return Err(format!("{:?}, {:?}", questions(world), program(world, h).map(|p| p.len())));
    }
    yes(world, h, "Setup1");
    posting::post_setup_unwritten(world).map(|_| ()).map_err(|why| format!("after the yes: {why}"))
}

/// #10182: the slot is not there, and a paste or a new operation brings it to the jaw.
#[test]
fn a_paste_and_a_new_operation_ask() {
    for paste in [true, false] {
        let (world, mut h) = job();
        let op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("the slot")).expect("params");
        h.execute(&world, DeleteEntity::new(&world, "Slot").expect("delete"));
        jaw_at(&world, &mut h, -30.0, 0.0, "Setup2");
        if paste {
            h.execute(&world, PasteOperation::new(&world, "Slot", op, Vec::new()).expect("the paste"));
        } else {
            h.execute(&world, CreateOperation::new(&world, "Slot", &op.tool, op.src.clone(), op.params.clone()).expect("a new slot"));
        }
        asks(&world, &mut h, JAW).unwrap_or_else(|why| panic!("paste={paste}: {why}"));
    }
}

/// #10166: Setup2 takes the block of Setup1, and the slot goes there with a jaw of Setup3 in it.
#[test]
fn a_setup_that_takes_the_block_of_another_one_asks() {
    let (world, mut h) = job();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the block of Setup1"));
    h.execute(&world, camcraft_app::commands::SetOperationSetup::new(&world, "Slot", Some("Setup2")).expect("the setup"));
    jaw_at(&world, &mut h, -30.0, 0.0, "Setup3");
    settled(&world, &mut h);
    program(&world, &mut h).expect_err("the question");
    let asked = questions(&world);
    assert!(asked.len() == 1 && asked[0].setup.as_deref() == Some("Setup2") && asked[0].fixtures[0].setup == "Setup3", "{asked:?}");
}

/// #10171: the slot runs out of the stock into a jaw that only touches it, and the jaw gets its tag.
#[test]
fn a_tag_of_a_jaw_against_the_casting_asks() {
    for first in [None, Some("Setup1")] {
        let (world, mut h) = job();
        super::at_the_post::slot_at(&world, -52.0, 0.0);
        plain_jaw(&world, &mut h, -54.0);
        if let Some(setup) = first {
            tag_for(&world, &mut h, setup);
        }
        tag_for(&world, &mut h, "Setup2");
        asks(&world, &mut h, JAW).unwrap_or_else(|why| panic!("{first:?}: {why}"));
    }
}

/// #10171: `PlaceModVisePair` puts the two jaws of Setup2 on a plate under the casting. The box of
/// Setup2 is 20 mm further along Y, so a jaw stands in the casting of Setup1.
#[test]
fn a_pair_of_jaws_of_another_setup_asks() {
    let (world, mut h) = job();
    let shift = 20.0;
    activate(&world, &mut h, "Setup2");
    let place = Location { pos: p(0.0, shift, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, place).expect("the box"));
    activate(&world, &mut h, "Setup1");
    let row = camcraft_app::modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adjustable) = (row.fixed(), row.adjustable());
    let table = plate::preset("770MX table 28 x 15 in").map(plate::PlatePreset::params).expect("preset");
    let (x, y) = table.grid().locate("C14").expect("hole");
    let under = Location { pos: p(-fixed.centre_x() - x, shift - 30.0 - fixed.face_offset - y, -10.0), ..Default::default() };
    let table = InsertPlate::new(&world, &table, Some("Setup2"), PlatePlacement::At(under)).expect("the plate");
    let name = table.name().to_owned();
    h.execute(&world, table);
    h.execute(&world, PlaceModVisePair::new(&world, &name, &fixed, &adjustable, "C14", 0.0).expect("the pair"));
    // The slot goes to the middle of the jaw that stands highest.
    let jaws = model::model_entities(&world).into_iter().filter(|(n, e)| *n != name && camcraft_app::fixture::def_of(&world, e).is_some());
    let boxes = jaws.filter_map(|(n, e)| model::entity_world_aabb(&world, &e).map(|b| (n, b)));
    let (jaw, b) = boxes.max_by(|a, b| a.1.max.z.total_cmp(&b.1.max.z)).expect("a jaw");
    super::at_the_post::slot_at(&world, f64::midpoint(b.min.x, b.max.x), f64::midpoint(b.min.y, b.max.y));
    settled(&world, &mut h);
    let end = program(&world, &mut h);
    let asked = questions(&world);
    assert!(end.is_err() && asked.iter().any(|q| q.fixtures.iter().any(|f| f.fixture == jaw)), "{jaw} {b:?}: {asked:?}");
}

/// A closed plate from X-20 to X280 with 5 x 5 round holes, Z-13 to Z7.
fn drilled_plate() -> Vec<Triangle> {
    let mut tris = Vec::new();
    for (row, column) in (0..5).flat_map(|r| (0..5).map(move |c| (r, c))) {
        let (x, y) = (30.0 + 60.0 * f64::from(column), 30.0 + 60.0 * f64::from(row));
        let ray = |i: i32| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / 32.0).sin_cos();
            (cos, sin, 30.0 / cos.abs().max(sin.abs()))
        };
        let hole = |i, z| { let (cos, sin, _) = ray(i); p(x + 5.0 * cos, y + 5.0 * sin, z) };
        let edge = |i, z| { let (cos, sin, r) = ray(i); p(x + r * cos, y + r * sin, z) };
        let mut quad = |a, b, c, d| tris.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        for i in 0..32 {
            let n = i + 1;
            quad(hole(i, 0.0), edge(i, 0.0), edge(n, 0.0), hole(n, 0.0));
            quad(hole(n, -20.0), edge(n, -20.0), edge(i, -20.0), hole(i, -20.0));
            quad(hole(n, -20.0), hole(i, -20.0), hole(i, 0.0), hole(n, 0.0));
            // The sides of the plate only, not those between two cells.
            let (a, b) = (edge(i, 0.0), edge(n, 0.0));
            if [f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y)].iter().any(|v| *v < 1e-6 || *v > 300.0 - 1e-6) {
                quad(edge(i, -20.0), edge(n, -20.0), edge(n, 0.0), edge(i, 0.0));
            }
        }
    }
    tris
}

/// #10171: a plate that the user imported and marked with its hole grid was read as one of
/// CamCraft. Its move and its tag posted with no word.
#[test]
fn an_imported_plate_with_a_hole_grid_asks() {
    for by_tag in [false, true] {
        let (world, mut h) = job();
        let setup = if by_tag { "Setup1" } else { "Setup2" };
        let import = ImportModel::from_mesh("Grid", Mesh::from_facets(drilled_plate()));
        h.execute(&world, ImportFixture::new(&world, import, Some(setup)).expect("the import"));
        h.execute(&world, SetPlateGrid::detect(&world, "Grid").expect("the grid"));
        // The slot is between two holes: the plate ends at X-20, and its holes are 60 mm apart.
        let to = Location { pos: p(-320.0, -150.0 + 30.0, 7.0), ..Default::default() };
        h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, "Grid", to).expect("the move"));
        if by_tag {
            h.execute(&world, TagFixture::new(&world, "Grid", Some("Setup2")).expect("the tag"));
        }
        asks(&world, &mut h, "Grid").unwrap_or_else(|why| panic!("by the tag={by_tag}: {why}"));
    }
}

fn import_shape(world: &World, h: &mut History, shape: Vec<Triangle>) {
    let import = ImportModel::from_mesh(JAW, Mesh::from_facets(shape));
    h.execute(world, ImportFixture::new(world, import, Some("Setup2")).expect("the fixture"));
}

/// #10199: a shape that is no closed solid. Its box is the steel, and a flat one has no end on the
/// axis where it is flat. One with a number that is not finite can be in each place,
/// and no yes covers it.
#[test]
fn a_shape_that_nobody_can_read_is_never_clear() {
    // From X-160 to X-10, with no facet that has its centre in the casting.
    let mut open = at(-85.0, 0.0, block(150.0, 240.0, 14.0));
    open.pop();
    let mut twice = open.clone();
    twice.extend(open.iter().map(|t| Triangle::new(t.a, t.c, t.b)));
    let facet = |z: f64| vec![Triangle::new(p(-150.0, -120.0, z), p(-150.0, 120.0, z), p(0.0, 0.0, z))];
    let rows = [
        ("a shell with a gap", open),
        ("a shell with a gap, drawn on both sides", twice),
        ("one facet in the slot", facet(6.5)),
        ("one facet 4 mm under the slot", facet(2.0)),
        ("a facet with no area", vec![Triangle::new(p(-150.0, 0.0, 6.0), p(0.0, 0.0, 6.0), p(-75.0, 0.0, 6.0))]),
        ("a facet on two points", vec![Triangle::new(p(-150.0, 0.0, 6.0), p(-150.0, 0.0, 6.0), p(0.0, 0.0, 6.0))]),
    ];
    let mut bad = Vec::new();
    for (what, shape) in rows {
        let (world, mut h) = job();
        import_shape(&world, &mut h, shape);
        if let Err(why) = asks(&world, &mut h, JAW) {
            bad.push(format!("{what}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
    let mut lost = at(400.0, 400.0, block(8.0, 8.0, 14.0));
    lost[0].a.x = f64::NAN;
    let (world, mut h) = job();
    import_shape(&world, &mut h, lost);
    settled(&world, &mut h);
    let why = program(&world, &mut h).expect_err("a number that is not finite, far away");
    assert!(why.contains(&format!("No yes covers '{JAW}' (Setup2)")), "{why}");
}

/// An open shell asks in the stock as each other body does, and asks nothing far from the work.
#[test]
fn an_open_shape_asks_near_the_work_only() {
    let mut open = block(30.0, 30.0, 14.0);
    open.pop();
    for (x, y, asks) in [(-400.0, 0.0, false), (40.0, 25.0, true)] {
        let (world, mut h) = job();
        let clear = program(&world, &mut h).expect("posts with no fixture");
        import_shape(&world, &mut h, open.clone());
        move_to(&world, &mut h, JAW, x, y);
        settled(&world, &mut h);
        assert_eq!(program(&world, &mut h).is_err(), asks, "X{x} Y{y}");
        assert_eq!(questions(&world).len(), usize::from(asks), "X{x} Y{y}");
        assert_eq!(super::at_the_post::with_a_yes(&world, &mut h), Ok(clear), "X{x} Y{y}: the same program");
    }
}
