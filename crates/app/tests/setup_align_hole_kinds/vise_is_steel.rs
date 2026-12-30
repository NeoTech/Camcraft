//! #10171: a vise or a plate of CamCraft is the part of no stock (#9881), but it is steel. When
//! no check of the setup that cuts reads it any more, the operation asks for a review, as it
//! does for each other fixture (#10060, #10111).
//! Provenance: the two jobs of the issue and the rows of its comments, over the job of
//! `turn_fixture_casting`.
use super::import_into_casting::{source, typed_heights};
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::version_into_casting::{at, end_and_middle, insert_plate_in, insert_vise_in, move_to, reopened};
use super::version_places::own_notes;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{ActivateSetup, CreatePatternFolder, CreateSetup, ImportFixture, InsertPlate, InsertVise, MarkOperationReviewed, PlaceModVisePair, PlatePlacement, SetPlateGrid, SetVise, TagFixture, VisePlacement};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::{plate, vise};

/// The slot is from X-34 to X-26 in a casting whose side is at X-50.
const THROUGH_THE_SLOT: f64 = -25.0;
const BESIDE: f64 = -55.0;

/// The casting with the Slot on the stock or on the part, and a vise or a plate of `setup` that
/// ends at X`end`.
fn job(plate: bool, part: bool, setup: &str, end: f64) -> (World, History, String) {
    let put = |w: &World, h: &mut History, pos| if plate { insert_plate_in(w, h, setup, pos) } else { insert_vise_in(w, h, setup, pos) };
    let (world, mut h) = casting();
    let body = put(&world, &mut h, Point3::ZERO);
    let facets = model::facets_of(&world, &model::find_by_name(&world, &body).expect("the body")).expect("its shape");
    let (reach, middle) = end_and_middle(&facets);
    let (world, mut h) = casting();
    typed_heights(&world, OpType::Slot);
    if part {
        source(&world, "part");
    }
    let body = put(&world, &mut h, Point3::new(end - reach, -middle, 0.0));
    (world, h, body)
}

fn tag(world: &World, h: &mut History, body: &str, setup: &str) {
    h.execute(world, TagFixture::new(world, body, Some(setup)).expect("the tag"));
}

/// The Slot has the one note, and it holds the post.
fn held_by_note(world: &World, h: &mut History) -> bool {
    own_notes(world, "Slot") == [LOOSE] && program(world, h).is_err_and(|why| why.contains("Slot") && why.contains(LOOSE))
}

/// The first test of the issue. The check of Setup1 holds the post before the tag, and the note
/// holds it after the tag, until the review.
#[test]
fn a_tag_of_a_vise_or_a_plate_to_another_setup_asks() {
    let mut bad = Vec::new();
    for (plate, part) in [(false, false), (false, true), (true, false), (true, true)] {
        let (world, mut h, body) = job(plate, part, "Setup1", THROUGH_THE_SLOT);
        let row = format!("plate={plate}, on the part={part}");
        if !own_notes(&world, "Slot").is_empty() || !program(&world, &mut h).is_err_and(|why| why.contains(&body)) {
            bad.push(format!("{row}: the check of Setup1 does not hold the job"));
        }
        tag(&world, &mut h, &body, "Setup2");
        if !held_by_note(&world, &mut h) {
            bad.push(format!("{row}: {:?}, {:?}", own_notes(&world, "Slot"), program(&world, &mut h).map(|p| p.len())));
        }
        h.execute(&world, MarkOperationReviewed::new(&world, "Slot").expect("review"));
        if let Err(why) = program(&world, &mut h) {
            bad.push(format!("{row}: after the review: {why}"));
        }
        // The same tag again changes nothing. The tag back brings the check of Setup1 back.
        for setup in ["Setup2", "Setup1"] {
            tag(&world, &mut h, &body, setup);
            if !own_notes(&world, "Slot").is_empty() {
                bad.push(format!("{row}: asks at the next tag of {setup}"));
            }
        }
        if !program(&world, &mut h).is_err_and(|why| why.contains(&body)) {
            bad.push(format!("{row}: Setup1 does not read the body again"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The second test of the issue: no cut of Setup1 meets the vise.
#[test]
fn a_tag_of_a_vise_or_a_plate_beside_the_casting_asks_nothing() {
    for (plate, part) in [(false, false), (false, true), (true, false), (true, true)] {
        let (world, mut h, body) = job(plate, part, "Setup1", BESIDE);
        tag(&world, &mut h, &body, "Setup2");
        assert!(own_notes(&world, "Slot").is_empty(), "plate={plate}, on the part={part}");
        assert!(program(&world, &mut h).is_ok(), "plate={plate}, on the part={part}: posts");
    }
}

/// The third test of the issue.
#[test]
fn the_answer_to_the_tag_of_a_vise_stays_in_the_file_and_in_the_undo() {
    let (world, mut h, body) = job(false, false, "Setup1", THROUGH_THE_SLOT);
    tag(&world, &mut h, &body, "Setup2");
    assert!(h.undo(&world) && own_notes(&world, "Slot").is_empty(), "undo");
    assert!(h.redo(&world) && own_notes(&world, "Slot") == [LOOSE], "redo");
    let (read, mut again) = reopened(&world);
    assert!(held_by_note(&read, &mut again), "opened again before the review");
    h.execute(&world, MarkOperationReviewed::new(&world, "Slot").expect("review"));
    let (read, mut again) = reopened(&world);
    assert!(own_notes(&read, "Slot").is_empty() && program(&read, &mut again).is_ok(), "opened again after the review");
}

/// The Slot at X-30 along Y, from Y0 to `end`. The side of the casting is at Y-30.
fn slot_to(world: &World, end: f64) {
    let e = model::find_by_name(world, "Slot").expect("the slot");
    let mut op = model::operation_of(world, &e).expect("params");
    let OpParams::Slot { a, b, .. } = &mut op.params else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y)) = ((-30.0, 0.0), (-30.0, end));
    e.entity_view(world).set(op);
}

/// The vise of Setup1 with its jaws against the casting.
fn hold(world: &World, h: &mut History) -> String {
    let cmd = InsertVise::new(world, &vise::size("6 in").expect("size").half_open(), Some("Setup1"), VisePlacement::FitStock).expect("the vise");
    let body = cmd.name().to_owned();
    h.execute(world, cmd);
    body
}

/// A vise that holds the casting only touches it. The slot runs out over the side of the casting
/// into a jaw, by itself or by its second copy in a pattern folder, or it stays in the casting.
#[test]
fn a_tag_of_the_vise_that_holds_the_casting_asks_when_the_tool_meets_its_jaw() {
    let mut bad = Vec::new();
    for (end, copy, part, meets) in [(-40.0, false, false, true), (-40.0, false, true, true), (-10.0, true, false, true), (-10.0, false, false, false), (-10.0, false, true, false)] {
        let row = format!("to Y{end}, copy={copy}, on the part={part}");
        let (world, mut h) = casting();
        typed_heights(&world, OpType::Slot);
        slot_to(&world, end);
        if part {
            source(&world, "part");
        }
        if copy {
            let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 32.0 };
            h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Slot".into()]).expect("the folder"));
        }
        let body = hold(&world, &mut h);
        let before = program(&world, &mut h);
        if meets && !before.as_ref().is_err_and(|why| why.contains(&body)) {
            bad.push(format!("{row}: Setup1 does not hold the job: {before:?}"));
        }
        tag(&world, &mut h, &body, "Setup2");
        if own_notes(&world, "Slot").is_empty() == meets || (meets && !held_by_note(&world, &mut h)) {
            bad.push(format!("{row}: {:?}, {:?}", own_notes(&world, "Slot"), program(&world, &mut h).map(|p| p.len())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A plain jaw against the casting has the same gap at its tag. It has the tag of Setup1 before,
/// or no tag: then the gouge check of Setup1 reads it.
#[test]
fn a_tag_of_a_plain_jaw_against_the_casting_asks_when_the_tool_meets_it() {
    let mut bad = Vec::new();
    for (tagged, end) in [(true, -40.0), (false, -40.0), (true, -10.0), (false, -10.0)] {
        let (world, mut h) = casting();
        typed_heights(&world, OpType::Slot);
        slot_to(&world, end);
        // From Y-50 to the side of the casting.
        let import = ImportModel::from_mesh("Jaw", Mesh::from_facets(at(-30.0, -40.0, block(20.0, 20.0, 20.0))));
        if tagged {
            h.execute(&world, ImportFixture::new(&world, import, Some("Setup1")).expect("the jaw of Setup1"));
        } else {
            h.execute(&world, import);
        }
        reviewed(&world, &mut h);
        let before = program(&world, &mut h);
        let asks = end == -40.0;
        if asks && before.is_ok() {
            bad.push(format!("tagged={tagged}: Setup1 does not hold the job"));
        }
        tag(&world, &mut h, "Jaw", "Setup2");
        if own_notes(&world, "Slot").is_empty() == asks || (asks && !held_by_note(&world, &mut h)) {
            bad.push(format!("tagged={tagged}, to Y{end}: {:?}, {:?}", own_notes(&world, "Slot"), program(&world, &mut h).map(|p| p.len())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The check of Setup1 never read a vise of Setup2, so its tag of Setup3 changes nothing for
/// the Slot of Setup1.
#[test]
fn a_tag_between_two_other_setups_asks_nothing() {
    for plate in [false, true] {
        let (world, mut h, body) = job(plate, false, "Setup2", THROUGH_THE_SLOT);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
        reviewed(&world, &mut h);
        program(&world, &mut h).expect("posts after the review of the insert");
        tag(&world, &mut h, &body, "Setup3");
        assert!(own_notes(&world, "Slot").is_empty(), "plate={plate}: {:?}", own_notes(&world, "Slot"));
    }
}

/// `PlaceModVisePair` puts the two jaws of Setup2 on a plate under the casting. The box of
/// Setup2 is 20 mm further along Y, so a jaw stands in the casting of Setup1.
#[test]
fn a_pair_of_jaws_of_another_setup_in_the_casting_asks() {
    let (world, mut h) = casting();
    let shift = 20.0;
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let place = Location { pos: Point3::new(0.0, shift, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, place).expect("the box"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let row = camcraft_app::modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adjustable) = (row.fixed(), row.adjustable());
    let table = plate::preset("770MX table 28 x 15 in").map(plate::PlatePreset::params).expect("preset");
    let (x, y) = table.grid().locate("C14").expect("hole");
    let under = Location { pos: Point3::new(-fixed.centre_x() - x, shift - 30.0 - fixed.face_offset - y, -10.0), ..Default::default() };
    let table = InsertPlate::new(&world, &table, Some("Setup2"), PlatePlacement::At(under)).expect("the plate");
    let name = table.name().to_owned();
    h.execute(&world, table);
    assert!(own_notes(&world, "Slot").is_empty(), "the plate is under the casting: {:?}", own_notes(&world, "Slot"));
    h.execute(&world, PlaceModVisePair::new(&world, &name, &fixed, &adjustable, "C14", 0.0).expect("the pair"));
    assert!(held_by_note(&world, &mut h), "{:?}", own_notes(&world, "Slot"));
}

/// A new size of a vise of the own setup asks nothing: its strike check reads the new shape.
#[test]
fn a_new_opening_of_the_vise_asks_for_another_setup_only() {
    for (setup, asks) in [("Setup1", false), ("Setup2", true)] {
        let (world, mut h, body) = job(false, false, setup, THROUGH_THE_SLOT);
        reviewed(&world, &mut h);
        h.execute(&world, SetVise::opening(&world, &body, 40.0).expect("the opening"));
        assert_eq!(!own_notes(&world, "Slot").is_empty(), asks, "{setup}: {:?}", own_notes(&world, "Slot"));
        assert!(h.undo(&world) && own_notes(&world, "Slot").is_empty(), "{setup}: undo");
    }
}

/// A vise or a plate of Setup2 that a move or an insert brings into the casting asks, and one
/// of the own setup asks nothing: its strike check reads it.
#[test]
fn a_vise_or_a_plate_that_comes_into_the_casting_asks_for_another_setup_only() {
    let mut bad = Vec::new();
    for (plate, part) in [(false, false), (false, true), (true, false), (true, true)] {
        for (setup, end, asks) in [("Setup2", THROUGH_THE_SLOT, true), ("Setup2", BESIDE, false), ("Setup1", THROUGH_THE_SLOT, false)] {
            let row = format!("plate={plate}, on the part={part}, {setup}, X{end}");
            let (world, mut h, body) = job(plate, part, setup, end);
            if !own_notes(&world, "Slot").is_empty() != asks || (asks && !held_by_note(&world, &mut h)) {
                bad.push(format!("{row}: the insert: {:?}", own_notes(&world, "Slot")));
            }
            let to = model::transform_of(&world, &model::find_by_name(&world, &body).expect("the body")).expect("its place").pos;
            // Away, and back to the same place.
            reviewed(&world, &mut h);
            move_to(&world, &mut h, &body, 400.0, 400.0);
            if !own_notes(&world, "Slot").is_empty() {
                bad.push(format!("{row}: the move out asks"));
            }
            move_to(&world, &mut h, &body, to.x, to.y);
            if !own_notes(&world, "Slot").is_empty() != asks || (asks && !held_by_note(&world, &mut h)) {
                bad.push(format!("{row}: the move in: {:?}", own_notes(&world, "Slot")));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The usual second setup in a plain block: the plate of Setup2 stands in the raw stock of Setup1,
/// and it asks only when the slot goes down into it. The block is from Z0 to Z20, and the top of the plate is at Z5.
#[test]
fn a_plate_of_the_next_setup_in_a_plain_block_asks_where_the_tool_goes() {
    for (floor_z, path, asks) in [(6.0, true, false), (2.0, true, true), (6.0, false, true)] {
        let (world, mut h) = casting();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("the block"));
        floor(&world, floor_z);
        reviewed(&world, &mut h);
        if path {
            h.execute(&world, GenerateOperation::new(&world, "Slot").expect("the path"));
        }
        insert_plate_in(&world, &mut h, "Setup2", Point3::new(-150.0, -150.0, 5.0));
        assert_eq!(!own_notes(&world, "Slot").is_empty(), asks, "slot to Z{floor_z}, path={path}");
    }
}

/// An operation that has the tagged body as its only source cuts that body: its path meets it
/// by intent, so the tag asks nothing.
#[test]
fn a_tag_of_the_body_that_the_operation_cuts_asks_nothing() {
    let (world, mut h) = casting();
    // The Slot goes 3 mm into the body.
    source(&world, "part");
    h.execute(&world, GenerateOperation::new(&world, "Slot").expect("the path"));
    tag(&world, &mut h, "part", "Setup2");
    assert!(own_notes(&world, "Slot").is_empty(), "{:?}", own_notes(&world, "Slot"));
}

/// A closed plate from X0 Y0 to X300 Y300, Z-20 to Z0, with 5 x 5 round holes. Each cell of 60 mm
/// is a ring of 32 parts from its hole to its square.
fn drilled_plate() -> Vec<Triangle> {
    let mut tris = Vec::new();
    for (row, column) in (0..5).flat_map(|r| (0..5).map(move |c| (r, c))) {
        let (x, y) = (30.0 + 60.0 * f64::from(column), 30.0 + 60.0 * f64::from(row));
        let ray = |i: i32| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / 32.0).sin_cos();
            (cos, sin, 30.0 / cos.abs().max(sin.abs()))
        };
        let hole = |i, z| { let (cos, sin, _) = ray(i); Point3::new(x + 5.0 * cos, y + 5.0 * sin, z) };
        let edge = |i, z| { let (cos, sin, r) = ray(i); Point3::new(x + r * cos, y + r * sin, z) };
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

/// A plate that the user imported, and that `SetPlateGrid` marked as a plate, is read as one of
/// CamCraft. Its move into the casting and its tag of Setup2 posted with no word.
#[test]
fn an_imported_plate_with_a_hole_grid_asks_as_a_plate_of_camcraft() {
    let mut bad = Vec::new();
    for (part, by_tag) in [(false, false), (true, false), (false, true), (true, true)] {
        let row = format!("on the part={part}, by the tag={by_tag}");
        let (drawn, _, plate) = job(true, part, "Setup2", THROUGH_THE_SLOT);
        let e = model::find_by_name(&drawn, &plate).expect("the plate");
        let place = model::transform_of(&drawn, &e).expect("its place");

        let (world, mut h) = casting();
        typed_heights(&world, OpType::Slot);
        if part {
            source(&world, "part");
        }
        let setup = if by_tag { "Setup1" } else { "Setup2" };
        let import = ImportModel::from_mesh("Grid", Mesh::from_facets(drilled_plate()));
        h.execute(&world, ImportFixture::new(&world, import, Some(setup)).expect("the import"));
        h.execute(&world, SetPlateGrid::detect(&world, "Grid").expect("the grid"));
        move_to(&world, &mut h, "Grid", 400.0, 400.0);
        reviewed(&world, &mut h);
        move_to(&world, &mut h, "Grid", place.pos.x, place.pos.y);
        if by_tag {
            if !own_notes(&world, "Slot").is_empty() {
                bad.push(format!("{row}: the move asks its own setup"));
            }
            tag(&world, &mut h, "Grid", "Setup2");
        }
        if !held_by_note(&world, &mut h) {
            bad.push(format!("{row}: {:?}", own_notes(&world, "Slot")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
