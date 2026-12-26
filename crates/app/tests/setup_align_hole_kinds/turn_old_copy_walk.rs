//! #8790: the carried stock steps over a setup that has only an old copy of a
//! block. The question for a turn of the block under a fixture (#8877) must read
//! the same setup, also in the state after the step.
//! Provenance: point 4 of the start line of #8790 for the merge of #9027, over the
//! parent suite.
use super::turn_fixture_tag::{TURNS, ends, entity, notes, op_of, posts, slot_on_a_jaw};
use super::*;
use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteSetup, EditOperationParams, SetOperationSetup, SetSetupStockSource};
use camcraft_app::schema::{Operation, OperationMeta};
use camcraft_app::setup_relative::{same, transform_between};
use camcraft_app::setup_stock::{StockSource, effective_stock_setup, has_declared_stock};

const STILL: [f64; 3] = [0.0; 3];

fn made_from(source: &str) -> StockShape {
    StockShape::FromModel { source: source.into() }
}

fn activate(world: &World, h: &mut History, setup: &str) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
}

/// The stock of Setup1 is made from the jaw, which has a tag. Each setup between it
/// and the last one has an old copy that is made from the part and that nobody
/// edited. The last one has no block. `holds`: how each setup holds the part. `Cut`
/// is on the stock, in the setup `at`.
fn old_copies(holds: &[[f64; 3]], at: &str) -> (World, History) {
    let (world, mut h) = slot_on_a_jaw(true, STILL, 0.0);
    h.execute(&world, DeleteSetup::new(&world, "Setup2").expect("no setup without a block between"));
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, made_from("part"), Location::default()).expect("the stock before"));
    let last = holds.len();
    for k in 2..=last {
        let from = format!("Setup{}", k - 1);
        let from = (k < last).then_some(from.as_str());
        h.execute(&world, CreateSetup::new(&world, Some(&format!("Setup{k}")), from).expect("a setup"));
    }
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, made_from("jaw"), Location::default()).expect("the stock now"));
    for (k, deg) in holds.iter().enumerate().filter(|(_, deg)| **deg != STILL) {
        h.execute(&world, AlignPartToSetup::angles(&world, &format!("Setup{}", k + 1), *deg).expect("turn"));
    }
    for k in 2..last {
        let name = format!("Setup{k}");
        assert!(camcraft_app::setup::stock_entity(&world, Some(&name)).is_some(), "{name} has a block");
        assert!(!has_declared_stock(&world, Some(&name)), "{name}: a copy that nobody edited");
    }
    // Beside the part in each setup, so that only the question can hold the post.
    let mut on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
    let OpParams::Slot { a, b, .. } = &mut on_stock.params else { panic!("expected Slot") };
    (a.x, b.x) = (100.0, 120.0);
    entity(&world, "Cut").entity_view(&world).set(on_stock);
    if at != "Setup1" {
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some(at)).expect("the setup"));
    }
    entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
    (world, h)
}

/// The setup whose block the last setup cuts, and how the block stands there.
fn block_of(world: &World, last: &str) -> (String, Location) {
    let origin = effective_stock_setup(world, Some(last)).expect("a carried block");
    let turn = transform_between(world, &origin, last).expect("a turn");
    (origin, turn)
}

/// Each row: how the setups hold the part, the setup of a second operation and
/// whether it is suppressed, the setup that turns and its angles, the setup that has
/// the block before and after it, whether that block turns or is another one, and
/// whether the user is asked. A question with no change is one confirmation; a
/// change with no question is a fault.
#[test]
fn a_turn_of_a_setup_asks_by_the_block_that_the_program_cuts() {
    let (a, b) = (TURNS[0], TURNS[1]);
    let three = vec![STILL, STILL, a];
    let four = vec![STILL, a, a, b];
    let rows = [
        // Setup2 has an old copy and no operation: the block is the one of Setup1.
        (&three, None, ("Setup1", b), ("Setup1", "Setup1"), true, true),
        (&three, None, ("Setup2", b), ("Setup1", "Setup1"), false, false),
        (&three, None, ("Setup3", b), ("Setup1", "Setup1"), true, true),
        // An operation in Setup2 cuts the old copy.
        (&three, Some(("Setup2", false)), ("Setup2", b), ("Setup2", "Setup1"), true, true),
        (&three, Some(("Setup2", true)), ("Setup2", b), ("Setup1", "Setup1"), false, false),
        // The old copy is in Setup3, behind a setup that turns the block.
        (&four, None, ("Setup1", b), ("Setup1", "Setup1"), true, true),
        (&four, None, ("Setup4", STILL), ("Setup1", "Setup1"), true, true),
        (&four, Some(("Setup3", true)), ("Setup1", b), ("Setup1", "Setup1"), true, true),
        // A suppression can give the block of the other one: a question.
        (&four, Some(("Setup3", false)), ("Setup1", b), ("Setup3", "Setup3"), false, true),
    ];
    let mut bad = Vec::new();
    for (holds, second, (turned, deg), (from, to), changes, asks) in rows {
        let row = format!("{holds:?} second={second:?}: {turned} to {deg:?}");
        let last = format!("Setup{}", holds.len());
        let (world, mut h) = old_copies(holds, &last);
        if let Some((at, off)) = second {
            activate(&world, &mut h, at);
            let op = op_of(&world, "Cut");
            h.execute(&world, CreateOperation::new(&world, "Mid", &op.tool, SrcRef::Stock, op.params).expect("create"));
            if off {
                h.execute(&world, EditOperationParams::with_suppressed(&world, "Mid", true).expect("suppress"));
            }
        }
        let (places, before) = (ends(&op_of(&world, "Cut")), block_of(&world, &last));
        h.execute(&world, AlignPartToSetup::angles(&world, turned, deg).expect("turn"));
        let after = block_of(&world, &last);
        let moved = before.0 != after.0 || !same(Some(before.1), Some(after.1));
        let said = notes(&world, "Cut");
        let want: &[&str] = if asks { &[LOOSE] } else { &[] };
        let stay = turned == last || ends(&op_of(&world, "Cut")) == places;
        let back = h.undo(&world) && notes(&world, "Cut").is_empty() && h.redo(&world) && notes(&world, "Cut") == said;
        if second.is_some_and(|(_, off)| !off) {
            h.execute(&world, GenerateOperation::new(&world, "Mid").expect("its path"));
        }
        let post = posts(&world, &mut h);
        let held = post.as_ref().is_err_and(|why| why.contains(LOOSE));
        let origins = (before.0.as_str(), after.0.as_str());
        if !(origins == (from, to) && moved == changes && said == want && stay && back && held == asks && post.is_ok() != asks) {
            bad.push(format!("{row}: block of {origins:?}, moved={moved}, {said:?}, stay={stay}, undo/redo={back}, post={:?}", post.map(|_| "posts")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// `Cut` is on the old copy in Setup3, and goes to Setup4 in the same hold, which
/// takes what is left. With `Cut` gone Setup3 is empty, so the block is the one of
/// Setup1, which stands turned there.
#[test]
fn an_operation_that_leaves_its_old_copy_empty_asks() {
    let a = TURNS[0];
    let (world, mut h) = old_copies(&[STILL, a, a, a], "Setup3");
    h.execute(&world, SetSetupStockSource::new(&world, "Setup4", StockSource::FromPrevious).expect("what is left"));
    h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup4")).expect("Setup4"));
    assert_eq!(block_of(&world, "Setup4").0, "Setup1");
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
}
