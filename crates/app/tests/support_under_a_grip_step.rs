//! A support on the floor of a self-centering vise, under a part that lies on the grip steps
//! of the jaws (#10033, the second review of #9721). The frame of such a vise is on the step,
//! and the seat counted the height of the support from there. Where the part lies on the two
//! steps, a support that ends there, and a block that stands lower, post the same program as
//! the job with no block. Each other job is held as before.
//! Provenance: our own fixtures over plain vise practice; the three rows are those of the issue.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip, app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, ImportModel, InsertAccessory, InsertVise, SeatFixture, SetStock,
    VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, quat_from_axis_angle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::facts::{On, vise_facts};
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseStyle};
use camcraft_app::world::new_world;

#[path = "support_under_a_grip_step/cut.rs"]
mod cut;

/// The stock: 60 x 44 x 15 with its lowest face on Z0.
const TALL: f64 = 15.0;
const HALF: f64 = 22.0;
const THICK: f64 = 20.0;
/// The vise of the issue: a step of 3 x 3, 17 over the floor.
const STEP: f64 = 3.0;
const DROP: f64 = 17.0;

type Block = ([f64; 3], [f64; 3]);

/// The rows of the issue, for a part that lies on the step: a support under it, the same one
/// off the middle, and a block 12 mm under the part.
const ROWS: [(&str, Block); 3] = [
    ("a support at the part", ([20.0, 20.0, DROP], [0.0, 0.0, -DROP])),
    ("the support at X18", ([20.0, 20.0, DROP], [18.0, 0.0, -DROP])),
    ("a block that touches nothing", ([20.0, 20.0, 5.0], [0.0, 0.0, -DROP])),
];

struct Job {
    world: World,
    h: History,
    vise: String,
}

fn spot([x, y, z]: [f64; 3], deg: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: quat_from_axis_angle(2, deg.to_radians()) }
}

/// The stock in the "125 mm self-centering" vise with its frame at Z`frame`, turned by `deg`,
/// with a grip step `step` deep and 3 wide; no step for 0. `soft`: with two soft jaws, 10 high.
fn job(step: f64, frame: f64, deg: f64, soft: bool) -> Job {
    job_of(StockShape::Box { dx: 60.0, dy: 2.0 * HALF, dz: TALL }, None, (step, frame, deg, soft))
}

fn job_of(shape: StockShape, part: Option<Mesh>, (step, frame, deg, soft): (f64, f64, f64, bool)) -> Job {
    let world = new_world();
    let mut h = History::default();
    if let Some(mesh) = part {
        h.execute(&world, ImportModel::from_mesh("part", mesh));
    }
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let face = HALF + if soft { THICK } else { 0.0 };
    let mut p = vise::size("125 mm self-centering").expect("the vise").half_open().with_opening(2.0 * face);
    let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("a self-centering vise") };
    if step > 0.0 {
        (sc.grip_depth, sc.grip_width) = (step, STEP);
    }
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(spot([0.0, 0.0, frame], deg))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let mut j = Job { world, h, vise };
    if soft {
        for (side, deg) in [(1.0, 0.0), (-1.0, 180.0)] {
            let jaw = Accessory::SoftJaw { width: 100.0, height: 10.0, thickness: THICK, spec: JawSpec::default() };
            j.insert(&jaw, spot([0.0, side * HALF, frame], deg));
        }
    }
    j
}

/// A part of boxes, each by its two corners.
fn part(boxes: &[[[f64; 3]; 2]]) -> Mesh {
    let p = |[x, y, z]: [f64; 3]| Point3::new(x, y, z);
    let facets: Vec<Triangle> = boxes.iter().flat_map(|[a, b]| cube(p(*a), p(*b)).facets.to_vec()).collect();
    Mesh::from_facets(facets)
}

/// The boxes as the stock, in the vise of the issue with its frame at Z`frame`.
fn shaped(boxes: &[[[f64; 3]; 2]], frame: f64) -> Job {
    job_of(StockShape::FromModel { source: "part".into() }, Some(part(boxes)), (STEP, frame, 0.0, false))
}

/// A part with a slot 30 wide and 8 deep across its underside, on two feet.
const SLOTTED: [[[f64; 3]; 2]; 3] =
    [[[-30.0, -HALF, 8.0], [30.0, HALF, TALL]], [[-30.0, -HALF, 0.0], [-15.0, HALF, 8.0]], [[15.0, -HALF, 0.0], [30.0, HALF, 8.0]]];

impl Job {
    fn insert(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, None, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn block(&mut self, ([length, width, height], at): Block) -> String {
        self.insert(&Accessory::Block { length, width, height }, spot(at, 0.0))
    }

    fn found(&self) -> Vec<Finding> {
        seat_check::findings(&self.world)
    }

    /// The one finding on the vise: a hold that says `words`. A block that stands in the
    /// drawn part can have a finding of its own.
    fn held(&self, words: &str, case: &str) {
        let found = self.found();
        let on_it: Vec<&Finding> = found.iter().filter(|f| f.fixture == self.vise).collect();
        assert!(on_it.len() == 1 && on_it[0].level == Level::Hold && on_it[0].what.contains(words), "{case}: {words}: {found:?}");
    }

    /// What the vise says that carries the part.
    fn on(&self) -> On {
        vise_facts(&self.world, None)[0].seat.clone().expect("a seat").on
    }

    /// The post of a 6 mm hole through the part at `x`, `y`: its tip goes to Z-2.303.
    fn hole(&mut self, x: f64, y: f64) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(TALL + 60.0),
            retract_z: Some(Height::fixed(TALL + 4.0)),
            top_z: Height::fixed(TALL),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: TALL, floor_z: 0.0, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The table of the issue, with the vise either way round: no finding, no seat, the part on
/// the step, and the program of the job with no block.
#[test]
fn a_block_on_the_floor_under_a_part_on_the_steps_posts_the_same_program() {
    for deg in [0.0, 180.0] {
        let bare = job(STEP, 0.0, deg, false).hole(-20.0, 0.0).expect("no block");
        for (row, block) in ROWS {
            let case = format!("{row}, turned {deg}");
            let mut j = job(STEP, 0.0, deg, false);
            j.block(block);
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
            assert!(SeatFixture::new(&j.world, &j.vise).is_err(), "{case}: a seat is offered");
            assert_eq!(j.on(), On::Step, "{case}");
            assert_eq!(j.hole(-20.0, 0.0).as_ref(), Ok(&bare), "{case}");
        }
    }
}

/// A part with a slot lies on the steps with its two feet: a low block in the slot and a
/// support under a foot post too.
#[test]
fn a_part_with_a_slot_lies_on_the_steps() {
    for blocks in [vec![ROWS[2].1], vec![([10.0, 20.0, DROP], [22.0, 0.0, -DROP])], vec![ROWS[0].1, ([10.0, 20.0, DROP], [22.0, 0.0, -DROP])]] {
        let mut j = shaped(&SLOTTED, 0.0);
        for b in &blocks {
            j.block(*b);
        }
        assert!(j.found().is_empty(), "{blocks:?}: {:?}", j.found());
    }
}

/// A right support is still steel: a hole into it is refused, and is free over the low block.
#[test]
fn a_hole_into_the_support_is_still_a_strike() {
    for (k, strikes) in [(0, true), (1, true), (2, false)] {
        let (row, block) = ROWS[k];
        let mut j = job(STEP, 0.0, 0.0, false);
        j.block(block);
        let post = j.hole(9.0, 0.0);
        assert_eq!(post.is_err(), strikes, "{row}: {post:?}");
        assert!(post.err().is_none_or(|why| why.contains("strikes a fixture") && !why.contains("do not reach")), "{row}");
    }
}

/// With soft jaws the part is 17 mm from the nearest step across the vise, so it does not lie
/// on the steps, whatever stands under it.
#[test]
fn a_part_between_soft_jaws_is_held_as_before() {
    for (row, block) in ROWS {
        let mut j = job(STEP, 0.0, 0.0, true);
        let name = j.block(block);
        j.held(&format!("the block '{name}' is 17.000 mm off its floor"), row);
        j.hole(-20.0, 0.0).expect_err(row);
    }
}

/// A support with its top over the step, under a part that is drawn on the step or on the
/// support: held, with no seat, as before. Off the middle the part would tip on it, and the
/// jaws hold 1 mm of it.
#[test]
fn a_support_that_ends_over_the_step_is_held() {
    for x in [0.0, 18.0] {
        for over in [0.03, 0.5, 2.0, 8.0] {
            for frame in [0.0, -over] {
                let case = format!("{over} over the step, at X{x}, frame at Z{frame}");
                let mut j = job(STEP, frame, 0.0, false);
                j.block(([20.0, 20.0, DROP + over], [x, 0.0, frame - DROP]));
                j.held("its jaws do not reach the stock", &case);
                assert!(SeatFixture::new(&j.world, &j.vise).is_err(), "{case}: a seat is offered");
                j.hole(-20.0, 0.0).expect_err(&case);
            }
        }
    }
}

/// The vise stands too high or too low for the part, so the part does not lie on the steps.
#[test]
fn a_part_off_the_steps_is_held() {
    for frame in [-8.0, -0.5, -0.03, 0.03, 0.5] {
        for (row, ([l, w, high], [x, y, _])) in ROWS {
            let mut j = job(STEP, frame, 0.0, false);
            j.block(([l, w, high], [x, y, frame - DROP]));
            j.held("its jaws do not reach the stock", &format!("{row}, frame at Z{frame}"));
        }
    }
}

/// Parts that do not lie on the two steps, that tip there, or that the jaws do not grip. With
/// the low block under them, or with the support, each one is held as before.
#[test]
fn a_part_that_does_not_lie_on_the_steps_is_held() {
    let (y, z) = (HALF, TALL);
    let body = [[-30.0, -y, 0.5], [30.0, y, z]];
    let parts: [(&str, Vec<[[f64; 3]; 2]>); 10] = [
        ("a foot between the steps", vec![[[-30.0, -15.0, 0.0], [30.0, 15.0, 0.5]], body]),
        // It reaches 0.9 mm over the ledge.
        ("a foot on the edges of the steps", vec![[[-30.0, -19.9, 0.0], [30.0, 19.9, 0.5]], body]),
        ("a foot on one step", vec![[[-30.0, 0.0, 0.0], [30.0, y, 0.5]], body]),
        ("a foot under the steps", vec![[[-30.0, -15.0, -2.0], [30.0, 15.0, 0.0]], [[-30.0, -y, 0.0], [30.0, y, z]]]),
        // The jaws are 125 wide, and its middle is at X100.
        ("a part that tips over the end", vec![[[-10.0, -y, 0.0], [210.0, y, z]]]),
        ("a part that tips over a jaw", vec![[[-30.0, -y, 0.0], [30.0, y, z]], [[-30.0, y, 4.0], [30.0, 150.0, z]]]),
        ("a part with a heavy end", vec![[[-60.0, -y, 0.0], [10.0, y, 4.0]], [[10.0, -y, 0.5], [60.0, y, 40.0]]]),
        // Its foot ends at X5.9, and its weight is at X6.0.
        ("a part that only just tips", vec![[[-30.0, -y, 0.0], [5.9, y, 0.5]], [[-30.0, -y, 0.5], [42.615, y, z]]]),
        ("a part on two unlike feet", vec![[[-33.0, -y, 4.3], [116.0, y, 14.4]], [[-33.0, -y, 0.0], [16.0, y, 4.3]], [[16.0, -19.5, 0.0], [49.0, 7.0, 4.3]]]),
        ("a flange of 0.8 mm in the jaws", vec![[[-30.0, -y, 0.0], [30.0, y, 0.8]], [[-30.0, -20.0, 0.8], [30.0, 20.0, z]]]),
    ];
    let round = |[a, b]: [[f64; 3]; 2]| [[-b[0], -b[1], a[2]], [-a[0], -a[1], b[2]]];
    for (what, boxes) in parts.iter().flat_map(|(w, b)| [(w, b.clone()), (w, b.iter().map(|x| round(*x)).collect())]) {
        for (row, block) in [ROWS[0], ROWS[2]] {
            let mut j = shaped(&boxes, 0.0);
            j.block(block);
            let holds = j.found().iter().any(|f| f.fixture == j.vise && f.level == Level::Hold);
            assert!(holds, "{what}, {row}: {boxes:?}: {:?}", j.found());
        }
    }
}

/// The part is drawn right, with its shoulders on the steps, and a support meets its foot 2 mm
/// lower. That is held as before, and no seat is offered: 2 mm lower the part would touch
/// neither the steps nor the support. Nor is one for a part with a rib that stands in a jaw.
#[test]
fn no_seat_takes_a_part_off_the_steps() {
    let boxes = [[[-30.0, -15.0, -2.0], [30.0, 15.0, 0.0]], [[-30.0, -HALF, 0.0], [30.0, HALF, TALL]]];
    for high in [5.0, DROP - 2.0] {
        let mut j = shaped(&boxes, 0.0);
        j.block(([20.0, 20.0, high], [0.0, 0.0, -DROP]));
        j.held("its jaws do not reach the stock", &format!("{high} high"));
        assert!(SeatFixture::new(&j.world, &j.vise).is_err(), "{high} high: a seat is offered");
    }
    let mut j = shaped(&[[[-30.0, -HALF, 0.0], [30.0, HALF, TALL]], [[-9.0, HALF, 2.5], [9.0, HALF + 0.5, TALL]]], 0.0);
    j.block(ROWS[2].1);
    j.held("its jaws do not reach the stock", "a rib");
    assert!(SeatFixture::new(&j.world, &j.vise).is_err(), "a rib: a seat is offered");
}

/// The jaws meet a turned block on two edges: that is no grip that is shown.
#[test]
fn a_part_that_the_jaws_meet_on_edges_is_held() {
    let turn = 5.0_f64.to_radians();
    let wide = 2.0 * HALF * turn.cos() + 60.0 * turn.sin();
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 2.0 * HALF, dz: TALL }, Location::default()).expect("stock"));
    let mut p = vise::size("125 mm self-centering").expect("the vise").half_open().with_opening(wide);
    let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("a self-centering vise") };
    (sc.grip_depth, sc.grip_width) = (STEP, STEP);
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(spot([0.0; 3], 5.0))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let mut j = Job { world, h, vise };
    assert!(j.found().is_empty(), "with no block, as on main: {:?}", j.found());
    j.block(ROWS[2].1);
    j.held("its jaws do not reach the stock", "at 5 degrees");
}

/// A block that is drawn in the air is held, also at the height of the step in a slot.
#[test]
fn a_block_in_the_air_is_held() {
    for (high, z) in [(2.0, -DROP + 0.5), (5.0, -12.0), (2.0, -4.0), (3.0, -3.0)] {
        let mut j = job(STEP, 0.0, 0.0, false);
        j.block(([20.0, 20.0, high], [0.0, 0.0, z]));
        assert!(j.found().iter().any(|f| f.level == Level::Hold && f.fixture == j.vise), "{high} high at Z{z}: {:?}", j.found());
    }
    let mut j = shaped(&SLOTTED, 0.0);
    j.block(([20.0, 20.0, 4.0], [0.0, 0.0, 0.0]));
    j.held("its jaws do not reach the stock", "at the step, in the slot");
}

/// A right low block hides no other one: a second block that is too high, or that stands in a
/// jaw under the step, is held beside it.
#[test]
fn a_low_block_hides_no_other() {
    let mut j = job(STEP, 0.0, 0.0, false);
    j.block(ROWS[2].1);
    j.block(([10.0, 20.0, DROP + 1.0], [22.0, 0.0, -DROP]));
    j.held("its jaws do not reach the stock", "a high block");
    let mut j = job(STEP, 0.0, 0.0, false);
    j.block(ROWS[2].1);
    let deep = j.block(([10.0, 10.0, 5.0], [20.0, 18.0, -DROP]));
    j.held(&format!("the block '{deep}' stands 4.000 mm in a jaw"), "a block in a jaw");
}

/// A stop on the floor past the end of the stock carries nothing.
#[test]
fn a_stop_beside_the_stock_says_nothing() {
    for high in [DROP, DROP + 8.0] {
        let mut j = job(STEP, 0.0, 0.0, false);
        j.block(([10.0, 30.0, high], [48.0, 0.0, -DROP]));
        assert!(j.found().is_empty(), "{high} high: {:?}", j.found());
    }
}

/// A pair of parallels does not go under a part on the steps: held, as before.
#[test]
fn a_pair_on_the_floor_under_the_steps_stays_held() {
    let mut j = job(STEP, 0.0, 0.0, false);
    j.insert(&Accessory::Parallels { height: DROP, thickness: 5.0, length: 60.0, spacing: 20.0 }, spot([0.0, 0.0, -DROP], 0.0));
    let found = j.found();
    assert!(found.iter().any(|f| f.level == Level::Hold && f.fixture == j.vise), "{found:?}");
    j.hole(-20.0, 0.0).expect_err("a pair under the steps");
}

/// With no step the highest block counts, as before: the one in the slot is 3 mm under the part.
#[test]
fn a_vise_without_a_step_reads_the_highest_block() {
    let mut j = job_of(StockShape::FromModel { source: "part".into() }, Some(part(&SLOTTED)), (0.0, -DROP, 0.0, false));
    j.block(([20.0, 20.0, DROP + 5.0], [0.0, 0.0, -DROP]));
    j.block(([10.0, 20.0, DROP], [22.0, 0.0, -DROP]));
    j.held("its jaws do not reach the stock", "a slot");
}

/// With no step the frame is on the floor, and each height is judged with the same words.
#[test]
fn a_vise_without_a_step_is_judged_as_before() {
    let rows: [(&[f64], Option<&str>); 5] = [
        (&[17.0], None),
        (&[17.0, 5.0], None),
        (&[5.0], Some("starts 12.000 mm over the block on its floor")),
        (&[16.0, 5.0], Some("starts 1.000 mm over the block on its floor")),
        (&[19.0, 5.0], Some("reaches 2.000 mm under the top of the block on its floor")),
    ];
    for (blocks, held) in rows {
        let mut j = job(0.0, -DROP, 0.0, false);
        for (k, high) in blocks.iter().enumerate() {
            j.block(([20.0, 20.0, *high], [20.0 * k as f64, 0.0, -DROP]));
        }
        let case = format!("{blocks:?}");
        match held {
            None => assert!(j.found().is_empty(), "{case}: {:?}", j.found()),
            Some(words) => j.held(words, &case),
        }
        assert_eq!(j.hole(-20.0, 0.0).is_err(), held.is_some(), "{case}");
    }
}
