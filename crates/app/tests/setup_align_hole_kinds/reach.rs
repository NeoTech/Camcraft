//! #10170: how far the space goes in which a fixture of another setup asks: under the work, over it, and round
//! the line about which a rotary turns it. Each test has a fixture that asks, and one further out that does not.
//! Provenance: our own jobs, over the rule in `docs/decisions/10170-one-question-at-the-post.md`.
use super::between_cuts::{body, made, select};
use super::no_proof::{document, slot, stock, tool, turned, with_a_rotary};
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

/// The turret of a lathe is beside the bar at each height. An upright tool never goes under its lowest cut.
#[test]
fn the_space_goes_under_the_bar_of_a_lathe_and_not_under_a_milled_block() {
    assert!(asks(turned("Lathe", 40.0), 0.0, (-20.0, -5.0)), "5 mm under the bar");
    assert!(!asks(turned("Lathe", 40.0), 0.0, (-2000.0, -1990.0)), "2 m under the bar");
    assert!(!asks(plain(30.0), 0.0, (-20.0, -5.0)), "5 mm under the block on a mill");
}

/// Steel that hangs 270 mm over the clearance height and beside the block: the head and the spindle come there.
#[test]
fn steel_high_over_the_work_asks() {
    assert!(asks(plain(30.0), 60.0, (300.0, 310.0)), "at each height over the work");
    assert!(!asks(plain(30.0), 3000.0, (300.0, 310.0)), "3 m beside it");
}

/// The clearance height is 400 mm over the line about which the rotary turns the work, so that place goes round
/// at 400 mm and more. The jaw stands at X350.
#[test]
fn the_space_goes_round_with_the_work_of_a_rotary() {
    let rotary = || {
        let (world, mut h) = plain(400.0);
        with_a_rotary(&world, &mut h);
        (world, h)
    };
    assert!(asks(rotary(), 350.0, (0.0, 20.0)), "the rotary");
    assert!(!asks(rotary(), 3000.0, (0.0, 20.0)), "far from the rotary");
    assert!(!asks(plain(400.0), 350.0, (0.0, 20.0)), "no rotary");
}
