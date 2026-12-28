//! The user's own bars under the stock, with numbers worked out by hand: a stock
//! 100 x 60 x 30 on Z 0 in a 125 mm vise on its floor.

use super::{choice, vise_of};
use crate::commands::vise_follow::StockInVise;
use crate::commands::vise_raise::{RaiseInVise, Under};
use crate::commands::{CreateSetup, History, InsertVise, SetStock, VisePlacement};
use crate::fixture_library::{ParallelSize, capture};
use crate::geometry::Point3;
use crate::schema::Location;
use crate::seat_check::facts::{On, vise_facts};
use crate::stock::StockShape;
use crate::world::new_world;
use crate::{fixture, model, project, seat_check, vise, vise_print};

type World = flecs_ecs::prelude::World;
const S: Option<&str> = Some("Setup1");

fn stock(world: &World, dz: f64) -> SetStock {
    SetStock::new(world, StockShape::Box { dx: 100.0, dy: 60.0, dz }, Location::default()).expect("stock")
}

fn job_of(dz: f64) -> (World, History, String) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, CreateSetup::new(&world, S, None).expect("Setup1"));
    h.execute(&world, stock(&world, dz));
    let p = vise::size("125 mm").expect("125 mm").half_open();
    let cmd = InsertVise::new(&world, &p, S, VisePlacement::FitStock).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    (world, h, name)
}

fn jaw() -> f64 {
    vise::size("125 mm").expect("125 mm").half_open().jaw_height
}

fn bars(height: f64) -> ParallelSize {
    ParallelSize { height, thickness: 8.0, length: None }
}

fn lay(world: &World, h: &mut History, vise: &str, under: Under) {
    h.execute(world, RaiseInVise::on(world, S, vise, under).expect("lies there"));
}

fn above(world: &World, vise: &str) -> f64 {
    vise_facts(world, S).into_iter().find(|f| f.vise == vise).and_then(|f| f.above).expect("over the jaws")
}

/// The height of the bars that carry the stock by the seat check, and are they chosen?
fn carried(world: &World, vise: &str) -> Option<(f64, bool)> {
    let f = vise_facts(world, S).into_iter().find(|f| f.vise == vise)?;
    match &f.sound()?.on {
        On::Steel { names, height } => Some((*height, vise_print::chosen(world, names.first()?))),
        _ => None,
    }
}

fn bars_name(world: &World) -> String {
    let all = fixture::tagged(world, S);
    all.into_iter().find(|(_, e)| fixture::def_of(world, e).is_some_and(|d| d.accessory.is_some())).expect("bars").0
}

#[test]
fn a_chosen_pair_keeps_its_height_to_the_bit_and_the_page_said_where_the_stock_stands() {
    let (world, mut h, vise) = job_of(30.0);
    let done = h.done_len();
    for high in [16.0, 18.0, 14.0] {
        let said = choice(&world, S, &vise).expect("room").room.above(bars(high)).expect("fits");
        assert!((said - (30.0 + high - jaw())).abs() < 1e-9, "{said}");
        lay(&world, &mut h, &vise, Under::Pair(bars(high)));
        assert_eq!(carried(&world, &vise), Some((high, true)));
        assert!((above(&world, &vise) - said).abs() < 1e-9, "{} is not {said}", above(&world, &vise));
        assert_eq!(fixture::tagged(&world, S).len(), 2, "one pair");
        assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
        assert_eq!(vise_of(&world, &bars_name(&world)), Some((S.map(str::to_owned), vise.clone())));
    }
    assert_eq!(h.done_len(), done + 3, "one undo step for each");
    assert!(h.undo(&world));
    assert_eq!(carried(&world, &vise), Some((18.0, true)));
    lay(&world, &mut h, &vise, Under::Floor);
    assert_eq!((carried(&world, &vise), fixture::tagged(&world, S).len()), (None, 1));
    assert!(h.undo(&world));
    assert_eq!(carried(&world, &vise), Some((18.0, true)));
}

#[test]
fn a_typed_height_makes_the_bars_no_longer_the_chosen_ones() {
    let (world, mut h, vise) = job_of(30.0);
    lay(&world, &mut h, &vise, Under::Pair(bars(16.0)));
    let want = 31.0 + 16.0 - jaw();
    if want >= 0.0 {
        lay(&world, &mut h, &vise, Under::Above(want));
        assert_eq!(carried(&world, &vise).map(|c| c.1), Some(false));
        assert!(h.undo(&world));
    }
    assert_eq!(carried(&world, &vise), Some((16.0, true)));
}

#[test]
fn the_pair_stays_when_the_stock_changes_and_after_a_save() {
    let (world, mut h, vise) = job_of(30.0);
    lay(&world, &mut h, &vise, Under::Pair(bars(16.0)));
    let before = above(&world, &vise);
    for dz in [42.0, 25.0] {
        let step = StockInVise::new(&world, S, stock(&world, dz));
        assert!(step.stayed().is_empty(), "{:?}", step.stayed());
        h.execute(&world, step);
        assert_eq!(carried(&world, &vise), Some((16.0, true)), "{dz}");
        assert!((above(&world, &vise) - (before + dz - 30.0)).abs() < 1e-9);
    }
    let text = project::to_json(&world).expect("saves");
    let again = new_world();
    project::from_json(&again, &text).expect("opens");
    assert_eq!(carried(&again, &vise), Some((16.0, true)));
}

/// Jaws that hold a small height are normal: 3 mm of grip is no finding. Under an edge,
/// and over the jaws, the bars are refused with the reason.
#[test]
fn a_grip_of_three_millimetres_is_taken_and_less_than_an_edge_is_not() {
    let (world, mut h, vise) = job_of(30.0);
    lay(&world, &mut h, &vise, Under::Pair(bars(jaw() - 3.0)));
    assert!((above(&world, &vise) - 27.0).abs() < 1e-9);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    let why = |high: f64| RaiseInVise::on(&world, S, &vise, Under::Pair(bars(high))).err().expect("refused").to_string();
    assert!(why(jaw() - 0.5).contains("less than 1 mm"), "{}", why(jaw() - 0.5));
    assert!(why(jaw() + 2.0).contains("higher than the jaws hold"), "{}", why(jaw() + 2.0));
    assert!(why(-4.0).contains("more than zero"), "{}", why(-4.0));
    assert!(why(f64::NAN).contains("more than zero"), "{}", why(f64::NAN));
    let thick = ParallelSize { thickness: 31.0, ..bars(16.0) };
    let why = RaiseInVise::on(&world, S, &vise, Under::Pair(thick)).err().expect("refused").to_string();
    assert!(why.contains("do not fit"), "{why}");
}

/// Real bars can leave the stock under the jaw tops, as the vise floor does.
#[test]
fn low_bars_leave_a_thin_stock_under_the_jaw_tops() {
    let (world, mut h, vise) = job_of(12.0);
    lay(&world, &mut h, &vise, Under::Pair(bars(14.0)));
    assert!((above(&world, &vise) - (26.0 - jaw())).abs() < 1e-9 && above(&world, &vise) < 0.0);
    assert_eq!(carried(&world, &vise), Some((14.0, true)));
}

/// Bars of the user that stand in the vise are theirs: no step takes them out.
#[test]
fn steel_that_the_user_put_there_is_named_and_stays() {
    let (world, mut h, vise) = job_of(30.0);
    let own = crate::accessory::Accessory::Block { length: 20.0, width: 20.0, height: 5.0 };
    let at = crate::commands::AccessoryPlacement::At(Location { pos: Point3::ZERO, ..Location::default() });
    h.execute(&world, crate::commands::InsertAccessory::new(&world, &own, S, at).expect("block"));
    for why in [
        choice(&world, S, &vise).err().expect("no choice"),
        RaiseInVise::on(&world, S, &vise, Under::Pair(bars(16.0))).err().expect("refused").to_string(),
    ] {
        assert!(why.contains("take it out first"), "{why}");
    }
    assert_eq!(fixture::tagged(&world, S).len(), 2);
}

/// A saved set-up keeps the bars, and not the height over the jaws, on another stock.
#[test]
fn a_saved_set_up_keeps_the_chosen_bars() {
    let (world, mut h, vise) = job_of(30.0);
    lay(&world, &mut h, &vise, Under::Pair(bars(16.0)));
    let stack = capture(&world, S).expect("saved");
    assert!(stack.fixed_parallels);
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, CreateSetup::new(&world, S, None).expect("Setup1"));
    h.execute(&world, stock(&world, 36.0));
    h.execute(&world, crate::commands::setup_stack::plan(&world, S, &stack).expect("goes in"));
    let vise = fixture::tagged(&world, S).into_iter().map(|(n, _)| n).find(|n| *n != bars_name(&world)).expect("a vise");
    assert_eq!(carried(&world, &vise), Some((16.0, true)));
    assert!((above(&world, &vise) - (52.0 - jaw())).abs() < 1e-9);
    assert!(model::find_by_name(&world, &vise).is_some());
}
