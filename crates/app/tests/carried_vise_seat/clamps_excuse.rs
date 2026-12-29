//! #8387: a strap clamp that does not press excuses nothing: no lost vise or chuck, and
//! no other loose clamp. A wall that comes into the strap from its side is found.
//! Provenance: our own fixtures over plain clamping practice.

use super::super::one_rule::framed;
use super::alone::vise_at;
use super::clamps::{clamp, grid, turned};
use super::own_stock::{Job, VISE, block as slab, hold, holds, own, stock};
use super::skin::milled;
use super::*;

use camcraft_app::commands::MoveFixture;

/// The own block, and a vise or a chuck that lost it.
fn lost(vise: bool) -> (Job, String) {
    let mut j = own(true);
    let far = at(500.0, 0.0, 0.0);
    let name = if vise {
        hold(&mut j, false);
        j.1.execute(&j.0, MoveFixture::new(&j.0, VISE, far).expect("away"));
        VISE.to_owned()
    } else {
        clamp(&mut j, &Accessory::default_of("three_jaw_chuck").expect("chuck"), far)
    };
    (j, name)
}

fn level(world: &World, name: &str) -> Vec<Level> {
    seat_check::findings(world).iter().filter(|f| f.fixture == name).map(|f| f.level).collect()
}

#[test]
fn a_clamp_that_does_not_press_excuses_no_lost_vise_or_chuck() {
    for vise in [true, false] {
        // The toe of the last one is 152.4 mm off, and its heel block touches the stock.
        let rows = [("beside", 29.0, 32.03, 0.0), ("over", 31.0, 22.0, 0.0), ("in it", 25.0, 22.0, 0.0), ("its heel", 25.4, 184.4, 180.0)];
        for (what, height, x, deg) in rows {
            let (mut j, name) = lost(vise);
            clamp(&mut j, &strap(height), turned(x, 0.0, deg));
            if deg > 0.0 {
                // The strap presses on a block out there.
                clamp(&mut j, &block(25.4), at(175.0, 0.0, 0.0));
            }
            op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.5));
            assert_eq!(level(&j.0, &name), [Level::Hold], "{vise} {what}: {:?}", seat_check::findings(&j.0));
            assert!(posting::post_setup_unwritten(&j.0).is_err(), "{vise} {what}: it posts");
        }
        // One that presses, and one that is not read: a warning.
        for tilt in [0.0, 0.0005] {
            let (mut j, name) = lost(vise);
            let to = Location { rot: quat_from_axis_angle(0, tilt), ..at(22.0, 0.0, 0.0) };
            clamp(&mut j, &strap(29.0), to);
            assert_eq!(level(&j.0, &name), [Level::Unchecked], "{vise} {tilt}: {:?}", seat_check::findings(&j.0));
        }
    }
}

#[test]
fn an_empty_vise_is_spare_only_beside_a_clamp_that_presses() {
    // A hair over a touch, and a touch.
    for (off, right) in [(0.035, Level::Hold), (0.0, Level::Note)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        put(&world, &mut h, &strap(27.0 + off), at(22.0, 0.0, 0.0));
        let vise = vise_at(&world, &mut h, 300.0, 26.86, 0.0);
        assert_eq!(level(&world, &vise), [right], "{off}: {:?}", seat_check::findings(&world));
    }
    // Only its heel block stands on the shelf at Z 10. The strap points away.
    let (world, mut h) = milled(10.0, None);
    put(&world, &mut h, &strap(27.0), Location { rot: quat_from_axis_angle(2, std::f64::consts::PI), ..at(197.5, 0.0, 10.0) });
    let vise = vise_at(&world, &mut h, 300.0, 26.86, 0.0);
    assert_eq!(level(&world, &vise), [Level::Hold], "{:?}", seat_check::findings(&world));
}

/// The shelf at Z 10 is round a boss with its walls at X 45 and Y 25 and its top at Z 18.
#[test]
fn a_wall_of_a_cut_stock_that_is_just_in_the_strap_holds_the_post() {
    for (height, words) in [(10.0, "8.000 mm in its strap"), (12.0, "6.000 mm in its strap")] {
        for deep in [0.05, 0.1, 0.2, 0.35] {
            let (world, mut h) = milled(10.0, None);
            let name = put(&world, &mut h, &strap(height), at(45.0 - deep, 0.0, 0.0));
            let found = of(&world, Level::Hold);
            assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains(words), "{height} {deep}: {found:?}");
        }
    }
    // The corner of the boss is 0.2 mm in the long side of a strap at 45 degrees.
    let (out, back) = (0.5 * 31.75 - 0.2, 30.3);
    let r = std::f64::consts::FRAC_1_SQRT_2;
    for (off, words) in [(0.0, Some("8.000 mm in its strap")), (0.4, None)] {
        let (world, mut h) = milled(10.0, None);
        let to = turned(45.0 + r * (out + off - back), 25.0 + r * (out + off + back), -45.0);
        put(&world, &mut h, &strap(10.0), to);
        let found = seat_check::findings(&world);
        let right = words.map_or(found.is_empty(), |w| found.len() == 1 && found[0].level == Level::Hold && found[0].what.contains(w));
        assert!(right, "corner {off}: {found:?}");
    }
}

#[test]
fn two_loose_clamps_do_not_excuse_each_other() {
    let mut j = own(true);
    stock(&mut j, slab(53.72, 31.0), 0.0);
    // Each strap is over the stud and the heel block of the other.
    for (y, deg) in [(0.0, 0.0), (10.0, -5.0)] {
        clamp(&mut j, &strap(33.0), turned(22.0, y, deg));
    }
    let all = holds(&j.0);
    assert!(all.len() == 2 && all.iter().all(|t| t.contains("2.000 mm over the stock")), "{all:?}");
}

#[test]
fn a_fixture_that_goes_through_the_strap_is_not_pressed_on() {
    // Steps along the strap at Z 15.5, 31 and 46.5: the strap is at Z 31, 2 mm over the stock.
    for (steps, held) in [(2, 0), (3, 1)] {
        let mut j = own(true);
        clamp(&mut j, &strap(31.0), turned(22.0, 0.0, 0.0));
        clamp(&mut j, &Accessory::StepBlock { steps, rise: 15.5, run: 15.0, width: 20.0 }, turned(60.0, 0.0, -90.0));
        let all = holds(&j.0);
        assert!(all.len() == held && all.iter().all(|t| t.contains("2.000 mm over the stock")), "{steps}: {all:?}");
    }
}

#[test]
fn a_stock_in_two_pieces_is_said_beside_a_clamp_alone() {
    let (world, mut h) = framed(None, 0);
    put(&world, &mut h, &strap(27.0), at(20.0, 0.0, 0.0));
    let said = of(&world, Level::Unchecked);
    assert!(said.len() == 1 && said[0].what.contains("in 2 pieces"), "{said:?}");
}

/// A strap that is narrower than two cells of the grid gets the answer of a wide one.
#[test]
fn a_narrow_strap_over_a_stock_from_a_grid_is_read() {
    let thin = strap(29.0).with_dim("stud_diameter", 0.2).and_then(|a| a.with_dim("strap_width", 0.4)).expect("thin");
    // In the middle, and half on the stock: its side at Y 26.86 is known to a cell only.
    let rows = [(0.0, 5.0, Level::Hold, "5.000 mm over"), (0.0, -10.0, Level::Hold, "10.000 mm in its strap"), (26.86, 5.0, Level::Unchecked, "is not known")];
    for (y, gap, level, words) in rows {
        let (world, mut h, top) = grid();
        let name = put(&world, &mut h, &thin, at(115.0, y, top - 29.0 + gap));
        let found: Vec<_> = seat_check::findings(&world).into_iter().filter(|f| f.fixture == name).collect();
        assert!(found.len() == 1 && found[0].level == level && found[0].what.contains(words), "{y} {gap}: {found:?}");
    }
}
