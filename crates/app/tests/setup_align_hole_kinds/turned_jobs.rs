//! #10170: jobs in which a fixture of another setup is in the way of something that no path shows: a table
//! that turns the work, a bar that turns, a part in the spindle, a holder of a lathe, the smoothing of the
//! control, and a jet that goes through the sheet. The rows ask in `turned_asks`.
//! Provenance: the cases of the fourth pre-read of pull request #10402, as our own jobs.
use super::at_the_post::waiting;
use super::between_cuts::{body, made, select};
use super::no_proof::{document, revolved, stock, tool, turned};
use super::*;
use camcraft_app::commands::{
    LatheBodySpec, LoadMachine, SetPartInSpindle, SetPostOptions, SetSetupWcsFromPivot, SetSetupWorkholdingRpm, SetStockSourceOnly, SetTableStation, SetToolBody,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::machine::parse_mch;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{CenterPunchOp, JetLead, JetSide, LaserOp, MarkHead, PlasmaComp, PlasmaOp, Tilt, WaterjetOp};
use camcraft_app::part_in_spindle::{ApproachSide, Holding, SpindleDir, TableStation};
use camcraft_app::schema::PostOptions;
use camcraft_tools::lathe_holder::LathePlacement;

pub(super) const INSERT: &str = "TN-1600-0R8";
const SMALL: &str = "EM-0400-2FL";

/// The job, and the fixture of Setup2 by its middle in X and Y, its size and its heights.
pub(super) type Row = (&'static str, fn() -> (World, History), (f64, f64), (f64, f64), (f64, f64));

/// The fixtures in the questions that wait, and what the post does with this fixture there.
pub(super) fn posted((_, job, at, size, heights): Row) -> (Vec<Vec<String>>, Result<String, String>) {
    let (world, mut h) = job();
    body(&world, &mut h, "Jaw", at, size, heights);
    let end = finish(&world, &mut h);
    (waiting(&world), end)
}

/// The marks and the paths of a job, and then its program.
pub(super) fn finish(world: &World, h: &mut History) -> Result<String, String> {
    // A box is made from no model, and needs no mark.
    if let Ok(mark) = SetStockSourceOnly::new(world, true) {
        h.execute(world, mark);
    }
    made(world, h);
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

/// A slot of 10 mm, 2 mm deep from Z `top` of its own plane.
fn flat(tilt: Option<Tilt>, (top, clear): (f64, f64), [from, to]: [f64; 2], stock_to_leave: f64, width: f64) -> OpParams {
    OpParams::Slot {
        a: Point2::new(from, 0.0),
        b: Point2::new(to, 0.0),
        width,
        stock_to_leave,
        clearance_z: Height::fixed(clear),
        retract_z: Some(Height::fixed(top + 2.0)),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(top - 2.0),
        stepdown: 1.0,
        stepover: 1.0,
        feed: 200.0,
        plunge_feed: 80.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

/// A block about the origin, cut on the side that the table turns up at this A.
fn indexed(machine: &str, post: &str, half: [f64; 2], clear: f64, a_deg: f64) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, machine).expect("the machine"));
    select(&world, &mut h, post);
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("the pivot"));
    stock(&world, &mut h, StockShape::Box { dx: 2.0 * half[0], dy: 2.0 * half[0], dz: 2.0 * half[1] }, -half[1]);
    let mut cutter = catalog().into_iter().find(|(n, _)| *n == SMALL).map(|(_, t)| t).expect("the tool");
    cutter.rpm = 6000.0;
    h.execute(&world, AddTool::new(&world, SMALL, cutter).expect("add the tool"));
    // The face opposite the top is B180 here, and a machine with one A turns to it by A180.
    let (a, b, top) = if a_deg.abs() > 91.0 { (0.0, 180.0, half[1]) } else { (a_deg, 0.0, half[0]) };
    let tilt = Tilt { basis_version: 1, a_deg: a, b_deg: b, origin: [0.0; 3] };
    let params = flat(Some(tilt), (top, top + clear), [-5.0, 5.0], 0.0, 6.0);
    h.execute(&world, CreateOperation::new(&world, "Slot", SMALL, SrcRef::Stock, params).expect("the slot"));
    (world, h)
}

fn horizontal(a_deg: f64) -> (World, History) {
    indexed("Horizontal 5-axis A/B (G550-style, MMS2)", "Fanuc", [20.0, 10.0], 25.0, a_deg)
}

fn fourth_axis(a_deg: f64) -> (World, History) {
    indexed("Haas VF-2 + HRT210", "Haas", [10.0, 10.0], 10.0, a_deg)
}

/// The turning tool with a holder that goes 150 mm out from its tip.
fn long_holder() -> (World, History) {
    let (world, mut h) = turned("Lathe", 40.0);
    let holder = moved(super::version_places_stock::block(148.0, 12.0, 10.0), Point3::new(76.0, 0.0, 9.0), [0.0, 0.0, 0.0, 1.0]);
    let place = LathePlacement { radial: [1.0, 0.0, 0.0], along: [0.0, 0.0, 1.0], tip: [0.0; 3] };
    let spec = LatheBodySpec { source: "long.step".into(), facets: holder, place, zone: None };
    h.execute(&world, SetToolBody::lathe(&world, INSERT, Some(spec)).expect("the holder"));
    (world, h)
}

/// A bar in the spindle of a mill, from Z-16 to Z16, over a turning tool on the table.
pub(super) fn part_in_spindle(machine: &str) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, machine).expect("the machine"));
    select(&world, &mut h, "Tormach PathPilot");
    stock(&world, &mut h, StockShape::Cylinder { diameter: 12.0, height: 32.0 }, -16.0);
    // The part ends 2 mm under the free end, so the cut takes stock only.
    h.execute(&world, ImportModel::from_mesh("bar", revolved(&[(0.0, -16.0), (6.0, -16.0), (6.0, 14.0), (0.0, 14.0)])));
    let holding = Holding { h_register: 255, stick_out: 40.0, collet_od: 50.0 };
    h.execute(&world, SetPartInSpindle::new(&world, "Setup1", Some(holding)).expect("the mode"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup1", Some(4000.0)).expect("the collet"));
    let mut insert = catalog().into_iter().find(|(n, _)| *n == INSERT).map(|(_, t)| t).expect("the insert");
    (insert.rpm, insert.turning) = (3000.0, None);
    h.execute(&world, AddTool::new(&world, INSERT, insert).expect("add the insert"));
    let station = TableStation { tool: INSERT.into(), work_offset: 2, side: ApproachSide::MinusX, spindle: SpindleDir::M3 };
    h.execute(&world, SetTableStation::put(&world, "Setup1", station).expect("the station"));
    let face = OpParams::Facing {
        tolerance: 0.05,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(14.0),
        stepdown: 0.5,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face", INSERT, SrcRef::Entity("bar".into()), face).expect("the face"));
    (world, h)
}

/// A slot to the side X50 of its block, on a control that smooths the path by 0.25 mm or follows it.
pub(super) fn rough(smoothing: bool) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "VMC 3-axis").expect("the machine"));
    select(&world, &mut h, "LinuxCNC");
    stock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, -10.0);
    tool(&world, &mut h, "EM-1000-4FL");
    if smoothing {
        h.execute(&world, SetPostOptions::new(&world, PostOptions { smoothing, ..Default::default() }).expect("the options"));
    }
    let params = flat(None, (10.0, 30.0), [30.0, 48.25], 1.25, 16.0);
    h.execute(&world, CreateOperation::new(&world, "Slot", "EM-1000-4FL", SrcRef::Stock, params).expect("the slot"));
    (world, h)
}

const WATERJET: &str = r#"{"general":{"model":"Waterjet test","kind":"waterjet"},"kinematics":{"default":{"parts":[{"name":"X","type":"linear","travel":{"min":-100,"max":360}},{"name":"Y","type":"linear","travel":{"min":-150,"max":150}},{"name":"Z","type":"linear","travel":{"min":-20,"max":60}},{"name":"nozzle","type":"head"}]}},"controller":{"synced_configuration":{"parts":{"X":{"coordinate":0,"max_normal_speed":1000},"Y":{"coordinate":1,"max_normal_speed":700},"Z":{"coordinate":2,"max_normal_speed":500}}}}}"#;

/// A plate of 40 x 40 x 5 mm that is cut out of a sheet.
fn sheet(load: impl FnOnce(&World) -> LoadMachine, head: camcraft_app::tools::Tool, op: OpParams) -> (World, History) {
    let (world, mut h) = document(load);
    h.execute(&world, AddTool::new(&world, "Head", head).expect("the head"));
    let plate = moved(super::version_places_stock::block(40.0, 40.0, 5.0), Point3::new(0.0, 0.0, 2.5), [0.0, 0.0, 0.0, 1.0]);
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(plate)));
    stock(&world, &mut h, StockShape::Box { dx: 60.0, dy: 60.0, dz: 5.0 }, 0.0);
    h.execute(&world, CreateOperation::new(&world, "Cut", "Head", SrcRef::Entity("plate".into()), op).expect("the cut"));
    (world, h)
}

pub(super) fn waterjet() -> (World, History) {
    let op = WaterjetOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        control_comp: false,
        reversed: false,
        lead: JetLead::Arc,
        lead_in: 3.0,
        lead_out: 2.0,
        open_side: JetSide::Center,
        tabs: None,
        feed: 250.0,
        pierce_time: 1.5,
        abrasive_delay: 0.5,
        use_recipe: false,
        linearize: None,
        picks: Default::default(),
        finish: Default::default(),
        leads: Default::default(),
        rules: Default::default(),
    };
    let load = |w: &World| LoadMachine::new(w, "wj.mch".into(), Some(parse_mch(WATERJET).expect("the machine"))).expect("load");
    sheet(load, camcraft_app::waterjet_tools::waterjet_tool(0.8), OpParams::WaterjetProfile(op))
}

pub(super) fn plasma() -> (World, History) {
    let op = PlasmaOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.0,
        feed: Some(2500.0),
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        picks: Default::default(),
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        chain_overrides: Vec::new(),
        finish: Default::default(),
    };
    let load = |w: &World| LoadMachine::builtin(w, "Tormach 1300PL").expect("the machine");
    sheet(load, camcraft_app::tools::torch_tool(1.5), OpParams::PlasmaProfile(op))
}

/// A round plate of 40 x 5 mm with a hole of 6 mm. The punch takes a hole only when it is round enough.
fn washer() -> Mesh {
    const SIDES: usize = 48;
    let at = |k: usize, (r, z): (f64, f64)| {
        let (sin, cos) = (std::f64::consts::TAU * (k % SIDES) as f64 / SIDES as f64).sin_cos();
        Point3::new(r * cos, r * sin, z)
    };
    let section = [(3.0, 0.0), (20.0, 0.0), (20.0, 5.0), (3.0, 5.0), (3.0, 0.0)];
    let strip = |w: &[(f64, f64)], k: usize| {
        let (a, b, c, d) = (at(k, w[0]), at(k + 1, w[0]), at(k + 1, w[1]), at(k, w[1]));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    Mesh::from_facets(section.windows(2).flat_map(|w| (0..SIDES).flat_map(move |k| strip(w, k))).collect())
}

/// A punch of a hole of 6 mm in a round plate, on a table that has a marking head 150 mm beside its torch in X. To
/// mark with it, the torch goes to X-150. While the torch cuts, the marking head hangs over X150.
pub(super) fn punch(head: MarkHead) -> (World, History) {
    let (world, mut h) = document(|w| LoadMachine::builtin(w, "Tormach 1300PL").expect("the machine"));
    let (path, mounted) = camcraft_app::machine::of_setup(&world, Some("Setup1"));
    let mut table = mounted.expect("the machine");
    table.marking_head = Some(camcraft_post::machine::MarkingHead { dx: 150.0, dy: 0.0, on_code: 110, off_code: 111 });
    h.execute(&world, LoadMachine::new(&world, path, Some(table)).expect("the marking head"));
    h.execute(&world, AddTool::new(&world, "Head", camcraft_app::tools::torch_tool(1.5)).expect("the torch"));
    h.execute(&world, ImportModel::from_mesh("plate", washer()));
    stock(&world, &mut h, StockShape::Box { dx: 60.0, dy: 60.0, dz: 5.0 }, 0.0);
    let op = CenterPunchOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(5.0),
        min_diameter: 3.0,
        max_diameter: 12.0,
        dwell: 0.25,
        head,
    };
    h.execute(&world, CreateOperation::new(&world, "Punch", "Head", SrcRef::Entity("plate".into()), OpParams::CenterPunch(op)).expect("the punch"));
    (world, h)
}

pub(super) fn laser() -> (World, History) {
    let op = LaserOp {
        clearance_z: Height::fixed(10.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        control_comp: false,
        reversed: false,
        lead: JetLead::Arc,
        lead_in: 2.0,
        lead_out: 1.0,
        open_side: JetSide::Center,
        tabs: None,
        feed: 1200.0,
        power: 80.0,
        pierce_time: 0.4,
        linearize: None,
        picks: Default::default(),
        finish: Default::default(),
        leads: Default::default(),
        rules: Default::default(),
    };
    let load = |w: &World| LoadMachine::builtin(w, "Grbl laser cutter (template)").expect("the machine");
    let (world, mut h) = sheet(load, camcraft_tools::laser::laser_tool(0.2), OpParams::LaserProfile(op));
    select(&world, &mut h, "Grbl 1.1 Laser");
    (world, h)
}

/// The work turns, so a fixture that no sum over the drawn places reaches comes to the tool.
pub(super) const TURNS: &[Row] = &[
    ("1a: a table at A180, steel under the block", || horizontal(180.0), (0.0, 0.0), (20.0, 20.0), (-220.0, -200.0)),
    ("1a: a table at A-90, steel behind the block", || horizontal(-90.0), (0.0, 210.0), (20.0, 20.0), (-10.0, 10.0)),
    ("1b: a fourth axis at A180", || fourth_axis(180.0), (0.0, 0.0), (10.0, 10.0), (-146.0, -138.0)),
    ("1b: a fourth axis at A-90", || fourth_axis(-90.0), (0.0, 142.0), (10.0, 8.0), (-5.0, 5.0)),
    ("1.2: a lathe, steel at X-", || turned("Lathe", 40.0), (-115.0, 0.0), (10.0, 10.0), (5.0, 15.0)),
    ("1.2: a lathe, steel at Y+", || turned("Lathe", 40.0), (0.0, 115.0), (10.0, 10.0), (5.0, 15.0)),
    ("1.2: a mill-turn, steel at X-", || turned("Mill-turn", 40.0), (-400.0, 0.0), (10.0, 10.0), (5.0, 15.0)),
    ("1.2: a mill-turn, steel at Y+", || turned("Mill-turn", 40.0), (0.0, 400.0), (10.0, 10.0), (5.0, 15.0)),
    ("1.3: a long holder of a lathe", long_holder, (125.0, 0.0), (10.0, 10.0), (70.0, 80.0)),
    ("1.4: a part in the spindle, steel over it", || part_in_spindle("Tormach 770MX"), (0.0, 0.0), (20.0, 20.0), (120.0, 140.0)),
    ("1.4: the same on a mill with a spindle body", || part_in_spindle("VMC 3-axis"), (0.0, 0.0), (20.0, 20.0), (210.0, 230.0)),
    ("1.4: the same, steel far beside it", || part_in_spindle("VMC 3-axis"), (400.0, 0.0), (10.0, 10.0), (-5.0, 5.0)),
];

/// Nothing turns, and the tool or the jet goes further than its path.
pub(super) const STILL: &[Row] = &[
    ("1.5a: the smoothing of the control", || rough(true), (95.15, 0.0), (10.0, 10.0), (200.0, 220.0)),
    ("1.5b: under a waterjet cut", waterjet, (0.0, 0.0), (60.0, 60.0), (-15.0, -1.0)),
    ("1.5b: under a plasma cut", plasma, (0.0, 0.0), (60.0, 60.0), (-15.0, -1.0)),
    ("1.5b: under a laser cut", laser, (0.0, 0.0), (60.0, 60.0), (-15.0, -1.0)),
    ("the torch beside a mark of the marking head", || punch(MarkHead::Marker), (-150.0, 0.0), (10.0, 10.0), (0.0, 15.0)),
    ("the marking head beside a mark of the torch", || punch(MarkHead::Torch), (150.0, 0.0), (10.0, 10.0), (0.0, 15.0)),
];
