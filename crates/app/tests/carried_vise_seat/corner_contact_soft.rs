//! #9743: two edges between soft jaws and between the blocks of a mod vise.
//! Provenance: our own fixtures; the block is that of the issue, 100 x 60 x 50, as a model.

use super::corner_contact::*;
use super::own_stock::{Job, VISE, holds, own, stock};
use super::*;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::SetStockSourceOnly;
use camcraft_app::geometry::quat_from_axis_angle;

/// A stock from `mesh` between soft jaws that are `deep` in their steel round it, `wide`
/// over all: one on the +y side, and on the -y side too when `both`. All of it `down` lower.
pub(super) fn soft_jaws(mesh: Mesh, wide: f64, (deep, nest): (f64, Option<Nest>), both: bool, down: f64) -> Job {
    let mut j = own(true);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", mesh));
    stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
    j.1.execute(&j.0, SetStockSourceOnly::new(&j.0, true).expect("raw stock"));
    let room = if both { 20.0 } else { 10.0 };
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(wide + room);
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 0.5 * wide + 10.0, -down))).expect("vise"));
    let sides = [(0.5 * wide - deep, 0.0), (deep - 0.5 * wide, std::f64::consts::PI)];
    for (y, back) in sides.into_iter().take(if both { 2 } else { 1 }) {
        let soft = Accessory::SoftJaw { width: 125.0, height: 30.0, thickness: 10.0 + deep, spec: JawSpec { nest: nest.clone(), ..Default::default() } };
        let to = Location { rot: quat_from_axis_angle(2, back), ..at(0.0, y, -down) };
        j.1.execute(&j.0, InsertAccessory::new(&j.0, &soft, None, AccessoryPlacement::At(to)).expect("soft jaw"));
    }
    j
}

/// How wide the block is when it is turned by `deg`.
pub(super) fn wide(deg: f64) -> f64 {
    let (s, c) = deg.to_radians().sin_cos();
    100.0 * s + 60.0 * c
}

#[test]
fn soft_jaws_need_a_flat_face_too() {
    for both in [true, false] {
        for (deg, held) in [(0.0, true), (37.0, false), (0.5, false)] {
            let all = holds(&soft_jaws(bar(&turned(&BLOCK, deg)), wide(deg), (0.0, None), both, 0.0).0);
            assert_eq!(all.is_empty(), held, "{deg}, {both}: {all:?}");
            assert!(held || all[0].contains(EDGES), "{deg}, {both}: {all:?}");
        }
    }
}

/// The walls of a nest hold the corners of the block.
#[test]
fn soft_jaws_with_a_nest_round_its_corners_hold_a_turned_block() {
    let (s, c) = 37.0_f64.to_radians().sin_cos();
    let (x, deep) = (50.0 * c - 30.0 * s, 10.0);
    let walls = vec![vec![[x - (deep + 1.0) * c / s, -1.0], [x, deep], [x + (deep + 1.0) * s / c, -1.0]]];
    let nest = Nest { shape: NestShape::Outline { loops: walls }, depth: 30.0, clearance: 0.0 };
    let j = soft_jaws(bar(&turned(&BLOCK, 37.0)), wide(37.0), (deep, Some(nest)), true, 0.0);
    assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0));
}

/// Two edges in the soft jaws where they stand, and flat faces 4 mm higher: the user
/// cannot say that the part hangs well.
#[test]
fn soft_jaws_on_two_edges_do_not_let_a_part_hang() {
    let half = 0.5 * wide(37.0);
    for (deg, offered) in [(37.0, false), (0.0, true)] {
        let low = if deg == 0.0 { BLOCK.map(|(x, y)| (x, y * half / 30.0)) } else { BLOCK };
        let mut all = bar_of(&turned(&low, deg), 28.0).facets.to_vec();
        let top = bar_of(&[(-50.0, -half), (50.0, -half), (50.0, half), (-50.0, half)], 22.0);
        let up = |p: Point3| Point3::new(p.x, p.y, p.z + 27.0);
        all.extend(top.facets.iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))));
        let j = soft_jaws(Mesh::from_facets(all), 2.0 * half, (0.0, None), true, 4.0);
        assert!(!holds(&j.0).is_empty());
        assert_eq!(camcraft_app::commands::ConfirmHang::new(&j.0, VISE).is_ok(), offered, "{deg}: {:?}", holds(&j.0));
    }
}

/// Not covered yet: the blocks of a mod vise close on two corners, and the check has no word
/// on it, as before #9743.
#[test]
fn a_mod_vise_on_two_edges_is_not_judged() {
    let outline = [(-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (-20.0, 15.0)];
    let (s, c) = 37.0_f64.to_radians().sin_cos();
    let wide = 40.0 * s + 30.0 * c;
    let (world, mut h) = bare(None, None, RAW);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, ImportModel::from_mesh("billet", bar(&turned(&outline, 37.0))));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "billet".into() }, Location::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock"));
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let corner = at(-3.5 * 25.4, -0.5 * wide - fixed.face_offset - 2.5 * 25.4, 0.0);
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(&world, &params, Some("Setup1"), PlatePlacement::At(corner)).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = PlaceModVisePair::new(&world, &name, &fixed, &adj, "C3", 0.0).expect("closes");
    assert!(near(cmd.fit().opening, wide) && near(cmd.fit().fixed_gap, 0.0), "{:?}", cmd.fit());
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

/// The one hold of a vise on two edges, with a block of 10 x 10 x `high` at `to`.
fn with_a_block(j: &mut Job, high: f64, to: Location) -> seat_check::Finding {
    let block = Accessory::Block { length: 10.0, width: 10.0, height: high };
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &block, None, AccessoryPlacement::At(to)).expect("block"));
    let all = seat_check::findings(&j.0);
    assert!(all.len() == 1 && all[0].level == Level::Hold && all[0].what.contains(EDGES), "{all:?}");
    all[0].clone()
}

/// A block in a jaw or in the bed (#9721) and two edges: the hold says both, and the block
/// goes out of a jaw first. A stop beside the stock changes nothing.
#[test]
fn a_block_in_the_steel_and_two_edges_are_both_said() {
    let half = 0.5 * wide(37.0);
    for (at, words, first) in [
        ((0.0, half + 8.0, 0.0), "stands 10.000 mm in a jaw", "stand the block between the jaws"),
        ((-55.0, 15.0, -5.0), "stands 5.000 mm in the bed of the vise", "lie on a flat face"),
        ((100.0, 0.0, 0.0), "", "lie on a flat face"),
    ] {
        let mut j = from_mesh(&BLOCK);
        turn(&mut j, 37.0);
        close_by_hand(&mut j, 37.0);
        let z = pose(&j.0, VISE).z;
        let f = with_a_block(&mut j, 10.0, super::at(at.0, at.1, z + at.2));
        assert!(f.what.contains(words) && f.refusal.as_ref().is_some_and(|why| why.contains(first)), "{words}: {f:?}");
        assert!(f.what.matches("the block '").count() == usize::from(!words.is_empty()), "{f:?}");
        assert!(!f.seats() && f.hang.is_none(), "{f:?}");
        assert!(f.steps.is_empty() || !first.starts_with("stand the block"), "{f:?}");
    }
}

#[test]
fn a_block_in_a_soft_jaw_and_two_edges_are_both_said() {
    for (y, words, first) in [(5.0, "in the soft jaw", "stand the block between the jaws"), (-5.0, "", "lie on a flat face")] {
        let mut j = soft_jaws(bar(&turned(&BLOCK, 37.0)), wide(37.0), (0.0, None), true, 0.0);
        let f = with_a_block(&mut j, 10.0, at(-50.0, 0.5 * wide(37.0) + y, 0.0));
        assert!(f.what.contains(words) && f.refusal.as_ref().is_some_and(|why| why.contains(first)), "{words}: {f:?}");
        assert!(f.what.matches("the block '").count() == usize::from(!words.is_empty()) && !f.seats() && f.hang.is_none(), "{f:?}");
    }
}

/// The part lies on a block, 15 mm over the floor of the vise: the jaws are read there.
#[test]
fn a_block_that_carries_a_turned_part_does_not_hide_two_edges() {
    for (deg, held) in [(37.0, true), (0.0, false)] {
        let mut j = body_in_a_vise(bar(&turned(&BLOCK, deg)));
        let z = pose(&j.0, VISE).z;
        j.1.execute(&j.0, camcraft_app::commands::MoveFixture::new(&j.0, VISE, at(0.0, 0.5 * wide(deg), z - 15.0)).expect("down"));
        let block = Accessory::Block { length: 60.0, width: 30.0, height: 15.0 };
        j.1.execute(&j.0, InsertAccessory::new(&j.0, &block, None, AccessoryPlacement::At(at(0.0, 0.0, z - 15.0))).expect("block"));
        let all = holds(&j.0);
        assert_eq!(all.len(), usize::from(held), "{deg}: {all:?}");
        assert!(all.iter().all(|t| t.contains(EDGES)), "{deg}: {all:?}");
    }
}

/// Jaws with a grip step of 3 mm hold the lowest 3 mm of the part, not more: the flat
/// faces over them are no contact. With a soft jaw on one side too.
#[test]
fn a_grip_step_is_read_only_as_high_as_it_holds() {
    let half = 0.25 * wide(37.0);
    for (soft, deg, held) in [(false, 37.0, true), (false, 0.0, false), (true, 37.0, true), (true, 0.0, false)] {
        let low = BLOCK.map(|(x, y)| (0.5 * x, if held { 0.5 * y } else { y * half / 30.0 }));
        let mut all = bar_of(&turned(&low, deg), 3.5).facets.to_vec();
        let top = bar_of(&[(-25.0, -half), (25.0, -half), (25.0, half), (-25.0, half)], 20.0);
        let up = |p: Point3| Point3::new(p.x, p.y, p.z + 3.2);
        all.extend(top.facets.iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))));
        let mut j = own(true);
        j.1.execute(&j.0, ImportModel::from_mesh("billet", Mesh::from_facets(all)));
        stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
        j.1.execute(&j.0, SetStockSourceOnly::new(&j.0, true).expect("raw stock"));
        let room = if soft { 10.0 } else { 0.0 };
        let mut p = vise::size("125 mm self-centering").expect("size").half_open();
        if let vise::ViseStyle::SelfCentering(sc) = &mut p.style {
            (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
        }
        let p = p.with_opening(2.0 * half + room);
        j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 0.5 * room, 0.0))).expect("vise"));
        if soft {
            let jaw = Accessory::SoftJaw { width: 125.0, height: 3.0, thickness: 10.0, spec: JawSpec::default() };
            j.1.execute(&j.0, InsertAccessory::new(&j.0, &jaw, None, AccessoryPlacement::At(at(0.0, half, 0.0))).expect("soft jaw"));
        }
        let all = holds(&j.0);
        assert_eq!(all.len(), usize::from(held), "{soft}, {deg}: {all:?}");
        assert!(all.iter().all(|t| t.contains(EDGES)), "{soft}, {deg}: {all:?}");
        // 1 mm too high the jaws meet the flat faces; the seat brings them down to the edges.
        if !soft {
            j.1.execute(&j.0, camcraft_app::commands::MoveFixture::new(&j.0, "Vise 125 mm self-centering", at(0.0, 0.0, 1.0)).expect("up"));
            let all = seat_check::findings(&j.0);
            assert!(all.len() == 1 && all[0].what.contains(EDGES) == held && all[0].seats() != held, "{deg}: {all:?}");
        }
    }
}

/// The same for a vise beside a stock that the setup takes over: it is not brought to the
/// edges at its 3 mm because of the flat faces over them.
#[test]
fn a_grip_step_beside_the_stock_is_not_brought_to_two_edges() {
    let half = 0.25 * wide(37.0);
    for (deg, held) in [(37.0, true), (0.0, false)] {
        let end = BLOCK.map(|(x, y)| (0.5 * x, if held { 0.5 * y } else { y * half / 30.0 }));
        let mut all = bar_of(&[(-25.0, -half), (25.0, -half), (25.0, half), (-25.0, half)], 20.0).facets.to_vec();
        let up = |p: Point3| Point3::new(p.x, p.y, p.z + 19.8);
        all.extend(bar_of(&turned(&end, deg), 3.5).facets.iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))));
        let (world, mut h) = bare(None, None, RAW);
        activate(&world, &mut h, "Setup1");
        h.execute(&world, ImportModel::from_mesh("billet", Mesh::from_facets(all)));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "billet".into() }, Location::default()).expect("stock"));
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock"));
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("over"));
        activate(&world, &mut h, "Setup2");
        let low = held_stock::rough(&world, Some("Setup2")).expect("known").expect("taken over").whole().expect("box").min.z;
        let mut p = vise::size("125 mm self-centering").expect("size").half_open();
        if let vise::ViseStyle::SelfCentering(sc) = &mut p.style {
            (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
        }
        let cmd = InsertVise::new(&world, &p.with_opening(60.0), Some("Setup2"), VisePlacement::At(at(400.0, 0.0, low))).expect("vise");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        let got = camcraft_app::commands::SeatFixture::new(&world, &name).map(|_| ()).map_err(|e| e.to_string());
        assert_eq!(got.is_err(), held, "{deg}: {got:?}");
        assert!(got.err().is_none_or(|why| why.contains(EDGES)));
    }
}
