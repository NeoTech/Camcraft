//! #10114: the low links of the leaning contour of #10002, where the setups before cut the stock
//! under them. What those setups surely cut is turned into the setup of the contour, and it proves the
//! links. Beside each job that posts there are jobs where the links do go through metal that a setup
//! before left. The metal is measured by the reader of #10002, which reads no code of the laws.
//!
//! Provenance: our own synthetic fixture (that of #10002); no vendor material.
//!
//! Gate map (#10114): covers app::rest (upright_sure), app::operation (rapid_stack_again), app::posting.
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, DeleteEntity, DeleteOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine,
    SetPatternInstanceEnabled, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{GeoSel, OpParams, OpStatus, SrcRef, status_of};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::model;
use flecs_ecs::prelude::World;

use super::{R, STOCK_TOP, X, at_section, channel, contour, depth, links, long_mill, plates, result};

/// A slot along X of the block: its width, its middle in Y, its two ends in X and its floor.
#[derive(Clone, Copy, Debug)]
struct Cut {
    width: f64,
    y: f64,
    x: (f64, f64),
    floor: f64,
}

/// The slot of the issue: the links are in its air.
const OPEN: Cut = Cut { width: 24.0, y: 0.0, x: (-40.0, 40.0), floor: 40.5 };

const BLOCK: StockShape = StockShape::Box { dx: 40.0, dy: 40.0, dz: STOCK_TOP };

struct Job {
    world: World,
    h: History,
    edges: Vec<GeoSel>,
    /// The post can refuse the job by a law that this change does not touch: a part of its text.
    other: Option<&'static str>,
}

impl Job {
    /// The block with its plates, and Setup1.
    fn new() -> Self {
        Self::on(BLOCK)
    }

    fn on(stock: StockShape) -> Self {
        let (world, mut h) = (camcraft_app::world::new_world(), History::default());
        if matches!(stock, StockShape::FromModel { .. }) {
            h.execute(&world, ImportModel::from_mesh("blank", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, STOCK_TOP))));
        }
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
        let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
        let edges = plates(&world, &mut h);
        Self { world, h, edges, other: None }
    }

    fn make(&mut self, name: &str, tool: &str, src: SrcRef, params: OpParams) {
        self.h.execute(&self.world, CreateOperation::new(&self.world, name, tool, src, params).expect(name));
        self.again(name);
    }

    fn again(&mut self, name: &str) {
        self.h.execute(&self.world, GenerateOperation::new(&self.world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }

    /// The slot `cut` in the active setup, with a mill as wide as it.
    fn slot(&mut self, name: &str, cut: Cut) {
        let mill = format!("Mill {name}");
        self.h.execute(&self.world, AddTool::new(&self.world, &mill, Tool { diameter: cut.width, shank_d: cut.width, ..long_mill() }).expect("tool"));
        self.make(name, &mill, SrcRef::Stock, channel(cut.width, cut.x, cut.y, cut.floor));
    }

    /// The setup after `before`: it takes that stock, and the part stands turned by `angles`.
    fn setup(&mut self, name: &str, before: &str, angles: [f64; 3]) {
        if angles[2] % 90.0 != 0.0 {
            // This machine swings on its own way there, and the law of #9846 reads that swing on the raw stock.
            self.other = Some("turns its rotaries on a different way");
        }
        self.h.execute(&self.world, CreateSetup::new(&self.world, Some(name), Some(before)).expect(name));
        self.h.execute(&self.world, SetSetupStockSource::new(&self.world, name, StockSource::FromPrevious).expect("carry"));
        // A new setup holds the part as the one before it does.
        let turn = if angles == [0.0; 3] { AlignPartToSetup::new(&self.world, name, None) } else { AlignPartToSetup::angles(&self.world, name, angles) };
        if let Ok(turn) = turn {
            self.h.execute(&self.world, turn);
        }
        self.h.execute(&self.world, ActivateSetup::new(&self.world, Some(name)).expect("activate"));
    }

    fn contour(&mut self, name: &str, retract: f64) {
        self.make(name, "Ball", SrcRef::Selection(self.edges.clone()), contour(retract));
    }

    /// `member` in a folder with a second copy `shift` away.
    fn folder(&mut self, member: &str, shift: [f64; 3]) {
        let line = PatternKind::Linear { dir: shift, count: 2, spacing: shift.iter().map(|v| v * v).sum::<f64>().sqrt() };
        self.h.execute(&self.world, CreatePatternFolder::new(&self.world, &line, PatternOrder::ByTool, &[member.to_owned()]).expect("folder"));
    }

    /// The low contour of the issue: its rapids in stock, and its path.
    fn named(&mut self) -> (Vec<usize>, Vec<Move>) {
        self.contour("Edges", 42.0);
        let (moves, named, posted) = result(&self.world);
        let other = posted.as_ref().is_err_and(|e| self.other.is_some_and(|text| e.contains(text)));
        assert!(named.is_empty() == posted.is_ok() || other, "the post holds what verify names: {named:?}, {posted:?}");
        (named, moves)
    }
}

/// `cut` in Setup1 of a job on `stock`, and Setup2 turned by `deg` about Z.
fn turned(stock: StockShape, cut: Cut, deg: f64) -> Job {
    let mut job = Job::on(stock);
    job.slot("Slot", cut);
    job.setup("Setup2", "Setup1", [0.0, 0.0, deg]);
    job
}

/// `moves` of a setup that is turned by `deg` about Z, in the frame of the block.
fn back(moves: &[Move], deg: f64) -> Vec<Move> {
    let (s, c) = (-deg).to_radians().sin_cos();
    let xy = |x: f64, y: f64| (c * x - s * y, s * x + c * y);
    let point = |p: Point3| Point3::new(xy(p.x, p.y).0, xy(p.x, p.y).1, p.z);
    let axis = |a: [f64; 3]| [xy(a[0], a[1]).0, xy(a[0], a[1]).1, a[2]];
    moves.iter().map(|m| Move { from: point(m.from), to: point(m.to), axis: m.axis.map(axis), ..*m }).collect()
}

/// The most metal beside `cut` that rapid `i` meets in the section, less what the path cut before it.
fn metal(moves: &[Move], i: usize, cut: Cut) -> f64 {
    let Some((t, a)) = at_section(&moves[i]) else { return 0.0 };
    let before: Vec<_> = moves[..i].iter().filter(|m| m.kind != MoveKind::Rapid).filter_map(at_section).collect();
    let open = |y: f64, z: f64| (cut.x.0..=cut.x.1).contains(&X) && (y - cut.y).abs() < 0.5 * cut.width && z > cut.floor;
    let mut worst = 0.0_f64;
    for iy in -200..=200 {
        for iz in 0..=80 {
            let (y, z) = (f64::from(iy) * 0.1, STOCK_TOP - f64::from(iz) * 0.05);
            if !open(y, z) && before.iter().all(|&(t, a)| depth((y, z), t, a) <= 0.0) {
                worst = worst.max(depth((y, z), t, a));
            }
        }
    }
    worst
}

/// The angles where the ends of the edges stay out of the box round the turned block. At other ones the contour goes
/// up over the stock at an end, and it has no low link.
const ANGLES: [f64; 6] = [0.0, 180.0, 90.0, 17.3, -12.0, 100.0];

/// The job of the issue, with the contour in a setup that holds the block at each of these angles. The sampled
/// columns of a carried stock would be no proof at an angle off the quarter.
#[test]
fn a_low_link_in_a_slot_of_an_earlier_setup_posts_at_each_angle() {
    for deg in ANGLES {
        let (named, moves) = turned(BLOCK, OPEN, deg).named();
        assert_eq!(named, Vec::<usize>::new(), "{deg} deg");
        let moves = back(&moves, deg);
        let links = links(&moves);
        assert_eq!(links.len(), 2, "{deg} deg: {links:?}");
        assert!(links.iter().all(|&(i, _)| moves[i].to.z == 42.0 && metal(&moves, i, OPEN) == 0.0), "{deg} deg: the links are low, in the slot");
    }
}

/// A slot that is too narrow, one that is not deep enough, one that ends before the section, one
/// beside the links and one that leaves a wall of its own: each link through metal is named.
#[test]
fn a_link_through_metal_that_the_earlier_setup_left_is_named_at_each_angle() {
    let cuts = [
        Cut { width: 8.0, ..OPEN },
        Cut { width: 9.5, ..OPEN },
        Cut { floor: 42.0, ..OPEN },
        Cut { floor: 41.5, ..OPEN },
        Cut { x: (8.0, 40.0), ..OPEN },
        Cut { y: 9.0, ..OPEN },
        Cut { y: -14.0, ..OPEN },
    ];
    for (k, cut) in cuts.into_iter().enumerate() {
        // The first cut at each angle, each other one at three of them.
        for deg in ANGLES.into_iter().enumerate().filter(|(j, _)| k == 0 || (j + k) % 2 == 0).map(|(_, deg)| deg) {
            let (named, moves) = turned(BLOCK, cut, deg).named();
            let moves = back(&moves, deg);
            let mut struck = 0;
            for (i, _) in links(&moves) {
                let deep = metal(&moves, i, cut);
                if deep > 0.05 {
                    struck += 1;
                    assert!(named.contains(&i), "{cut:?} at {deg} deg: link {i} goes {deep:.3} mm deep, named: {named:?}");
                }
            }
            assert!(struck > 0, "{cut:?} at {deg} deg: a link goes through metal");
        }
    }
}

/// A half of the opening from each of two setups, and the same with the second half missing.
#[test]
fn the_cuts_of_two_setups_and_of_the_setup_itself_count_together() {
    // The links strike on the side of Y-, so that half is the second one.
    let (right, left) = (Cut { width: 13.0, y: 5.5, ..OPEN }, Cut { width: 13.0, y: -5.5, ..OPEN });
    let made = |own: bool, middle: bool, lean: bool| {
        let mut job = Job::new();
        job.slot("Right", right);
        if lean {
            job.contour("Lean1", 47.0);
        }
        if middle {
            job.setup("Middle", "Setup1", [0.0, 0.0, 0.0]);
            job.slot("Left", left);
        }
        job.setup("Last", if middle { "Middle" } else { "Setup1" }, [0.0; 3]);
        if own {
            job.slot("Own", left);
        }
        if lean {
            job.contour("Lean2", 47.0);
        }
        if lean {
            // This post cannot change the setup after a tool centre point section.
            job.other = Some("cannot cancel compensation");
        }
        job.named().0
    };
    assert!(!made(false, false, false).is_empty(), "one half alone");
    for (own, middle, lean) in [(true, false, false), (false, true, false), (true, false, true), (false, true, true)] {
        assert_eq!(made(own, middle, lean), Vec::<usize>::new(), "own {own}, middle {middle}, lean {lean}");
    }
}

/// A setup that holds the part upside down is between. The slot of Setup1 is open again after the second turn. A
/// slot of the setup between is on the bottom of the block, and it opens nothing at the top.
#[test]
fn only_a_cut_from_above_opens_the_stock_after_two_turns_over() {
    // Upside down the block stands from Z-4 to Z40. The slot is beside the part.
    let low = Cut { width: 12.0, y: 9.0, floor: 36.5, ..OPEN };
    let made = |first: bool| {
        let mut job = Job::new();
        if first {
            job.slot("Slot", OPEN);
        }
        job.setup("Over", "Setup1", [180.0, 0.0, 0.0]);
        job.slot("Below", low);
        job.setup("Last", "Over", [0.0; 3]);
        job.named().0
    };
    assert_eq!(made(true), Vec::<usize>::new());
    assert!(!made(false).is_empty(), "the slot is on the other side");
}

/// Only a leaning contour of Setup1 cut there. What it left beside its cut is not known here.
#[test]
fn a_leaning_cut_of_an_earlier_setup_opens_nothing() {
    let mut job = Job::new();
    job.contour("Lean", 47.0);
    job.setup("Setup2", "Setup1", [0.0; 3]);
    assert!(!job.named().0.is_empty());
}

/// The second setup declares a block: one that is taller, one that is longer along the slot, and one that is not
/// turned with the part and fills what the turned block leaves empty. Setup1 did not cut that material.
#[test]
fn a_declared_block_that_no_setup_cut_stays_in_the_way() {
    for (deg, dx, dz) in [(0.0, 40.0, STOCK_TOP + 2.0), (0.0, 50.0, STOCK_TOP), (180.0, 50.0, STOCK_TOP), (17.3, 48.0, STOCK_TOP), (17.3, 40.0, STOCK_TOP)] {
        let mut job = turned(BLOCK, OPEN, deg);
        job.h.execute(&job.world, SetStock::new(&job.world, StockShape::Box { dx, dy: 40.0, dz }, Default::default()).expect("declared"));
        job.contour("Edges", 42.0);
        let (moves, named, posted) = result(&job.world);
        assert!(links(&back(&moves, deg)).iter().all(|&(i, _)| moves[i].to.z == 42.0), "{deg} deg: the links are low");
        assert!(!named.is_empty() && posted.is_err(), "{deg} deg, {dx} x {dz} mm");
    }
}

/// The setup between declares a block that is longer along the slot, and the last setup takes what it leaves. Setup1 did
/// not cut the ends of that block, and the law of #9140 holds the post.
#[test]
fn a_block_that_a_setup_between_declares_holds_the_post() {
    for (dx, posts) in [(40.0, true), (50.0, false)] {
        let mut job = Job::new();
        job.slot("Slot", OPEN);
        job.setup("Middle", "Setup1", [0.0; 3]);
        job.h.execute(&job.world, SetStock::new(&job.world, StockShape::Box { dx, dy: 40.0, dz: STOCK_TOP }, Default::default()).expect("declared"));
        job.setup("Last", "Middle", [0.0; 3]);
        job.contour("Edges", 42.0);
        let (_, named, posted) = result(&job.world);
        assert_eq!(posted.is_ok(), posts, "{dx} mm: {named:?}, {posted:?}");
    }
}

/// The contour in a folder: its second copy is 10 mm beside the slot, or along it. The first place alone is read, so
/// the two are held as before.
#[test]
fn the_low_links_of_a_contour_in_a_pattern_folder_stay_held() {
    for shift in [[0.0, 10.0, 0.0], [10.0, 0.0, 0.0]] {
        let mut job = turned(BLOCK, OPEN, 0.0);
        assert_eq!(job.named().0, Vec::<usize>::new(), "alone");
        job.folder("Edges", shift);
        job.again("Edges");
        let (_, named, posted) = result(&job.world);
        assert!(!named.is_empty() && posted.is_err(), "{shift:?}: {named:?}, {posted:?}");
    }
}

/// The slot of Setup1 is in a folder. With its first copy off the program cuts it at the second place only, and
/// the links are in metal.
#[test]
fn a_slot_that_the_program_cuts_at_another_place_opens_nothing_here() {
    let mut job = Job::new();
    job.slot("Slot", OPEN);
    job.folder("Slot", [0.0, 30.0, 0.0]);
    job.again("Slot");
    job.setup("Setup2", "Setup1", [0.0; 3]);
    assert_eq!(job.named().0, Vec::<usize>::new(), "cut at its own place");
    job.h.execute(&job.world, SetPatternInstanceEnabled::new(&job.world, "Pattern1", 1, false).expect("copy 1 off"));
    job.again("Slot");
    job.again("Edges");
    let (_, named, posted) = result(&job.world);
    assert!(!named.is_empty() && posted.is_err(), "{named:?}, {posted:?}");
}

/// The verdict reads the slot of Setup1 and the block of Setup2, so a change of them makes the contour stale.
#[test]
fn a_change_of_the_slot_makes_the_contour_stale() {
    let made = || {
        let mut job = turned(BLOCK, OPEN, 0.0);
        assert_eq!(job.named().0, Vec::<usize>::new());
        job
    };
    let stale = |job: &Job| status_of(&job.world, &model::find_by_name(&job.world, "Edges").expect("Edges")) == OpStatus::Stale;
    assert!(!stale(&made()));
    let mut job = made();
    job.h.execute(&job.world, EditOperationParams::new(&job.world, "Slot", channel(24.0, OPEN.x, 0.0, 42.0)).expect("edit"));
    job.again("Slot");
    assert!(stale(&job), "a floor at Z42");
    let mut job = made();
    job.h.execute(&job.world, DeleteOperation::new(&job.world, "Slot").expect("delete"));
    assert!(stale(&job), "no slot");
    let mut job = made();
    job.h.execute(&job.world, AlignPartToSetup::angles(&job.world, "Setup2", [0.0, 0.0, 31.0]).expect("turn"));
    assert!(stale(&job), "another turn");
    let mut job = made();
    job.h.execute(&job.world, SetStock::new(&job.world, StockShape::Box { dx: 50.0, dy: 40.0, dz: STOCK_TOP }, Default::default()).expect("declared"));
    assert!(stale(&job), "a longer block in Setup2");
    // Out of the program: held, also when the contour is made again.
    let mut job = made();
    job.h.execute(&job.world, EditOperationParams::with_suppressed(&job.world, "Slot", true).expect("suppress"));
    assert!(result(&job.world).2.is_err(), "a suppressed slot");
    job.again("Edges");
    assert!(result(&job.world).2.is_err(), "made again");
}

/// A round stock: its uncut shape is a mesh in the true round, and the slot is the same. The links of the wide one go up
/// at the ends, and the law of the cutter names them first: that finding stays when the second reading clears a rapid.
#[test]
fn the_slot_of_an_earlier_setup_counts_in_a_round_stock() {
    let narrow = Cut { width: 8.0, ..OPEN };
    for (diameter, cut, deg) in [(50.0, OPEN, 0.0), (50.0, OPEN, 90.0), (50.0, OPEN, 17.3), (50.0, narrow, 0.0), (50.0, narrow, 17.3), (56.0, narrow, 17.3)] {
        let mut job = turned(StockShape::Cylinder { diameter, height: STOCK_TOP }, cut, deg);
        let (named, moves) = job.named();
        let moves = back(&moves, deg);
        let struck: Vec<usize> = links(&moves).iter().map(|&(i, _)| i).filter(|&i| metal(&moves, i, cut) > 0.0).collect();
        assert!(struck.iter().all(|i| named.contains(i)), "{diameter} mm, {cut:?}, {deg} deg: {struck:?} of {named:?}");
        assert_eq!(struck.is_empty(), cut.width > 8.0, "{diameter} mm, {cut:?}, {deg} deg");
        assert_eq!(named.is_empty(), struck.is_empty(), "{diameter} mm, {cut:?}, {deg} deg: {named:?}");
        assert!(links(&moves).iter().all(|&(i, _)| (moves[i].to.z == 42.0) == (diameter == 50.0)), "{deg} deg: low links");
    }
}

/// The slot floor is 0.02 mm under the ball. The true round of a stock can stand past its mesh by more than that, so the
/// room is no proof there. The faces of a box are exact.
#[test]
fn the_mesh_error_of_the_carried_stock_is_kept_clear() {
    let ball = 42.0 - (R - R * std::f64::consts::FRAC_1_SQRT_2);
    let cut = Cut { floor: ball - 0.02, ..OPEN };
    for (stock, clear) in [(BLOCK, true), (StockShape::Cylinder { diameter: 50.0, height: STOCK_TOP }, false)] {
        let mut job = turned(stock, cut, 0.0);
        assert_eq!(job.named().0.is_empty(), clear, "clear: {clear}");
    }
}

/// The model that the stock was made from is gone, so nobody knows how far the true stock stands past the mesh.
#[test]
fn a_carried_stock_of_unknown_shape_holds_the_low_links() {
    for gone in [false, true] {
        let mut job = turned(StockShape::FromModel { source: "blank".into() }, OPEN, 0.0);
        if gone {
            job.h.execute(&job.world, DeleteEntity::new(&job.world, "blank").expect("delete"));
        }
        job.contour("Edges", 42.0);
        assert_eq!(result(&job.world).1.is_empty(), !gone, "gone: {gone}");
    }
}
