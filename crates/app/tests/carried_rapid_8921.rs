//! #8921, #9916: a rapid straight down in a setup that takes its stock from an
//! earlier one. The stock was read as the box round it, and no cut of any setup
//! counted, so a rapid through air was held: air that a face of the same setup or
//! a slot of the setup before had opened, and the corner that a turned block leaves
//! empty in its box. Each case that posts now has cases beside it where the tool
//! does meet the stock, and those stay held.
//!
//! Provenance: the jobs of the two issues and of their comments (their own
//! numbers) and our own synthetic blocks; no vendor material.
//!
//! Gate map (#8921): covers app::operation (prior_reread, rapid_stack, generate),
//! app::rest (dive_places), sim::verify (dive_proof).
//! Lane shape: runs in seconds.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupRelative, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::cube;
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the read must not open, and the stamp of what it reads.
#[path = "carried_rapid_8921/held.rs"]
mod held;

const MILL: &str = "EM-0600-4FL";
const DRILL: &str = "DR-0400";

/// A slot along X from `x.0` to `x.1` at `y`, with its floor at `z.1` and its top at `z.0`.
struct Slot {
    x: (f64, f64),
    y: f64,
    width: f64,
    z: (f64, f64),
    clearance: f64,
    retract: f64,
}

impl Slot {
    fn params(&self) -> OpParams {
        OpParams::Slot {
            links: Links::PLANAR,
            a: Point2::new(self.x.0, self.y),
            b: Point2::new(self.x.1, self.y),
            width: self.width,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(self.clearance),
            retract_z: Some(Height::fixed(self.retract)),
            top_z: Height::fixed(self.z.0),
            bottom_z: Height::fixed(self.z.1),
            stepdown: 2.0,
            stepover: 2.4,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            extend_start: 0.0,
            extend_end: 0.0,
            floor_radius: 0.0,
            picks: Default::default(),
        }
    }
}

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: Some(3.0),
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A hole of 4 mm at `xy` with its R plane at Z12.
fn hole(xy: (f64, f64)) -> OpParams {
    hole_from(xy, 12.0)
}

fn hole_from(xy: (f64, f64), top: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![Hole { xy: Point2::new(xy.0, xy.1), radius: 2.0, entry_z: top, floor_z: top - 10.0, through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(),
        deep_peck: None,
    }
}

/// A job on a block `size` that stands on Z0 about the origin of X and Y, with Setup1 active.
struct Job {
    world: World,
    history: History,
}

impl Job {
    fn on(size: [f64; 3]) -> Self {
        let mut job = Self { world: camcraft_app::world::new_world(), history: History::default() };
        // The part is a plate at the bottom of the block: a setup turns a part.
        let at = |x: f64, y: f64, z: f64| camcraft_app::geometry::Point3::new(x, y, z);
        let plate = cube(at(-size[0] / 2.0, -size[1] / 2.0, 0.0), at(size[0] / 2.0, size[1] / 2.0, 1.0));
        job.history.execute(&job.world, ImportModel::from_mesh("part", plate));
        job.stock(size, 0.0);
        let tool = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        let long = Tool { flute_len: 35.0, shank_d: 6.0, shank_len: 30.0, ..tool(MILL) };
        for (name, t) in [(MILL, long), (DRILL, tool(DRILL))] {
            job.history.execute(&job.world, AddTool::new(&job.world, name, t).expect("tool"));
        }
        job.history.execute(&job.world, CreateSetup::new(&job.world, None, None).expect("Setup1"));
        job
    }

    /// The stock of the active setup, with its bottom at `z`.
    fn stock(&mut self, [dx, dy, dz]: [f64; 3], z: f64) {
        let at = Location { pos: camcraft_app::geometry::Point3::new(0.0, 0.0, z), ..Default::default() };
        self.history.execute(&self.world, SetStock::new(&self.world, StockShape::Box { dx, dy, dz }, at).expect("stock"));
    }

    fn setup(&mut self, name: &str, before: &str) {
        self.history.execute(&self.world, CreateSetup::new(&self.world, None, Some(before)).expect(name));
    }

    /// The next setup holds the part as `before` does, and takes its stock.
    fn same(&mut self, name: &str, before: &str) {
        self.setup(name, before);
        self.history.execute(&self.world, SetSetupRelative::link(&self.world, name, before, [0.0; 3]).expect("same as"));
    }

    /// The next setup takes the stock of `before`, turned by `angles`.
    fn turned(&mut self, name: &str, before: &str, angles: [f64; 3]) {
        if angles == [0.0; 3] {
            return self.same(name, before);
        }
        self.setup(name, before);
        self.history.execute(&self.world, AlignPartToSetup::angles(&self.world, name, angles).expect("turn"));
    }

    /// Create and generate; the findings of the operation, and its error where it has no path.
    fn cut(&mut self, name: &str, tool: &str, params: OpParams) -> Result<Vec<Warning>, String> {
        let op = CreateOperation::new(&self.world, name, tool, SrcRef::Stock, params).expect("create");
        self.history.execute(&self.world, op);
        self.history.execute(&self.world, GenerateOperation::new(&self.world, name).map_err(|e| format!("{e:?}"))?);
        let e = model::find_by_name(&self.world, name).expect("operation");
        if let Some(t) = model::toolpath_of(&self.world, &e).filter(|t| !t.path.moves.is_empty()) {
            return Ok(t.warnings.clone());
        }
        let op = model::operation_of(&self.world, &e).expect("operation");
        Err(camcraft_app::operation::generate(&self.world, &op, name).err().map_or_else(|| "no path".into(), |e| e.to_string()))
    }

    /// An operation that must be clean.
    fn clean(&mut self, name: &str, tool: &str, params: OpParams) {
        let found = self.cut(name, tool, params).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(found.is_empty(), "{name}: {found:?}");
    }

    /// The refusal of the post, or `Ok`.
    fn post(&self) -> Result<(), String> {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let out = std::env::temp_dir().join(format!("camcraft-8921-{}-{n}.nc", std::process::id()));
        let said = posting::post_setup(&self.world, &out).map(|_| ());
        let _ = std::fs::remove_file(&out);
        said
    }

    fn posts(&self) {
        assert_eq!(self.post(), Ok(()));
    }

    fn held(&self, name: &str) {
        let said = self.post().expect_err("held");
        assert!(said.contains(name) && said.contains("travels through stock"), "{name}: {said}");
    }
}

fn rapids(found: &[Warning]) -> usize {
    found.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count()
}

/// The slot of #8921: from its clearance plane it goes down to Z10.5.
fn low_slot(y: f64) -> OpParams {
    Slot { x: (-15.0, 15.0), y, width: 6.0, z: (10.0, 8.0), clearance: 30.0, retract: 10.5 }.params()
}

/// #8921: Setup1 faces to Z12, Setup2 faces to Z10, and its slot goes down over that floor.
#[test]
fn a_rapid_over_a_floor_that_the_same_setup_faced_posts() {
    let mut job = Job::on([50.0, 40.0, 15.0]);
    job.clean("Face1", MILL, face(12.0));
    job.same("Setup2", "Setup1");
    job.clean("Face2", MILL, face(10.0));
    job.clean("Slot3", MILL, low_slot(4.0));
    job.posts();
}

/// The same slot with no face in Setup2: the stock stands at Z12 under the rapid to Z10.5.
#[test]
fn the_same_rapid_over_the_floor_of_the_setup_before_is_held() {
    let mut job = Job::on([50.0, 40.0, 15.0]);
    job.clean("Face1", MILL, face(12.0));
    job.same("Setup2", "Setup1");
    let found = job.cut("Slot3", MILL, low_slot(4.0)).expect("path");
    assert!(rapids(&found) > 0, "{found:?}");
    job.held("Slot3");
}

/// Setup2 cuts a channel only, and the slot goes down `off` mm beside its middle. The channel has 10 mm, the tool 6 mm.
#[test]
fn a_rapid_beside_a_channel_of_the_same_setup_is_held_at_its_wall() {
    for (off, held) in [(0.0, false), (1.9, false), (2.1, true), (-2.1, true), (9.0, true)] {
        let mut job = Job::on([50.0, 40.0, 15.0]);
        job.clean("Face1", MILL, face(12.0));
        job.same("Setup2", "Setup1");
        job.clean("Channel", MILL, Slot { x: (-15.0, 15.0), y: 4.0, width: 10.0, z: (12.0, 10.0), clearance: 30.0, retract: 16.0 }.params());
        let found = job.cut("Slot3", MILL, low_slot(4.0 + off)).expect("path");
        assert_eq!(rapids(&found) > 0, held, "{off} mm beside: {found:?}");
        if held { job.held("Slot3") } else { job.posts() }
    }
}

/// The deep slot of the comment on #8921, `y` mm beside the wide slot that Setup1 cut to Z16.
fn deep_after_wide(y: f64, declared: Option<([f64; 3], f64)>) -> (Job, Vec<Warning>) {
    let mut job = Job::on([100.0, 40.0, 30.0]);
    // 26 mm wide: the walls are at Y 13 and -13.
    job.clean("Wide", MILL, Slot { x: (-20.0, 20.0), y: 0.0, width: 26.0, z: (30.0, 16.0), clearance: 40.0, retract: 35.0 }.params());
    job.same("Setup2", "Setup1");
    if let Some((size, z)) = declared {
        job.stock(size, z);
    }
    let deep = Slot { x: (-10.0, 10.0), y, width: 6.0, z: (16.0, 6.0), clearance: 40.0, retract: 18.0 };
    let found = job.cut("Deep", MILL, deep.params()).expect("path");
    (job, found)
}

/// The air that only the setup before opened.
#[test]
fn a_rapid_down_a_slot_of_the_setup_before_posts_and_one_in_its_wall_is_held() {
    for (y, held) in [(0.0, false), (9.9, false), (-9.9, false), (10.1, true), (-10.1, true), (14.0, true)] {
        let (job, found) = deep_after_wide(y, None);
        assert_eq!(rapids(&found) > 0, held, "at Y{y}: {found:?}");
        if held { job.held("Deep") } else { job.posts() }
    }
}

/// A block that Setup2 declares is there, whatever the setup before cut: taller or wider than the stock it takes.
#[test]
fn a_declared_block_past_the_carried_one_is_not_opened_by_the_setup_before() {
    for size in [[100.0, 40.0, 33.0], [120.0, 60.0, 30.0]] {
        let (job, found) = deep_after_wide(0.0, Some((size, 0.0)));
        assert!(rapids(&found) > 0, "{size:?}: {found:?}");
        job.held("Deep");
    }
}

/// #9916: Setup1 cuts a slot in the block of 100 x 40 x 30, and Setup2 takes it turned.
fn opened(angles: [f64; 3]) -> Job {
    let mut job = Job::on([100.0, 40.0, 30.0]);
    job.clean("Opening", MILL, Slot { x: (-30.0, 30.0), y: 0.0, width: 26.0, z: (30.0, 6.0), clearance: 55.0, retract: 35.0 }.params());
    job.turned("Setup2", "Setup1", angles);
    job
}

fn drilled(angles: [f64; 3], xy: (f64, f64)) -> (Job, Result<Vec<Warning>, String>) {
    let mut job = opened(angles);
    let found = job.cut("D1", DRILL, hole(xy));
    (job, found)
}

/// `p` of the block, after a turn about Z.
fn turn(p: (f64, f64), deg: f64) -> (f64, f64) {
    let (s, c) = deg.to_radians().sin_cos();
    (c * p.0 - s * p.1, s * p.0 + c * p.1)
}

#[test]
fn a_drill_beside_the_turned_block_posts_at_each_turn() {
    for deg in [30.0, -47.0, 90.0, -90.0, 17.3] {
        // The hole of the issue is beside the block at 30 and at -47 degrees. The others are beside its long and its short side.
        // Off the quarter turns the R plane law of the planner needs more room: it reads cells.
        let room = if deg % 90.0 == 0.0 { 0.1 } else { 3.0 };
        for xy in [(-37.981, 5.785), turn((20.0, 22.0 + room), deg), turn((-52.0 - room, -5.0), deg)] {
            let back = turn(xy, -deg);
            if back.0.abs() < 52.0 && back.1.abs() < 22.0 {
                continue;
            }
            let (job, found) = drilled([0.0, 0.0, deg], xy);
            assert_eq!(found, Ok(Vec::new()), "{deg} degrees, {xy:?}");
            job.posts();
        }
    }
}

#[test]
fn a_drill_down_the_turned_opening_posts() {
    for deg in [0.0, 30.0, -47.0, 90.0] {
        for at in [(0.0, 0.0), (25.0, 7.0), (-30.0, -7.0)] {
            let (job, found) = drilled([0.0, 0.0, deg], turn(at, deg));
            assert_eq!(found, Ok(Vec::new()), "{deg} degrees, {at:?} of the block");
            job.posts();
        }
    }
}

/// A side, an edge, a corner, the wall of the opening, and the whole hole in the block.
#[test]
fn a_drill_that_meets_the_turned_block_never_posts() {
    let places = [(20.0, 21.9), (-51.9, -5.0), (51.3, 21.3), (-51.3, 21.3), (5.0, 11.2), (-32.0, -11.2), (41.0, 0.0), (0.0, 17.0)];
    for deg in [0.0, 30.0, -47.0, 90.0, 17.3] {
        for at in places {
            let (job, found) = drilled([0.0, 0.0, deg], turn(at, deg));
            let named = match &found {
                Err(e) => e.contains("is below the stock top"),
                Ok(w) => rapids(w) > 0,
            };
            assert!(named, "{deg} degrees, {at:?} of the block: {found:?}");
            assert!(job.post().is_err(), "{deg} degrees, {at:?} of the block posts");
        }
    }
}

/// Upside down, or on its side, the slot is a hollow under 6 or 7 mm of metal: no cut of Setup1 counts there.
#[test]
fn a_drill_over_the_opening_of_a_flipped_block_never_posts() {
    let over = [([180.0, 0.0, 0.0], 0.0, 0.0), ([180.0, 0.0, 30.0], 0.0, 0.0), ([0.0, 180.0, 0.0], 0.0, 0.0), ([90.0, 0.0, 0.0], -15.0, 20.0)];
    for (angles, y, stock_top) in over {
        // In the metal over the hollow, and in the hollow.
        for down in [4.0, 18.0] {
            let mut job = opened(angles);
            let found = job.cut("D1", DRILL, hole_from((0.0, y), stock_top - down));
            assert!(found.as_ref().map_or(true, |w| rapids(w) > 0), "{angles:?}, {down} mm down: {found:?}");
            assert!(job.post().is_err(), "{angles:?}, {down} mm down posts");
        }
        // The rapid of a mill, which the planner does not refuse before.
        let mut job = opened(angles);
        let found = job.cut("Mill", MILL, held::way_out((0.0, y), (0.6, 0.8), stock_top - 4.0)).expect("path");
        assert!(rapids(&found) > 0, "{angles:?}: {found:?}");
        assert!(job.post().is_err(), "{angles:?}: the mill posts");
    }
}
