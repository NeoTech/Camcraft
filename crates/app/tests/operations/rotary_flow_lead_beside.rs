//! #8079 round 7: a tangent arc or line lead of Rotary Flow or Rotary
//! Guided is written only where the post gate's own workholding law finds
//! its moves clear; else the pass keeps lead-off's plunge or lift.
//!
//! The law: wherever lead-off is clear of the workholding and posts, so
//! does every tangent program. Each case below stands steel where
//! lead-off clears it and a lead nobody judged strikes it (rounds 3 to 6
//! read windows past the part's ends and missed the first three):
//!
//! - a turning chuck on a spigot that is part of the model, and a fixed
//!   block over the model's length, both inside the part's ends;
//! - a fixed block beside the pass, off to its side;
//! - a block in reach of the spindle housing only;
//! - the tool leaned or shifted, on the 4-axis table and on a 5-axis head;
//! - Rotary Guided's leads past a free end, with a shift too.
//!
//! And where no lead can strike, none is held: the table under the axis,
//! a fixture whose box is struck but whose mesh is clear. On an A-C
//! trunnion fixed steel is judged along the whole program, so every
//! tangent lead there is held; on a mill-turn, every lead C cannot hold.
//!
//! Provenance: our own fixtures over our own commands and machine files.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetFixtureFixed, SetStock, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle, quat_from_axis_angle};
use camcraft_app::cl::Move;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, posting};

use crate::common::rotary_bar::{Kind, band_picks, laid_at, params};
use crate::common::twisted_bar::{self, HALF_L, corner_picks, hand_change};

const ARC: RotaryLead = RotaryLead::TangentArc { radius: 1.0 };
const ARC3: RotaryLead = RotaryLead::TangentArc { radius: 3.0 };
const LINE: RotaryLead = RotaryLead::TangentLine { length: 1.0 };
const LINE6: RotaryLead = RotaryLead::TangentLine { length: 6.0 };
const MICROARC: &str = "Tormach 770MX + microARC 4";
const MILLTURN: &str = "Mill-turn";
const TRUNNION: &str = "AC trunnion 5-axis (Mach4, example)";

/// A box of steel: its corners, and whether it stands still (else it is
/// a chuck's jaws, which turn with the bar).
type Steel = ([f64; 3], [f64; 3], bool);

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    kind: Kind,
    /// The stubs' length past the twisted bar's ends, mm; negative: the
    /// round bar's neck band.
    stub: f64,
    /// Empty: no machine, and the axis fitted to the part, not stated.
    machine: &'static str,
    /// The machine states its spindle body, 80 x 60 mm.
    body: bool,
    lean: (f64, f64),
    shift: f64,
    /// The stated X axis' own Y.
    tip: f64,
    steel: &'static [Steel],
}

const FLOW: Case = Case { name: "", kind: Kind::Flow, stub: 40.0, machine: MICROARC, body: false, lean: (0.0, 0.0), shift: 0.0, tip: 0.0, steel: &[] };

/// The twisted bar about X, or Z (`axis` 2), with a closed 24-sided R 3
/// stub past each end.
fn stubbed(axis: usize, stub: f64) -> Vec<Triangle> {
    let mut f = twisted_bar::bar(axis, hand_change);
    let on = |x: f64, y: f64, z: f64| if axis == 0 { Point3::new(x, y, z) } else { Point3::new(y, z, x) };
    if stub <= 0.0 {
        return f;
    }
    let at = |x: f64, k: usize| {
        let (s, c) = (std::f64::consts::TAU * (k % 24) as f64 / 24.0).sin_cos();
        on(x, 3.0 * c, 3.0 * s)
    };
    for (a, b) in [(-HALF_L - stub, -HALF_L), (HALF_L, HALF_L + stub)] {
        for k in 0..24 {
            f.push(Triangle::new(at(a, k), at(a, k + 1), at(b, k + 1)));
            f.push(Triangle::new(at(a, k), at(b, k + 1), at(b, k)));
            f.push(Triangle::new(on(a, 0.0, 0.0), at(a, k + 1), at(a, k)));
            f.push(Triangle::new(on(b, 0.0, 0.0), at(b, k), at(b, k + 1)));
        }
    }
    f
}

fn cube(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let c = |i: u8| Point3::new(if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] });
    let q = |a: u8, b: u8, cc: u8, d: u8| [Triangle::new(c(a), c(b), c(cc)), Triangle::new(c(a), c(cc), c(d))];
    [q(0, 2, 3, 1), q(4, 5, 7, 6), q(0, 1, 5, 4), q(2, 6, 7, 3), q(0, 4, 6, 2), q(1, 3, 7, 5)].concat()
}

/// The jaws of a chuck round the bar: the box `lo..hi` about X, bored
/// square past the stock's R 6.2, so no steel stands in the work (#9034).
fn jaws(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    const BORE: f64 = 6.3;
    let (a, b) = (BORE - 0.05, BORE);
    [
        cube([lo[0], lo[1], b], hi),
        cube(lo, [hi[0], hi[1], -b]),
        cube([lo[0], b, -a], [hi[0], hi[1], a]),
        cube([lo[0], lo[1], -a], [hi[0], -b, a]),
    ]
    .concat()
}

/// What one program came to.
struct Got {
    moves: Vec<Move>,
    notes: Vec<String>,
    /// The fixture problems the post gate reads.
    struck: usize,
    posted: Result<(), String>,
}

impl Got {
    fn held(&self) -> usize {
        self.notes.iter().filter(|n| n.contains("is not written") && n.contains("by the post gate's own check")).count()
    }

    /// The lead-ins and lead-outs written.
    fn written(&self) -> usize {
        let n = self.notes.iter().find(|n| n.contains("lead-ins and")).unwrap_or_else(|| panic!("no count: {:#?}", self.notes));
        n.rsplit(" - ").next().unwrap().split_whitespace().filter_map(|w| w.parse::<usize>().ok()).sum()
    }
}

/// `one`: every box of the case in one fixture (one closed mesh of
/// separate bodies), else each its own.
fn run(c: &Case, lead: RotaryLead, one: bool) -> Got {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    if !c.machine.is_empty() {
        let text = posting::builtin_machine_text(c.machine).expect("the shipped machine");
        let stated = if c.body { text.replacen("\"rigid_tapping\": true", "\"rigid_tapping\": true, \"body_diameter\": 3.1496, \"body_length\": 2.3622", 1) } else { text.to_owned() };
        assert_eq!(c.body, stated != text, "the spindle body is stated");
        // The Grbl template's A stops at half a turn; the bar needs a whole one.
        let stated = stated.replace(r#""min": -180.0, "max": 180.0"#, r#""min": -360.0, "max": 360.0"#);
        let m = camcraft_app::machine::parse_mch(&stated).expect("the machine parses");
        h.execute(&world, LoadMachine::new(&world, "beside-8079.mch".into(), Some(m)).expect("machine"));
    }
    let long = HALF_L + c.stub.max(0.0);
    let axis = if c.machine == MILLTURN { 2 } else { 0 };
    let loc = if axis == 0 { Location { pos: Point3::new(-long, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) } } else { Location { pos: Point3::new(0.0, 0.0, -long), ..Location::default() } };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 12.4, height: 2.0 * long }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(if c.stub < 0.0 { laid_at(72) } else { stubbed(axis, c.stub) })));
    let picks = |k| corner_picks(&world, axis, hand_change, k);
    let src = match c.kind {
        _ if c.stub < 0.0 => band_picks(&world),
        Kind::Flow => SrcRef::Selection([picks(0), picks(1)].concat()),
        _ => SrcRef::Selection(picks(0)),
    };
    let mut p = params(c.kind);
    if let OpParams::RotaryFlow { pass_lead, clearance_z, retract_z, lead_deg, lag_deg, lateral_shift, stated_axis, .. }
    | OpParams::RotaryGuided { pass_lead, clearance_z, retract_z, lead_deg, lag_deg, lateral_shift, stated_axis, .. } = &mut p
    {
        (*pass_lead, *clearance_z, *retract_z) = (lead, Height::fixed(130.0), Some(Height::fixed(15.0)));
        (*lead_deg, *lag_deg, *lateral_shift, *stated_axis) = (c.lean.0, c.lean.1, c.shift, (!c.machine.is_empty()).then_some(if axis == 0 { [1.0, c.tip, 0.0] } else { [0.0, 0.0, 1.0] }));
    }
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", src, p).unwrap_or_else(|e| panic!("{}: {e}", c.name)));
    if axis == 0 && !c.machine.is_empty() && c.machine != TRUNNION {
        twisted_bar::state_pivot(&world);
    }
    if c.machine == MICROARC {
        h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    }
    let mut fixtures: Vec<(Vec<Triangle>, bool)> = c.steel.iter().map(|&(lo, hi, fixed)| (if fixed { cube(lo, hi) } else { jaws(lo, hi) }, fixed)).collect();
    if one {
        let fixed = fixtures.iter().all(|f| f.1);
        fixtures = vec![(fixtures.into_iter().flat_map(|f| f.0).collect(), fixed)];
    }
    for (i, (mesh, fixed)) in fixtures.into_iter().enumerate() {
        let name = format!("steel{i}");
        h.execute(&world, ImportModel::from_mesh(&name, Mesh::from_facets(mesh)));
        h.execute(&world, TagFixture::new(&world, &name, None).expect("tag the steel"));
        if fixed {
            h.execute(&world, SetFixtureFixed::new(&world, &name, true).expect("it stands still"));
        }
    }
    h.execute(&world, GenerateOperation::new(&world, "OP").unwrap_or_else(|e| panic!("{} {lead:?}: {e}", c.name)));
    let e = model::find_by_name(&world, "OP").expect("op");
    let path = model::toolpath_of(&world, &e).unwrap_or_else(|| panic!("{} {lead:?}: generated", c.name)).path;
    let struck = posting::verification_report(&world).problems.iter().map(ToString::to_string).filter(|p| p.contains("fixture")).count();
    let out = std::env::temp_dir().join(format!("camcraft_beside_8079_{}_{:?}.nc", std::process::id(), std::thread::current().id()));
    let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    Got { moves: path.moves.clone(), notes: path.notes.clone(), struck, posted }
}

/// Lead-off clears the case's steel and posts; each of `leads` holds a
/// lead by name and posts too, with nothing struck.
fn held_and_posted(c: &Case, leads: &[RotaryLead]) {
    let off = run(c, RotaryLead::None, false);
    assert_eq!(off.struck, 0, "{}: lead-off is clear", c.name);
    off.posted.unwrap_or_else(|e| panic!("{}: lead-off posts: {e}", c.name));
    for &lead in leads {
        let on = run(c, lead, false);
        assert_eq!(on.struck, 0, "{} {lead:?}: no lead strikes: {:#?}", c.name, on.notes);
        on.posted.as_ref().unwrap_or_else(|e| panic!("{} {lead:?}: the op posts where lead-off does: {e}", c.name));
        assert!(on.held() > 0, "{} {lead:?}: the leads that would strike are held by name: {:#?}", c.name, on.notes);
        let said = format!("{} {} lead(s) held, as they would strike the workholding", on.held(), lead.name());
        assert!(on.notes.iter().any(|n| n.contains(&said)), "{} {lead:?}: {said}: {:#?}", c.name, on.notes);
    }
}

#[test]
fn steel_inside_the_model_s_length_or_beside_the_pass_holds_a_flow_lead_and_the_op_posts() {
    for c in [
        Case { name: "a chuck on a spigot of the model", steel: &[([-116.0, -14.0, -14.0], [-19.5, 14.0, 14.0], false)], ..FLOW },
        Case { name: "a fixed block over the model's length", steel: &[([-50.0, -200.0, 60.0], [-38.5, 200.0, 105.0], true)], ..FLOW },
    ] {
        held_and_posted(&c, &[ARC, ARC3, LINE, LINE6]);
    }
    let side = Case { name: "a fixed block beside the pass", stub: -1.0, steel: &[([-300.0, 23.0, 50.0], [300.0, 200.0, 105.0], true)], ..FLOW };
    held_and_posted(&side, &[ARC, ARC3, LINE6]);
}

#[test]
fn a_block_in_reach_of_the_spindle_housing_alone_holds_a_flow_lead() {
    let c = Case { name: "a block at the housing", stub: 10.0, body: true, steel: &[([-300.0, -200.0, 60.0], [-57.0, 200.0, 105.0], true)], ..FLOW };
    held_and_posted(&c, &[ARC3, LINE6]);
    let bare = run(&Case { body: false, ..c }, LINE6, false);
    assert_eq!((bare.held(), bare.struck), (0, 0), "no housing stated: {:#?}", bare.notes);
}

/// The lean about the 4-axis table's own rotary, and about a two-rotary
/// machine's stated axis (where the block stands still and is read in the
/// machine frame too), and the lateral shift.
#[test]
fn a_leaned_or_shifted_flow_lead_beside_steel_is_read_at_its_own_pose() {
    let beside = &[([-300.0, 24.0, 50.0], [300.0, 200.0, 105.0], true)];
    let leaned = Case { name: "leaned about the table's rotary", stub: -1.0, lean: (10.0, 0.0), steel: beside, ..FLOW };
    held_and_posted(&leaned, &[LINE6]);
    let spigot: &[Steel] = &[([-136.0, -14.0, -14.0], [-20.5, 14.0, 14.0], false)];
    let head = Case { name: "leaned on a 5-axis head, a chuck", machine: "Tilt-head 5-axis", stub: 60.0, lean: (10.0, 0.0), steel: spigot, ..FLOW };
    held_and_posted(&head, &[LINE6]);
    let block: &[Steel] = &[([-400.0, -200.0, 60.0], [-91.0, 200.0, 105.0], true)];
    held_and_posted(&Case { name: "leaned on a 5-axis head, a fixed block", stub: 10.0, steel: block, ..head }, &[LINE6]);
    let shifted = Case { name: "shifted", stub: 40.0, shift: 1.0, steel: &[([-116.0, -14.0, -14.0], [-19.5, 14.0, 14.0], false)], ..FLOW };
    held_and_posted(&shifted, &[LINE6]);
}

#[test]
fn a_guided_lead_past_a_free_end_or_beside_a_block_is_held_and_the_op_posts() {
    let guided = Case { kind: Kind::Guided, stub: 0.0, ..FLOW };
    let chuck: &[Steel] = &[([-60.0, -14.0, -14.0], [-19.5, 14.0, 14.0], false)];
    held_and_posted(&Case { name: "a chuck past the end", steel: chuck, ..guided }, &[ARC, LINE]);
    held_and_posted(&Case { name: "a chuck past the end, shifted", shift: 1.0, steel: chuck, ..guided }, &[LINE]);
}

/// Steel no lead can strike holds none: the program is the one without it.
#[test]
fn steel_the_post_gate_finds_clear_holds_no_lead() {
    let under: &[Steel] = &[([-300.0, -300.0, -300.0], [300.0, 300.0, -28.0], true)];
    for (kind, stub) in [(Kind::Flow, 10.0), (Kind::Guided, 0.0)] {
        let c = Case { name: "a table 28 mm under the axis", kind, stub, steel: under, ..FLOW };
        let (with, without) = (run(&c, ARC, false), run(&Case { steel: &[], ..c }, ARC, false));
        assert_eq!((with.held(), with.struck), (0, 0), "{kind:?}: {:#?}", with.notes);
        assert!(with.written() > 0 && with.moves == without.moves, "{kind:?}: {:#?}", with.notes);
        with.posted.unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        // The shipped Grbl template's own table, at its Z travel.
        let grbl = run(&Case { name: "Grbl's own table", machine: "Grbl 4-axis", steel: &[], ..c }, ARC, false);
        assert_eq!((grbl.held(), grbl.struck), (0, 0), "{kind:?}: {:#?}", grbl.notes);
        assert!(grbl.written() > 0, "{kind:?}: {:#?}", grbl.notes);
    }
    // An axis a hair off X (a fit's rounding) puts one lead's turn on the
    // pose law's seam under the axis (#8085): read as this A table posts it,
    // the short way, it is clear of the steel as every other.
    let low: &[Steel] = &[([-300.0, -300.0, -300.0], [300.0, 300.0, -60.0], true)];
    let hair = run(&Case { name: "an axis a hair off X", kind: Kind::Guided, stub: 0.0, tip: 1e-12, steel: low, ..FLOW }, ARC, false);
    assert_eq!((hair.held(), hair.struck, hair.written()), (0, 0, 52), "{:#?}", hair.notes);
    // A fitted axis (the round bar's own) is one the gate turns fixed
    // steel about too: read as turning, the table would strike each lead.
    let fit = Case { name: "a fitted axis", stub: -1.0, machine: "", steel: low, ..FLOW };
    assert_eq!(run(&fit, RotaryLead::None, false).struck, 0, "lead-off is clear");
    let fitted = run(&fit, ARC, false);
    assert_eq!((fitted.held(), fitted.struck), (0, 0), "{:#?}", fitted.notes);
    assert!(fitted.written() > 0, "{:#?}", fitted.notes);
    // Two clamps one fixture, their box over the bar, their meshes clear.
    let pair: &[Steel] = &[([-300.0, -400.0, -10.0], [300.0, -300.0, 105.0], true), ([-300.0, 300.0, -10.0], [300.0, 400.0, 105.0], true)];
    for (kind, stub) in [(Kind::Flow, 10.0), (Kind::Guided, 0.0)] {
        let c = Case { name: "two clamps, one fixture", kind, stub, steel: pair, ..FLOW };
        let with = run(&c, ARC, true);
        // Guided's own links meet the clamps with the lead off too.
        assert_eq!((with.held(), with.struck), (0, run(&c, RotaryLead::None, true).struck), "{kind:?}: {:#?}", with.notes);
        assert!(with.moves == run(&Case { steel: &[], ..c }, ARC, false).moves, "{kind:?}: the meshes acquit every lead");
    }
}

/// The post gate grows its boxes by the smoothing deviation the control
/// may take (#5773). These kinds ask for none, so a lead is read on the
/// bare boxes; a kind that starts to ask must hand its deviation on.
#[test]
fn the_kinds_with_tangent_leads_ask_for_no_smoothing_deviation() {
    for kind in [Kind::Flow, Kind::Guided] {
        assert!(camcraft_app::smoothing::of(&params(kind)).is_none(), "{kind:?}");
    }
}

/// On a mill-turn's spindle C the tool stays on its radial, which a lead
/// along the twisted bar's helical passes leaves: the C stamp would refuse
/// the whole op, so no such lead is written, with no workholding too.
#[test]
fn a_lead_the_spindle_s_c_cannot_hold_leaves_lead_off_s_program_not_a_refused_op() {
    for (kind, stub) in [(Kind::Flow, 10.0), (Kind::Guided, 0.0)] {
        let c = Case { name: "mill-turn", kind, stub, machine: MILLTURN, ..FLOW };
        let (off, on) = (run(&c, RotaryLead::None, false), run(&c, ARC, false));
        assert!(on.moves == off.moves, "{kind:?}: {:#?}", on.notes);
        assert!(on.notes.iter().any(|n| n.contains("is not written: the spindle's C cannot hold it")), "{kind:?}: {:#?}", on.notes);
    }
}

/// On an A-C trunnion the gate judges fixed steel along the whole
/// program: no tangent lead is proved clear, and the program is lead-off's.
#[test]
fn fixed_steel_on_a_trunnion_holds_every_tangent_lead() {
    for (kind, stub) in [(Kind::Flow, 10.0), (Kind::Guided, 0.0)] {
        let c = Case { name: "trunnion", kind, stub, machine: TRUNNION, steel: &[([-400.0, -400.0, -500.0], [-390.0, -390.0, -490.0], true)], ..FLOW };
        let (off, on) = (run(&c, RotaryLead::None, false), run(&c, ARC, false));
        assert!(on.moves == off.moves, "{kind:?}: {:#?}", on.notes);
        assert!(on.notes.iter().any(|n| n.contains("is not written") && n.contains("stacked rotaries")), "{kind:?}: {:#?}", on.notes);
        assert_eq!((on.struck, on.posted.is_ok()), (off.struck, off.posted.is_ok()), "{kind:?}");
    }
}
