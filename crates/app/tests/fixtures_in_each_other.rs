//! Two fixtures with known sizes that stand in each other hold the post, with the two names and the
//! depth (#10176). On `main` such a job posts with no word. Fixtures that touch, that are 0.1 mm
//! apart, or that go into each other only where the sizes do not tell all of the steel, ask nothing.
//! Provenance: our own fixtures over plain workholding practice; the first job is the one of the issue.
//! Gate map: covers app::seat_check, app::accessory, app::modvise, app::plate, app::vise, app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, InsertAccessory, InsertFixture, InsertPlate, InsertVise,
    MoveFixture, PlaceModVisePair, PlatePlacement, SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::fixture_library::FixtureEntry;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle, quat_rotate_point};
use camcraft_app::modvise::{self, JawParams, ModVisePreset};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::plate;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::seat_check::facts::vise_facts;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};

#[path = "fixtures_in_each_other/sizes.rs"]
mod sizes;
#[path = "fixtures_in_each_other/usual.rs"]
mod usual;

const KIND: &str = "fixture_in_a_fixture";
/// Far from the stock: nothing there holds the part.
const FAR: f64 = 2000.0;

fn at(x: f64, y: f64, z: f64, deg: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: quat_from_axis_angle(2, deg.to_radians()) }
}

struct Job {
    world: World,
    h: History,
}

/// The stock of the job, and nothing that holds it.
fn bare() -> Job {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: 40.0 }, Location::default()).expect("stock"));
    Job { world, h }
}

/// The stock in a vise of its own. The fixtures of each test stand far from it.
fn job() -> Job {
    let mut j = bare();
    let cmd = InsertVise::new(&j.world, &six_inch(), None, VisePlacement::FitStock).expect("vise");
    j.h.execute(&j.world, cmd);
    j
}

fn six_inch() -> ViseParams {
    vise::size("6 in").expect("size").half_open()
}

fn jaw() -> JawParams {
    modvise::PRESETS.first().map(ModVisePreset::fixed).expect("preset")
}

impl Job {
    fn vise(&mut self, p: &ViseParams, l: Location) -> String {
        let cmd = InsertVise::new(&self.world, p, None, VisePlacement::At(l)).expect("vise");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn plate(&mut self, l: Location) -> String {
        let p = plate::PRESETS.first().expect("preset").params();
        let cmd = InsertPlate::new(&self.world, &p, None, PlatePlacement::At(l)).expect("plate");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn put(&mut self, a: &Accessory, l: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, a, None, AccessoryPlacement::At(l)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn jaw(&mut self, p: &JawParams, l: Location) -> String {
        let entry = FixtureEntry {
            name: "Jaw".into(),
            note: None,
            datum: Location::default(),
            facets: p.mesh().expect("mesh"),
            step_source: None,
            profile: None,
        };
        let cmd = InsertFixture::new(&self.world, &entry, None, l).expect("jaw").with_mod_jaw(p.clone());
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn go(&mut self, name: &str, l: Location) {
        self.h.execute(&self.world, MoveFixture::new(&self.world, name, l).expect("move"));
    }

    fn found(&self) -> Vec<Finding> {
        seat_check::findings(&self.world).into_iter().filter(|f| f.kind == KIND).collect()
    }

    /// The one hold on two fixtures in each other: it has the two names and the depth.
    fn held(&self, owner: &str, what: &str, case: &str) -> Finding {
        let mut found = self.found();
        assert!(found.len() == 1, "{case}: {found:?}");
        let f = found.remove(0);
        let what = format!("{what}. No machine has two fixtures in one place");
        assert!(f.level == Level::Hold && f.fixture == owner && f.what.starts_with(&what), "{case}: want '{owner}': {what}: {f:?}");
        assert!(!f.text().contains("seated again"), "{case}: nothing here was to be seated: {}", f.text());
        assert!(!f.seats() && f.hang.is_none(), "{case}: no seat, and no word of the user: {f:?}");
        f
    }

    fn clear(&self, case: &str) {
        assert!(self.found().is_empty(), "{case}: {:?}", self.found());
    }

    /// The post of one hole into the top of the stock.
    fn post(&mut self) -> Result<posting::Posted, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: None,
            break_through_from: Default::default(),
            clearance_z: Height::fixed(120.0),
            retract_z: Some(Height::fixed(100.0)),
            top_z: Height::fixed(40.0),
            bottom_z: Some(Height::fixed(30.0)),
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 40.0, floor_z: 30.0, through: false, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world)
    }

    fn posts(&mut self, case: &str) {
        self.clear(case);
        let posted = self.post().unwrap_or_else(|why| panic!("{case}: refused: {why}"));
        assert!(posted.program.contains("M30"), "{case}");
    }
}

/// A mod vise jaw at the end of a 6 in vise, `deep` in its bed, all of it turned by `deg`.
fn jaw_at_the_end(deep: f64, deg: f64) -> (Job, String, String) {
    let (mut j, p, m) = (job(), six_inch(), jaw());
    let q = quat_from_axis_angle(2, deg.to_radians());
    let place = |x: f64, y: f64, z: f64| {
        let d = quat_rotate_point(q, Point3::new(x, y, z));
        Location { pos: Point3::new(FAR + d.x, d.y, d.z), rot: q }
    };
    let vise = j.vise(&p, place(0.0, 0.0, 0.0));
    let side = 0.5 * (p.width + m.body_width) - m.centre_x();
    let jaw = j.jaw(&m, place(side - deep, -100.0, -p.base_height));
    (j, vise, jaw)
}

/// The job of the issue: held with the two names and the depth, at each turn, and the post is refused.
#[test]
fn a_mod_vise_jaw_in_a_vise_holds_the_post() {
    for deg in [0.0, 30.0, 90.0, 211.0] {
        for deep in [0.1, 5.0] {
            let case = format!("{deep} in, turned {deg}");
            let (mut j, vise, jaw) = jaw_at_the_end(deep, deg);
            let f = j.held(&vise, &format!("the mod vise jaw '{jaw}' stands {deep:.3} mm in it"), &case);
            let why = j.post().err().unwrap_or_else(|| panic!("{case}: it posts"));
            assert!(why.contains(&f.text()), "{case}: {why}");
        }
    }
}

/// The same jaw in contact, 0.01 mm in it, or 0.1 mm beside it posts.
#[test]
fn a_mod_vise_jaw_that_touches_a_vise_posts() {
    for deg in [0.0, 30.0, 90.0, 211.0] {
        for deep in [0.0, 0.01, -0.1] {
            let (mut j, ..) = jaw_at_the_end(deep, deg);
            j.posts(&format!("{deep} in, turned {deg}"));
        }
    }
}

/// A pair of jaws that CamCraft places on a plate stands on it and posts. 5 mm down it is held.
#[test]
fn a_mod_vise_on_its_own_plate_posts() {
    let mut j = bare();
    let p = plate::preset("770MX table 28 x 15 in").expect("preset").params();
    let fixed = jaw();
    let hole = p.grid().locate("C14").expect("hole");
    let corner = at(-fixed.centre_x() - hole.0, -22.0 - fixed.face_offset - hole.1, 0.0, 0.0);
    let cmd = InsertPlate::new(&j.world, &p, None, PlatePlacement::At(corner)).expect("plate");
    let plate = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let adjustable = modvise::PRESETS.first().map(ModVisePreset::adjustable).expect("preset");
    let cmd = PlaceModVisePair::new(&j.world, &plate, &fixed, &adjustable, "C14", 0.0).expect("pair");
    let name = cmd.names().0.to_owned();
    j.h.execute(&j.world, cmd);
    j.posts("on the plate");
    let e = model::find_by_name(&j.world, &name).expect("jaw");
    let mut down = model::transform_of(&j.world, &e).expect("place");
    down.pos.z -= 5.0;
    j.go(&name, down);
    j.held(&plate, &format!("the mod vise jaw '{name}' stands 5.000 mm in it"), "5 mm down in the plate");
}

/// Two of one kind in one place, and two vises in each other. The card of each vise has the hold.
#[test]
fn two_of_one_kind_are_read() {
    let mut j = job();
    let p = six_inch();
    let a = j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
    let b = j.vise(&p, at(FAR + p.width, 0.0, 0.0, 0.0));
    j.clear("side by side");
    j.go(&b, at(FAR + p.width - 5.0, 0.0, 0.0, 0.0));
    j.held(&a, &format!("the vise '{b}' stands 5.000 mm in it"), "two vises");
    for f in vise_facts(&j.world, None).iter().filter(|f| f.vise == a || f.vise == b) {
        assert!(f.found.iter().any(|f| f.kind == KIND), "'{}' does not have it", f.vise);
    }
    let mut j = job();
    let block = Accessory::Block { length: 40.0, width: 20.0, height: 30.0 };
    let a = j.put(&block, at(FAR, 0.0, 0.0, 0.0));
    let b = j.put(&block, at(FAR, 0.0, 0.0, 0.0));
    j.held(&a, &format!("the block '{b}' stands 20.000 mm in it"), "one place");
}

/// Fixtures of two setups are never on the machine at one time.
#[test]
fn two_setups_can_use_one_place() {
    let mut j = job();
    let block = Accessory::Block { length: 40.0, width: 20.0, height: 30.0 };
    for s in ["S1", "S2"] {
        let cmd = CreateSetup::new(&j.world, Some(s), None).expect("setup");
        j.h.execute(&j.world, cmd);
        let cmd = InsertAccessory::new(&j.world, &block, Some(s), AccessoryPlacement::At(at(FAR, 0.0, 0.0, 0.0))).expect("block");
        j.h.execute(&j.world, cmd);
    }
    j.clear("one block in each setup");
    let cmd = InsertAccessory::new(&j.world, &block, Some("S2"), AccessoryPlacement::At(at(FAR + 35.0, 0.0, 0.0, 0.0))).expect("block");
    j.h.execute(&j.world, cmd);
    let found = j.found();
    assert!(found.len() == 1 && found[0].setup == "S2" && found[0].what.contains("5.000 mm in it. "), "{found:?}");
}

/// A block in the jaw of a vise has the word of the vise only, one time.
#[test]
fn a_block_in_a_vise_is_said_one_time() {
    let (mut j, p) = (job(), six_inch());
    j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
    j.put(&Accessory::Block { length: 40.0, width: 20.0, height: 30.0 }, at(FAR, 5.0, 0.0, 0.0));
    j.clear("this rule says nothing of it");
    let all = seat_check::findings(&j.world);
    assert_eq!(all.iter().filter(|f| f.level == Level::Hold).count(), 1, "{all:?}");
}

/// The middle of the top of the screw housing of `p`, in the frame of the vise.
fn housing_top(p: &ViseParams) -> (f64, f64) {
    (p.jaw_body_depth - p.length + 0.5 * p.housing_length, p.housing_height - p.seat_height())
}

/// A block or parallels in the screw housing of a vise have the word of the vise only (#10034), one
/// time. A step block, which that rule does not read, has the word of this one.
#[test]
fn steel_in_the_screw_housing_is_said_one_time() {
    let p = six_inch();
    let (y, top) = housing_top(&p);
    let block = Accessory::Block { length: 20.0, width: 10.0, height: 30.0 };
    let pair = Accessory::Parallels { height: 30.0, thickness: 6.0, length: 20.0, spacing: 8.0 };
    let step = Accessory::StepBlock { steps: 1, rise: 30.0, run: 10.0, width: 20.0 };
    for (what, ours) in [(&block, false), (&pair, false), (&step, true)] {
        for deep in [0.5, 5.0] {
            let case = format!("{what:?}, {deep} in the housing");
            let mut j = job();
            let vise = j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
            let name = j.put(what, at(FAR, y, top - deep, 0.0));
            let holds: Vec<Finding> = seat_check::findings(&j.world).into_iter().filter(|f| f.level == Level::Hold).collect();
            let place = if ours { "it. No machine" } else { "the screw housing of the vise" };
            let said = holds.iter().map(|f| f.what.matches(&format!("'{name}' stand")).count()).sum::<usize>();
            assert!(holds.len() == 1 && said == 1 && holds[0].fixture == vise, "{case}: {holds:?}");
            assert!(holds[0].what.contains(&format!("{deep:.3} mm in {place}")) && (holds[0].kind == KIND) == ours, "{case}: {holds:?}");
            assert!(j.post().is_err(), "{case}: it posts");
        }
        let mut j = job();
        j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
        j.put(what, at(FAR, y, top, 0.0));
        j.posts(&format!("{what:?} on the housing"));
    }
}

/// The word of the vise on a block does not hide that the block is in a soft jaw too: that is a second
/// fault. A block in a soft jaw between the jaws is one fault, and the vise says it.
#[test]
fn a_block_in_the_housing_does_not_hide_the_soft_jaw_that_it_is_in() {
    let p = six_inch();
    let (y, top) = housing_top(&p);
    let block = Accessory::Block { length: 20.0, width: 20.0, height: 30.0 };
    let soft = Accessory::soft_jaw(40.0, 40.0, 20.0);
    // The soft jaw stands on the housing, 3 mm in the end of the block, or against it.
    for (into, named) in [(3.0, true), (0.0, false)] {
        for deep in [5.0, 0.0] {
            let case = format!("{into} in the soft jaw, {deep} in the housing");
            let mut j = job();
            j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
            let block = j.put(&block, at(FAR, y, top - deep, 0.0));
            let jaw = j.put(&soft, at(FAR + 30.0 - into, y - 10.0, top, 0.0));
            let all = seat_check::findings(&j.world);
            assert_eq!(all.iter().any(|f| f.what.contains("mm in the screw housing")), deep > 0.0, "{case}: {all:?}");
            if named {
                j.held(&jaw, &format!("the block '{block}' stands 3.000 mm in it"), &case);
            } else {
                j.clear(&case);
            }
        }
    }
    let mut j = job();
    j.vise(&p, at(FAR, 0.0, 0.0, 0.0));
    j.put(&soft, at(FAR, -20.0, 0.0, 0.0));
    j.put(&block, at(FAR, -27.0, 0.0, 0.0));
    j.clear("in a soft jaw between the jaws");
    let all = seat_check::findings(&j.world);
    assert!(all.iter().any(|f| f.level == Level::Hold && f.what.contains("stands 3.000 mm in the soft jaw '")), "{all:?}");
}

/// Saved and opened again, the same two fixtures are named.
#[test]
fn a_saved_job_is_held_when_it_is_opened() {
    let (j, ..) = jaw_at_the_end(5.0, 30.0);
    let dir = std::env::temp_dir().join(format!("camcraft-10176-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join("two.camproj");
    project::save(&j.world, &path).expect("save");
    let back = new_world();
    project::load(&back, &path).expect("load");
    std::fs::remove_dir_all(&dir).expect("clean");
    let whats = |w: &World| seat_check::findings(w).into_iter().filter(|f| f.kind == KIND).map(|f| f.what).collect::<Vec<_>>();
    assert_eq!(whats(&back), whats(&j.world));
    assert_eq!(whats(&back).len(), 1);
}
