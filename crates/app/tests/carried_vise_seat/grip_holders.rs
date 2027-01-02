//! #9505: the holders that did not ask for the small grip: plain soft jaws, the blocks
//! of a mod vise, and a vise beside a longer pair of parallels.
//! Provenance: our own fixtures; the rows are those of the issue.

use super::super::own_moved::put as put_own;
use super::super::own_stock::{Job, own};
use super::grip_material::{mesh_from, mesh_stock};
use super::*;

use camcraft_app::commands::DeleteFixture;
use camcraft_app::geometry::quat_from_axis_angle;
use camcraft_app::vise_grip;

/// A stock of two jaw faces 53.72 apart: a bar at the back one, and a leg `wide` mm wide
/// at `x` to the front one.
fn legged(wide: f64, x: f64) -> Mesh {
    let p = Point3::new;
    let mut all = cube(p(x.min(0.0) - 35.0, 20.0, 0.0), p(x.max(0.0) + 35.0, 26.86, 29.0)).facets.to_vec();
    all.extend(cube(p(x - 0.5 * wide, -26.86, 0.0), p(x + 0.5 * wide, 20.0, 29.0)).facets.iter().copied());
    Mesh::from_facets(all)
}

/// The small grips that are said, each on its fixture.
fn small(world: &World) -> Vec<(String, String)> {
    let all = seat_check::findings(world);
    all.into_iter().filter(|f| f.kind == "fixture_grip_small" && f.level == Level::Unchecked).map(|f| (f.fixture, f.what)).collect()
}

/// One small grip, on `fixture`, with `words`.
fn says(world: &World, fixture: &str, words: &str) {
    let said = small(world);
    assert!(said.len() == 1 && said[0].0 == fixture && said[0].1.contains(words), "{fixture}, {words}: {:?}", seat_check::findings(world));
}

fn silent(world: &World) {
    assert!(small(world).is_empty(), "{:?}", seat_check::findings(world));
}

/// A vise with a pair of plain soft jaws at the faces of the leg.
fn in_soft_jaws(wide: f64) -> (Job, String) {
    let mut j = own(false);
    mesh_from(&mut j, "billet", legged(wide, 0.0));
    let face = 26.86;
    let p = low_vise(20.0).with_opening(2.0 * (face + 25.0));
    let cmd = InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, face + 25.0, 0.0))).expect("vise");
    let vise = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let jaw = soft(20.0, None);
    put_own(&mut j, &jaw, at(0.0, face, 0.0));
    put_own(&mut j, &jaw, Location { pos: Point3::new(0.0, -face, 0.0), rot: quat_from_axis_angle(2, std::f64::consts::PI) });
    (j, vise)
}

#[test]
fn soft_jaws_say_a_small_grip() {
    let (j, vise) = in_soft_jaws(0.5);
    says(&j.0, &vise, "only 0.500 mm of the stock is still between its jaws");
    silent(&in_soft_jaws(3.0).0.0);
}

#[test]
fn a_nest_hushes_no_plain_jaw_across_from_it() {
    // The back jaw has a narrow recess, and the bar lies against the face beside it.
    for (wide, says_it) in [(0.5, true), (3.0, false)] {
        let mut j = own(false);
        mesh_from(&mut j, "billet", legged(wide, 0.0));
        let face = 26.86;
        let p = low_vise(20.0).with_opening(2.0 * (face + 25.0));
        let cmd = InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, face + 25.0, 0.0))).expect("vise");
        let vise = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        let recess = Nest { shape: NestShape::Outline { loops: vec![vec![[-5.0, -1.0], [5.0, -1.0], [5.0, 3.0], [-5.0, 3.0]]] }, depth: 20.0, clearance: 0.0 };
        put_own(&mut j, &soft(20.0, Some(recess)), at(0.0, face, 0.0));
        put_own(&mut j, &soft(20.0, None), Location { pos: Point3::new(0.0, -face, 0.0), rot: quat_from_axis_angle(2, std::f64::consts::PI) });
        if says_it {
            says(&j.0, &vise, "only 0.500 mm of the stock is still between its jaws");
        } else {
            silent(&j.0);
        }
    }
}

/// A mod vise pair on a plate, closed on the raw block; then the leg is the stock.
fn in_mod_blocks(wide: f64) -> (Job, String) {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let mut j = own(false);
    let corner = at(-3.5 * 25.4, -26.86 - fixed.face_offset - 2.5 * 25.4, 0.0);
    let cmd = InsertPlate::new(&j.0, &params, None, PlatePlacement::At(corner)).expect("plate");
    let plate = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let cmd = PlaceModVisePair::new(&j.0, &plate, &fixed, &adj, "C3", 0.0).expect("fits");
    let first = cmd.names().0.to_owned();
    j.1.execute(&j.0, cmd);
    // The leg stands in front of the middle of the fixed block.
    let x = pose(&j.0, &first).x + fixed.centre_x();
    mesh_from(&mut j, "billet", legged(wide, x));
    (j, plate)
}

#[test]
fn mod_vise_blocks_say_a_small_grip() {
    let (j, plate) = in_mod_blocks(0.5);
    says(&j.0, &plate, "only 0.500 mm of the stock is still between its blocks");
    silent(&in_mod_blocks(3.0).0.0);
}

/// A faced block with `overlap` mm of its height between the jaws of a vise, on a pair
/// of parallels that is longer than the jaws.
fn on_a_long_pair(overlap: f64) -> (World, String) {
    let (world, mut h, low) = super::law::turned_over(RAW);
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(53.72);
    let floor = low + overlap - vise_grip::jaw_reach(&p);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, 26.86, floor))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let pair = Accessory::Parallels { height: low - floor, thickness: 3.175, length: 152.4, spacing: 40.0 };
    put(&world, &mut h, &pair, at(0.0, 0.0, floor));
    (world, vise)
}

#[test]
fn a_vise_with_a_sliver_beside_a_longer_pair_says_it() {
    let (world, vise) = on_a_long_pair(0.05);
    says(&world, &vise, "only 0.050 mm");
    silent(&on_a_long_pair(3.0).0);
}

#[test]
fn a_vise_with_a_hold_hushes_no_small_top() {
    // A corner of the block is under the stock. The moving jaw of the vise stands 10 mm off
    // it, and the vise is 50 mm wide and ends before the block.
    let mut p = vise::size("125 mm").expect("125 mm").half_open().with_opening(63.72);
    (p.jaw_width, p.width) = (50.0, 50.0);
    for (x, says_it) in [(45.642, true), (43.142, false)] {
        let mut j = own(false);
        let to = Location { pos: Point3::new(x, 0.0, -20.0), rot: quat_from_axis_angle(2, std::f64::consts::FRAC_PI_4) };
        let cmd = InsertAccessory::new(&j.0, &Accessory::Block { length: 20.0, width: 20.0, height: 20.0 }, None, AccessoryPlacement::At(to)).expect("block");
        let block = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        let floor = 10.0 - vise_grip::jaw_reach(&p);
        let cmd = InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 26.86, floor))).expect("vise");
        let vise = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        assert!(of(&j.0, Level::Hold).iter().any(|f| f.fixture == vise), "the vise has a hold: {:?}", seat_check::findings(&j.0));
        let said: Vec<_> = small(&j.0).into_iter().filter(|f| f.0 == block).collect();
        assert!(if says_it { said.len() == 1 && said[0].1.contains("only 0.707 mm") } else { said.is_empty() }, "{x}: {:?}", seat_check::findings(&j.0));
    }
}

/// The faced job that is taken over, and the highest X of its stock. A block of 20 mm under
/// the low face for each of `reach`: so far over that side, and 0 for one under the middle.
fn on_blocks(reach: &[f64]) -> (World, Vec<String>) {
    let (world, mut h, low) = super::law::turned_over(RAW);
    let side = held_box(&world).max.x;
    let block = Accessory::Block { length: 20.0, width: 20.0, height: 20.0 };
    let names = reach
        .iter()
        .map(|&over| {
            let x = if over == 0.0 { 0.0 } else { side + 10.0 - over };
            put(&world, &mut h, &block, at(x, 0.0, low - 20.0))
        })
        .collect();
    (world, names)
}

/// The box of the stock that Setup2 takes over.
fn held_box(world: &World) -> camcraft_app::geometry::Aabb {
    let held = camcraft_app::held_stock::held(world, Some("Setup2")).expect("known").expect("carried");
    held.whole().expect("box")
}

#[test]
fn a_block_under_a_sliver_of_a_taken_over_stock_says_it() {
    // The columns see no stock over so little: the block did not count at all.
    for over in [0.1, 0.5] {
        let (world, names) = on_blocks(&[over]);
        says(&world, &names[0], &format!("only {over:.3} mm of the stock is still on it"));
    }
    silent(&on_blocks(&[-0.5]).0);
}

#[test]
fn a_sliver_beside_a_block_that_carries_is_silent() {
    silent(&on_blocks(&[0.0, 0.1]).0);
}

/// A stock of `boxes` on a plate of 12 x 12 in: its foot is far over 10,000 mm2.
fn on_a_wide_plate(boxes: &[(Point3, Point3)]) -> (Job, String) {
    let mut j = own(false);
    mesh_stock(&mut j, "billet", boxes);
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(&j.0, &params, None, PlatePlacement::At(at(-152.4, -152.4, 0.0))).expect("plate");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    (j, name)
}

#[test]
fn a_thin_wall_on_a_wide_plate_says_its_width() {
    let p = Point3::new;
    let (j, plate) = on_a_wide_plate(&[
        (p(29.5, -24.0, 0.0), p(30.0, 24.0, 29.0)),
        (p(-30.0, -24.0, 0.0), p(-29.5, 24.0, 29.0)),
        (p(-30.0, 23.5, 0.0), p(30.0, 24.0, 29.0)),
        (p(-30.0, -24.0, 0.0), p(30.0, -23.5, 29.0)),
    ]);
    says(&j.0, &plate, "only 0.500 mm of the stock is still on it");
    // A full plate on it has more than the places that are looked over.
    silent(&on_a_wide_plate(&[(p(-75.0, -75.0, 0.0), p(75.0, 75.0, 10.0))]).0.0);
}

/// [`in_mod_blocks`] with one more block as a stop at the end of the back bar, faced
/// at a right angle to the pair; `first`: it is placed before the pair.
fn with_a_stop(wide: f64, first: bool) -> (Job, String) {
    stopped(legged(wide, 0.0), first)
}

/// The job of [`with_a_stop`] on `stock`.
fn stopped(stock: Mesh, first: bool) -> (Job, String) {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let mut j = own(false);
    // The leg is the stock from the start: the stop must close on it.
    mesh_from(&mut j, "billet", stock);
    // Three holes further along -X than in [`in_mod_blocks`]: the side pair needs room.
    let corner = at(-6.5 * 25.4, -26.86 - fixed.face_offset - 2.5 * 25.4, 0.0);
    let cmd = InsertPlate::new(&j.0, &params, None, PlatePlacement::At(corner)).expect("plate");
    let plate = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    // The pair at C6 grips the leg. The one at G3 runs along +X: its adjustable block
    // closes on the +X end of the back bar, and that one alone stays as the stop.
    let (main, side) = (("C6", 0.0), ("G3", 270.0));
    for (hole, yaw) in if first { [side, main] } else { [main, side] } {
        let cmd = PlaceModVisePair::new(&j.0, &plate, &fixed, &adj, hole, yaw).expect("fits");
        let loose = cmd.names().0.to_owned();
        j.1.execute(&j.0, cmd);
        if hole == side.0 {
            let cmd = DeleteFixture::new(&j.0, &loose).expect("deletes");
            j.1.execute(&j.0, cmd);
        }
    }
    (j, plate)
}

#[test]
fn a_stop_beside_mod_vise_blocks_hushes_nothing() {
    // P2 of review 6589141494, in both orders.
    for first in [false, true] {
        let (j, plate) = with_a_stop(0.5, first);
        says(&j.0, &plate, "only 0.500 mm of the stock is still between its blocks");
        silent(&with_a_stop(3.0, first).0.0);
    }
}

#[test]
fn a_stop_with_a_small_contact_says_no_grip() {
    // A stop has no block against it: it grips nothing, so its contact of 0.5 mm at a
    // tongue on the end of the back bar is no small grip.
    for first in [false, true] {
        let mut all = legged(3.0, 0.0).facets.to_vec();
        all.extend(cube(Point3::new(35.0, 23.0, 0.0), Point3::new(37.0, 23.5, 29.0)).facets.iter().copied());
        silent(&stopped(Mesh::from_facets(all), first).0.0);
    }
}

#[test]
fn of_two_mod_vise_blocks_on_one_side_one_that_holds_is_enough() {
    // Two pairs side by side, each with its fixed block at a leg of one stock.
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let params = plate::preset("12 x 12 in").expect("preset").params();
    // The legs in front of holes C3 and C9.
    let (left, right) = (-101.6, 50.8);
    for (a, b, says_it) in [(0.5, 0.5, true), (3.0, 0.5, false), (0.5, 3.0, false)] {
        let p = Point3::new;
        let mut all = cube(p(left - 20.0, 20.0, 0.0), p(right + 20.0, 26.86, 29.0)).facets.to_vec();
        for (x, wide) in [(left, a), (right, b)] {
            all.extend(cube(p(x - 0.5 * wide, -26.86, 0.0), p(x + 0.5 * wide, 20.0, 29.0)).facets.iter().copied());
        }
        let mut j = own(false);
        mesh_from(&mut j, "billet", Mesh::from_facets(all));
        let corner = at(-6.5 * 25.4, -26.86 - fixed.face_offset - 2.5 * 25.4, 0.0);
        let cmd = InsertPlate::new(&j.0, &params, None, PlatePlacement::At(corner)).expect("plate");
        let plate = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        for hole in ["C3", "C9"] {
            let cmd = PlaceModVisePair::new(&j.0, &plate, &fixed, &adj, hole, 0.0).expect("fits");
            j.1.execute(&j.0, cmd);
        }
        if says_it {
            says(&j.0, &plate, "only 0.500 mm of the stock is still between its blocks");
        } else {
            silent(&j.0);
        }
    }
}

#[test]
fn a_tilted_vise_at_the_stock_hushes_no_small_top() {
    // It is not judged, so it has no hold; it is at the far end of the stock.
    let p = Point3::new;
    let mut j = own(false);
    mesh_stock(&mut j, "billet", &[(p(9.5, -15.0, 0.0), p(200.0, 15.0, 10.0))]);
    let block = super::grip_material::placed_block(&mut j, at(0.0, 0.0, -20.0));
    let vise = vise::size("125 mm").expect("125 mm").half_open();
    let x = 200.0 + 0.5 * vise.width.max(vise.jaw_width);
    let to = Location { pos: p(x, 0.0, 0.0), rot: quat_from_axis_angle(0, 0.5) };
    let cmd = InsertVise::new(&j.0, &vise, None, VisePlacement::At(to)).expect("vise");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let all = seat_check::findings(&j.0);
    assert!(all.iter().any(|f| f.fixture == name && f.what.contains("it is tilted")), "{all:?}");
    assert!(all.iter().all(|f| f.fixture != name || f.level != Level::Hold), "{all:?}");
    says(&j.0, &block, "only 0.500 mm of the stock is still on it");
}

#[test]
fn a_spare_chuck_or_vise_hushes_no_mod_vise_blocks() {
    // P3a, P3b and the control P3c: each stands far from the stock.
    let away = Point3::new(200.0, 200.0, 0.0);
    let p = vise::size("125 mm").expect("125 mm").half_open();
    for case in ["a chuck", "a tilted vise", "an upright vise"] {
        let (mut j, plate) = in_mod_blocks(0.5);
        if case == "a chuck" {
            let a = Accessory::default_of("three_jaw_chuck").expect("chuck");
            let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(away.x, away.y, away.z))).expect("chuck");
            j.1.execute(&j.0, cmd);
        } else {
            let tilt = if case == "a tilted vise" { 0.5 } else { 0.0 };
            let to = Location { pos: away, rot: quat_from_axis_angle(0, tilt) };
            let cmd = InsertVise::new(&j.0, &p, None, VisePlacement::At(to)).expect("vise");
            j.1.execute(&j.0, cmd);
        }
        let said = small(&j.0);
        assert!(said.len() == 1 && said[0].0 == plate && said[0].1.contains("only 0.500 mm"), "{case}: {:?}", seat_check::findings(&j.0));
    }
}

/// A stock that was cut before it was turned over, and `a` with its top at the low face,
/// `off` from its origin in X, so that 0.1 mm of the stock is over it. The columns see
/// none of that. `vise`: a vise round it with its moving jaw 10 mm off the stock.
fn under_a_cut_sliver(a: &Accessory, off: f64, y: f64, deep: f64, vise: bool) -> (World, String, Option<String>) {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let all = held_box(&world);
    let name = put(&world, &mut h, a, at(all.max.x + off - 0.1, y, all.min.z - deep));
    let vise = vise.then(|| {
        let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(63.72);
        let floor = all.min.z + 10.0 - vise_grip::jaw_reach(&p);
        let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, 26.86, floor))).expect("vise");
        let vise = cmd.name().to_owned();
        h.execute(&world, cmd);
        vise
    });
    (world, name, vise)
}

#[test]
fn a_top_under_a_sliver_of_a_cut_stock_says_it_unless_a_held_vise_has_it() {
    // The block, the pair of parallels and the nest: (steel, X to its near end, Y, top).
    let block = Accessory::Block { length: 20.0, width: 20.0, height: 20.0 };
    let pair = Accessory::Parallels { height: 20.0, thickness: 3.175, length: 152.4, spacing: 40.0 };
    let cases = [(block, 10.0, 0.0, 20.0), (pair, 76.2, 0.0, 20.0), (soft(20.0, Some(nest(10.0, 10.0))), 32.0, 10.0, 10.0)];
    for (a, off, y, deep) in &cases {
        let (world, name, _) = under_a_cut_sliver(a, *off, *y, *deep, false);
        says(&world, &name, "only 0.100 mm of the stock is still on it");
        let (world, _, vise) = under_a_cut_sliver(a, *off, *y, *deep, true);
        let held = of(&world, Level::Hold).iter().any(|f| Some(&f.fixture) == vise.as_ref());
        assert!(held, "the vise has a hold of its own: {:?}", seat_check::findings(&world));
        silent(&world);
    }
}
