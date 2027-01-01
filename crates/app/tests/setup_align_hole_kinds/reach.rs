//! #10170: how far the space goes in which a fixture of another setup asks: under the work, over it and
//! beside it. Where something can turn the work there is no such space (`turned_asks`).
//! Provenance: our own jobs, over the rule in `docs/decisions/10170-one-question-at-the-post.md`.
use super::between_cuts::{body, made, select};
use super::no_proof::{document, slot, stock, tool};
use super::past_the_proof::SMALL;
use super::*;
use camcraft_app::commands::{LoadMachine, SetStockSourceOnly};
use camcraft_app::fixture_elsewhere::questions;

/// Is there a question for a jaw of 10 x 10 mm of Setup2 at this X, between these heights?
fn asks((world, mut h): (World, History), x: f64, heights: (f64, f64)) -> bool {
    body(&world, &mut h, "Jaw", (x, 0.0), (10.0, 10.0), heights);
    if let Ok(mark) = SetStockSourceOnly::new(&world, true) {
        h.execute(&world, mark);
    }
    made(&world, &mut h);
    !questions(&world).is_empty()
}

/// A slot at X0 in a block of 40 x 40 x 10 mm, from Z0 to Z10, on a mill with no rotary.
fn plain(clear: f64) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
    select(&world, &mut h, "LinuxCNC");
    stock(&world, &mut h, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, 0.0);
    tool(&world, &mut h, SMALL);
    slot(&world, &mut h, "Slot", SMALL, [0.0, 0.0], (10.0, clear));
    (world, h)
}

/// An upright tool never goes under its lowest cut.
#[test]
fn the_space_does_not_go_under_a_milled_block() {
    assert!(asks(plain(30.0), 0.0, (-5.0, 5.0)), "in the block");
    assert!(!asks(plain(30.0), 0.0, (-20.0, -5.0)), "5 mm under the block on a mill");
}

/// Steel that hangs 270 mm over the clearance height and beside the block: the head and the spindle come there.
#[test]
fn steel_high_over_the_work_asks() {
    assert!(asks(plain(30.0), 60.0, (300.0, 310.0)), "at each height over the work");
    assert!(!asks(plain(30.0), 3000.0, (300.0, 310.0)), "3 m beside it");
}

/// A clearance height of 400 mm makes the space no wider.
#[test]
fn a_high_clearance_makes_the_space_no_wider() {
    assert!(!asks(plain(400.0), 350.0, (0.0, 20.0)), "350 mm beside the work");
}
