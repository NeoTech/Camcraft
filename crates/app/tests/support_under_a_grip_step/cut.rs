//! The support under a part on the grip steps (#10033), for a stock that the setup before cut,
//! and for parts whose edge of contact decides. A cut stock is known on a grid that follows the
//! smallest tool, and a ledge is narrower than two cells of a coarse one: a foot beside the
//! ledge must not be read as a foot on it.
//! Provenance: our own fixtures; the rows are those of the second reading of the change.

use super::*;

use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, CreateSetup};
use camcraft_app::held_stock;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::setup_align::AlignPreset;

/// Setup1 mills a rebate `deep` round a foot on the top of the block with a mill of diameter
/// `mill`, and Setup2 turns the block over, on that foot.
pub(super) struct Turned {
    pub(super) j: Job,
    /// The middle of the stock across the jaws, and its lowest Z.
    pub(super) at: (f64, f64),
}

fn turned_over(mill: f64, foot: [[f64; 2]; 2], deep: f64) -> Turned {
    turned_over_of([60.0, TALL], mill, foot, deep)
}

pub(super) fn turned_over_of([long, tall]: [f64; 2], mill: f64, foot: [[f64; 2]; 2], deep: f64) -> Turned {
    let world = new_world();
    let mut h = History::default();
    let [a, b] = foot;
    h.execute(&world, ImportModel::from_mesh("foot", part(&[[[a[0], a[1], 0.0], [b[0], b[1], tall]]])));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: long, dy: 2.0 * HALF, dz: tall }, Location::default()).expect("stock"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    tool.diameter = mill;
    h.execute(&world, AddTool::new(&world, "EM", tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("turn"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let params = OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: Height::fixed(40.0),
        top_z: Height::fixed(tall),
        bottom_z: Height::fixed(tall - deep),
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Rebate", "EM", SrcRef::Entity("foot".into()), params).expect("contour"));
    h.execute(&world, GenerateOperation::new(&world, "Rebate").expect("path"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let all = held_stock::held(&world, Some("Setup2")).expect("known").expect("cut").whole().expect("box");
    Turned { j: Job { world, h, vise: String::new() }, at: (0.5 * (all.min.y + all.max.y), all.min.z) }
}

impl Turned {
    /// The vise with a grip step 3 deep and `ledge` wide, its frame at the foot, and a block
    /// `high` on its floor: does the vise hold? The two are taken away again.
    fn holds(&mut self, ledge: f64, high: f64) -> Vec<Finding> {
        let Turned { j, at: (y, z) } = self;
        let mut p = vise::size("125 mm self-centering").expect("the vise").half_open().with_opening(2.0 * HALF);
        let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("a self-centering vise") };
        (sc.grip_depth, sc.grip_width) = (STEP, ledge);
        let vise = InsertVise::new(&j.world, &p, Some("Setup2"), VisePlacement::At(spot([0.0, *y, *z], 0.0))).expect("vise");
        j.vise = vise.name().to_owned();
        j.h.execute(&j.world, vise);
        assert!(j.found().iter().all(|f| f.level != Level::Hold), "with no block: {:?}", j.found());
        let block = Accessory::Block { length: 20.0, width: 20.0, height: high };
        let block = InsertAccessory::new(&j.world, &block, Some("Setup2"), AccessoryPlacement::At(spot([0.0, *y, *z - DROP], 0.0))).expect("block");
        j.h.execute(&j.world, block);
        let found = j.found();
        assert!(j.h.undo(&j.world) && j.h.undo(&j.world), "both are taken away");
        found
    }
}

/// The mills size the grid: a fine one, and three whose cells are wider than a ledge.
const MILLS: [f64; 5] = [10.0, 25.0, 40.0, 50.0, 63.0];

/// The foot of the machined part ends beside the ledges, or on their edges, and its shoulders
/// are 1 mm over them: nothing carries the part, and the low block holds the vise as before.
#[test]
fn a_machined_foot_beside_the_steps_is_held() {
    for mill in MILLS {
        for (ledge, half) in [(3.0, 17.75), (3.0, 18.95), (3.0, 19.5), (1.5, 18.15), (1.5, 20.45), (1.5, 21.0)] {
            let mut t = turned_over(mill, [[-40.0, -half], [40.0, half]], 1.0);
            for high in [5.0, DROP] {
                let found = t.holds(ledge, high);
                let case = format!("D{mill}, a ledge of {ledge}, a foot to Y{half}, a block of {high}");
                assert!(found.iter().any(|f| f.level == Level::Hold && f.what.contains("its jaws do not reach")), "{case}: {found:?}");
            }
        }
        // On one step only.
        let mut t = turned_over(mill, [[-40.0, -17.75], [40.0, 30.0]], 1.0);
        assert!(t.holds(3.0, 5.0).iter().any(|f| f.level == Level::Hold), "D{mill}, one step");
    }
}

/// The foot goes from jaw to jaw: the machined part lies on both steps, and a support or a low
/// block posts, on a coarse grid too.
#[test]
fn a_machined_foot_on_both_steps_posts() {
    for mill in MILLS {
        let mut t = turned_over(mill, [[-20.0, -30.0], [20.0, 30.0]], 1.0);
        for (ledge, high) in [(3.0, 5.0), (3.0, DROP), (1.5, 5.0), (1.5, DROP), (0.8, 5.0)] {
            assert!(t.holds(ledge, high).is_empty(), "D{mill}, a ledge of {ledge}, a block of {high}: {:?}", t.holds(ledge, high));
        }
    }
}

/// Setup1 cuts the block in two, and Setup2 holds the piece with the part. What touches the
/// steps can be the other piece, so the vise is held as before.
#[test]
fn a_piece_of_a_stock_in_two_is_held() {
    let mut t = turned_over(10.0, [[-40.0, -30.0], [-5.0, 30.0]], TALL + 0.5);
    let found = t.holds(3.0, DROP);
    assert!(found.iter().any(|f| f.what.contains("its jaws do not reach")), "{found:?}");
}

/// The weight of the part against what touches the steps, and not against the jaws: a flange
/// over one jaw puts it 1 mm past the foot. With a short flange the same part lies flat. With
/// its foot on the one step under the flange, its weight is over that step only.
#[test]
fn a_flange_over_a_jaw_must_not_tip_the_part() {
    for (foot, [flange, top], flat) in [([-HALF, 20.3], [72.0, TALL], false), ([-HALF, 20.3], [32.0, TALL], true), ([15.0, HALF], [47.9, 40.0], false)] {
        let boxes = [[[-30.0, foot[0], 0.0], [30.0, foot[1], 0.5]], [[-30.0, -HALF, 0.5], [30.0, HALF, TALL]], [[-30.0, HALF, 4.0], [30.0, flange, top]]];
        let mut j = shaped(&boxes, 0.0);
        j.block(ROWS[2].1);
        assert_eq!(j.found().is_empty(), flat, "a foot of {foot:?}, a flange to Y{flange}: {:?}", j.found());
    }
}

/// The part lies right on both steps and on its support, and a second block floats beside it.
/// That is held as before, and no seat is offered: it would take the vise off the part.
#[test]
fn a_block_that_floats_beside_a_right_support_moves_nothing() {
    let slab = vec![[[-73.83, -HALF, 0.0], [73.83, HALF, 8.94]]];
    let feet = vec![
        [[-59.08, -HALF, 3.74], [59.08, HALF, 25.87]],
        [[-59.08, -HALF, 0.0], [-33.48, HALF, 3.74]],
        [[-19.69, -5.82, 0.0], [19.69, HALF, 3.74]],
        [[19.69, -HALF, 0.0], [45.29, 20.35, 3.74]],
    ];
    let support = ([6.62, 14.1, DROP], [37.68, 0.0, -DROP]);
    for (boxes, right, floats) in [
        (&slab, ([20.89, 21.6, DROP], [-29.56, 5.56, -DROP]), ([25.57, 9.24, 1.55], [-11.52, 0.0, -4.0])),
        (&feet, support, ([28.52, 22.67, 1.74], [-9.15, 1.77, -16.5])),
        (&slab, support, ([20.0, 20.0, 5.0], [-20.0, 0.0, -DROP + 0.5])),
    ] {
        let mut j = shaped(boxes, 0.0);
        j.block(right);
        assert!(j.found().is_empty(), "the support alone: {:?}", j.found());
        j.block(floats);
        j.held("its jaws do not reach the stock", &format!("{floats:?}"));
        assert!(SeatFixture::new(&j.world, &j.vise).is_err(), "{floats:?}: a seat is offered");
    }
}

/// A second block has its middle in a jaw. The hold keeps its words, and the page does not say
/// that the part lies on the step.
#[test]
fn a_block_in_a_jaw_beside_a_right_support_keeps_the_hold() {
    let mut j = job(STEP, 0.0, 0.0, false);
    j.block(ROWS[0].1);
    assert_eq!(j.on(), On::Step);
    let deep = j.block(([10.0, 20.0, 5.0], [20.0, 25.0, -DROP]));
    j.held(&format!("its jaws do not reach the stock, the block '{deep}' stands"), "in a jaw");
    assert!(vise_facts(&j.world, None)[0].seat.is_none(), "{:?}", vise_facts(&j.world, None)[0].seat);
}

/// A stop past the end of the stock, beside a right support, forbids nothing.
#[test]
fn a_stop_beside_the_part_leaves_a_right_support_right() {
    let mut j = job(STEP, 0.0, 0.0, false);
    j.block(ROWS[0].1);
    j.block(([10.0, 30.0, DROP + 8.0], [48.0, 0.0, -DROP]));
    assert!(j.found().is_empty(), "{:?}", j.found());
}
