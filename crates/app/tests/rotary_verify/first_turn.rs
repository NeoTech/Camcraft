//! #9914: the first rapid of a rotary operation turns the tool from A0 B0 to
//! the first pose while Z goes down. With a first pose near B180 the tool
//! goes through the bar. The path has no record of that turn, so the program
//! posted with no finding.
//!
//! Provenance: our own fixtures, the jobs of issue #9914.

use super::*;
use camcraft_app::commands::{CreateSetup, SelectPost, SetSetupWcsFromPivot};
use camcraft_app::schema::PostRef;
use serde_json::{json, Value};

/// The built-in tilt head's file with B outside A, the travel of A `a` each
/// way and of B 720 degrees. `rapids`: the rates of Z (mm/min) and of the
/// rotaries (deg/min).
pub(super) fn b_outside(a_travel: f64, rapids: Option<[f64; 2]>) -> String {
    let mut m: Value = serde_json::from_str(include_str!("../../../../assets/machines/tilthead.mch")).expect("mch");
    let column = &mut m["kinematics"]["default"]["parts"][0]["parts"][1]["parts"];
    let mut a = column[0].clone();
    let mut b = a["parts"][0].clone();
    a["parts"] = b["parts"].take();
    a["travel"] = json!({ "min": -a_travel, "max": a_travel });
    b["travel"] = json!({ "min": -720.0, "max": 720.0 });
    b["parts"] = json!([a]);
    *column = json!([b]);
    m["general"]["model"] = json!("B OUTSIDE A");
    if let Some([z, turn]) = rapids {
        let rates = &mut m["controller"]["synced_configuration"]["parts"];
        for (letter, rate) in [("Z", z), ("A", turn), ("B", turn)] {
            rates[letter]["max_rapid_speed"] = json!(rate);
        }
    }
    m.to_string()
}

pub(super) fn round_bar(r: f64, half: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * (j % 64) as f64 / 64.0;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for j in 0..64 {
        let (a, b, c, d) = (v(j, -half), v(j + 1, -half), v(j, half), v(j + 1, half));
        f.extend([Triangle::new(a, b, d), Triangle::new(a, d, c)]);
        f.extend([Triangle::new(Point3::new(-half, 0.0, 0.0), b, a), Triangle::new(Point3::new(half, 0.0, 0.0), c, d)]);
    }
    f
}

/// A mounted machine: its file, its post, and whether its table turns.
pub(super) struct Mount<'a>(pub(super) String, pub(super) &'a str, pub(super) bool);

fn tilting(rapids: Option<[f64; 2]>) -> Mount<'static> {
    Mount(b_outside(720.0, rapids), "Fanuc", false)
}

fn horizontal() -> Mount<'static> {
    Mount(posting::builtin_machine_text("Horizontal 5-axis A/B (G550-style, MMS2)").expect("shipped").to_owned(), "Fanuc", true)
}

pub(super) fn mount(world: &World, h: &mut History, m: &Mount<'_>) {
    let file = tempfile::Builder::new().suffix(".mch").tempfile().expect("temp file");
    std::fs::write(file.path(), &m.0).expect("write mch");
    h.execute(world, LoadMachine::from_file(world, file.path()).expect("mount"));
    h.execute(world, SelectPost::new(world, PostRef::Named(m.1.into())).expect("post"));
    h.execute(world, SetWcsOrigin::new(world, Location { pos: Point3::ZERO, rot: IDENTITY_Q }).expect("G54"));
}

/// A round bar of radius `r` along X with a stock 0.2 mm over it, the ball
/// of the suite, and `ops` generated on `m`.
pub(super) fn job(r: f64, m: &Mount<'_>, late: bool, ops: &[(&str, OpParams)]) -> World {
    let world = new_world();
    let mut h = History::default();
    if !late {
        mount(&world, &mut h, m);
    }
    if m.2 {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    }
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BALL", tool).expect("tool"));
    let lying = Location { pos: Point3::new(-16.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * r + 0.4, height: 32.0 }, lying).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(round_bar(r, 16.0))));
    for (name, params) in ops {
        h.execute(&world, CreateOperation::new(&world, name, "BALL", SrcRef::Entity("bar".into()), params.clone()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    if late {
        mount(&world, &mut h, m);
    }
    world
}

/// A contour round the bar of radius `r`, its clearance at radius `clear`.
pub(super) fn contour(r: f64, clear: f64) -> OpParams {
    let mut op = params(Kind::Contour, clear);
    let OpParams::RotaryContour { top_z, bottom_z, stated_axis, .. } = &mut op else { unreachable!("the contour params") };
    (*top_z, *bottom_z) = (Height::fixed(r), Height::fixed(-r));
    *stated_axis = Some([1.0, 0.0, 0.0]);
    op
}

/// Passes along the bar of radius 7.5, down to Z1.
pub(super) fn parallel() -> OpParams {
    let mut op = params(Kind::Parallel, 17.5);
    let OpParams::RotaryParallel { top_z, max_tilt_deg, stated_axis, .. } = &mut op else { unreachable!("the parallel params") };
    (*top_z, *max_tilt_deg) = (Height::fixed(7.5), 180.0);
    *stated_axis = Some([1.0, 0.0, 0.0]);
    op
}

/// The findings of this law, by their kind.
pub(super) fn first_turns(world: &World) -> Vec<String> {
    let report = posting::verification_report(world);
    let kinds = report.kind_names();
    let ours = report.problems.iter().zip(kinds).filter(|(p, k)| *k == Some("rotary_turn") && p.contains(": move 1: "));
    ours.map(|(p, _)| p.clone()).collect()
}

/// The one finding names the start, the turn and the part, and nothing posts.
fn held(world: &World, tag: &str, start: &str, turn: &str) {
    let found = first_turns(world);
    let [why] = found.as_slice() else { panic!("{tag}: one finding: {found:?}, {:?}", posting::verification_report(world).problems) };
    assert!(why.starts_with("OP: move 1: ") && why.contains(start) && why.contains(turn) && why.contains("through the part"), "{tag}: {why}");
    blocks(world, tag);
}

#[test]
fn a_first_pose_under_the_bar_holds_the_post() {
    for r in [5.0, 7.5, 9.4] {
        let world = job(r, &tilting(None), false, &[("OP", contour(r, r + 10.0))]);
        assert_eq!(status(&world), OpStatus::Ok);
        assert!(blocking(&cache(&world)).is_empty(), "the path itself is clean");
        held(&world, "ft-b180", &format!("Z{:.3} with the tool at A0 B0", r + 10.0), " B180, ");
    }
}

/// No height cures a turn over the bar to its other side, so none is named.
/// A pose is named in the words of the program: the table of the Horizontal
/// turns against the tool. A head whose A stops at 30 gets one inside that.
#[test]
fn the_way_out_that_is_named_can_be_done() {
    let short = Mount(b_outside(30.0, None), "Fanuc", false);
    let jobs = [
        (7.5, tilting(None), "but a first pose at A-35 B180 is, and this operation has no setting for it: cut this side in a second setup"),
        (60.0, horizontal(), "but a first pose at A85 B0 is"),
        (7.5, short, "but a first pose at A-30 B0 is"),
    ];
    for (r, m, way_out) in jobs {
        let found = first_turns(&job(r, &m, false, &[("OP", contour(r, r + 10.0))]));
        assert!(matches!(found.as_slice(), [w] if w.contains("no clearance height is clear on that turn") && w.contains(way_out)), "{found:?}");
    }
}

/// Other findings hold this job too (#9853), so it is read by its kind.
#[test]
fn a_table_that_turns_is_read_too() {
    let world = job(103.9, &horizontal(), false, &[("OP", contour(103.9, 113.9))]);
    held(&world, "ft-horizontal", "Z113.900 with the tool at A0 B0", "turns the rotaries to A0 B180");
}

#[test]
fn a_machine_that_is_mounted_after_the_path_is_judged() {
    let world = job(7.5, &tilting(None), true, &[("OP", contour(7.5, 17.5))]);
    assert_eq!(status(&world), OpStatus::Ok, "the mount leaves the path fresh");
    held(&world, "ft-late", "X7.500 Y0.000 Z17.500", " B180, ");
}

/// Haas and Tormach turn the rotaries at the safe Z, before the first
/// traverse. The text of the Fanuc post for the same document is held.
#[test]
fn a_post_that_turns_first_has_no_finding_and_a_given_script_has() {
    let ops = [("OP", contour(7.5, 17.5))];
    for post in ["Haas", "Tormach PathPilot"] {
        let world = job(7.5, &Mount(b_outside(720.0, None), post, false), false, &ops);
        assert_eq!(first_turns(&world), Vec::<String>::new(), "{post}");
        let path = tmp_nc("ft-given");
        let fanuc = posting::builtin_post_text("Fanuc").expect("script");
        let why = posting::post_script(&world, &path, fanuc).expect_err("the given script writes the turn");
        assert!(why.contains("with the tool at A0 B0") && !path.exists(), "{post}: {why}");
    }
    let world = job(7.5, &Mount(b_outside(720.0, None), "Doosan DNM", false), false, &ops);
    held(&world, "ft-doosan", "X7.500 Y0.000 Z17.500", " B180, ");
}

/// Each section starts at A0 B0 (`uprightAfterTilt`), so the second one
/// turns through the bar too, although the first one ended under it.
#[test]
fn a_second_operation_turns_from_a0_b0_again() {
    let ops = [("OP", contour(7.5, 17.5)), ("OP2", contour(7.5, 18.5))];
    let found = first_turns(&job(7.5, &tilting(None), false, &ops));
    let [a, b] = found.as_slice() else { panic!("one finding for each operation: {found:?}") };
    assert!(a.starts_with("OP: move 1: ") && b.starts_with("OP2: move 1: ") && b.contains("Z18.500 with the tool at A0 B0"), "{found:?}");
}

/// Passes that open on the near side post, at each rate of the machine.
#[test]
fn a_first_pose_on_the_near_side_posts() {
    for rapids in [None, Some([60000.0, 100.0]), Some([100.0, 60000.0])] {
        let world = job(7.5, &tilting(rapids), false, &[("OP", parallel())]);
        assert_eq!(posting::verification_report(&world).problems, Vec::<String>::new());
        let path = tmp_nc("ft-near");
        let program = posting::post_setup(&world, &path).expect("posts").program;
        let _ = std::fs::remove_file(&path);
        assert!(program.contains("G43.4") && program.contains(" A44.175"), "{program:.900}");
    }
}

fn box_contour(mch: &str, (w, h, len): (f64, f64, f64), clear: f64, x: f64, a_deg: f64, with_pivot: bool) -> World {
    use camcraft_app::stock::stock_mesh;
    let (world, mut hist) = (new_world(), History::default());
    hist.execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::ZERO, rot: IDENTITY_Q }).expect("G54"));
    let file = tempfile::Builder::new().suffix(".mch").tempfile().expect("temp file");
    std::fs::write(file.path(), mch).expect("write mch");
    hist.execute(&world, LoadMachine::from_file(&world, file.path()).expect("mount"));
    if with_pivot {
        hist.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        hist.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    }
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let tool = camcraft_app::tools::Tool { flute_len: 10.0, shank_len: 90.0, holder_d: 63.0, holder_len: 60.0, ..ball };
    hist.execute(&world, AddTool::new(&world, "BALL", tool).expect("tool"));
    let shape = StockShape::Box { dx: len, dy: w, dz: h };
    let low = |p: Point3| Point3::new(p.x, p.y, p.z - h / 2.0);
    let part = stock_mesh(&shape).expect("a box").iter().map(|t| Triangle::new(low(t.a), low(t.b), low(t.c))).collect();
    hist.execute(&world, SetStock::new(&world, shape, Location { pos: low(Point3::ZERO), rot: IDENTITY_Q }).expect("stock"));
    hist.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(part)));
    hist.execute(&world, CreateOperation::new(&world, "OP", "BALL", SrcRef::Entity("bar".into()), contour(50.0, clear)).expect("create"));
    hist.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let (s, c) = a_deg.to_radians().sin_cos();
    let r = (w / 2.0).hypot(h / 2.0) + 10.0;
    let to = Point3::new(x, -r * s, -r * c);
    let mut cached = cache(&world);
    let first = &mut cached.path.moves[0];
    (first.from, first.to, first.axis) = (to, to, Some([0.0, -s, -c]));
    model::find_by_name(&world, "OP").expect("op").entity_view(&world).set(cached);
    world
}

fn horizontal_10282(rollover: Option<bool>) -> String {
    let text = posting::builtin_machine_text("Horizontal 5-axis A/B (G550-style, MMS2)").expect("shipped");
    let mut m: Value = serde_json::from_str(text).expect("mch");
    let a = m.pointer_mut("/kinematics/default/parts/0/parts/0").expect("A table");
    assert_eq!(a["name"], "A");
    a["travel"] = json!({ "min": -400.0, "max": 400.0 });
    let b = m.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0").expect("B table");
    assert_eq!(b["name"], "B");
    match rollover {
        Some(v) => b["rollover"] = json!(v),
        None => {
            b.as_object_mut().expect("b object").remove("rollover");
        }
    }
    let rates = &mut m["controller"]["synced_configuration"]["parts"];
    for (letter, rate) in [("Z", 10000.0), ("A", 1800.0), ("B", 10800.0)] {
        rates[letter]["max_rapid_speed"] = json!(rate);
    }
    m.to_string()
}

fn tilthead_10282(z: f64, a: f64, b: f64) -> String {
    let mut m: Value = serde_json::from_str(&b_outside(720.0, None)).expect("mch");
    let rates = &mut m["controller"]["synced_configuration"]["parts"];
    for (letter, rate) in [("Z", z), ("A", a), ("B", b)] {
        rates[letter]["max_rapid_speed"] = json!(rate);
    }
    m.to_string()
}

#[test]
fn a_wrapping_table_with_all_rates_stated_refuses_a_strike_on_the_other_way() {
    let world = box_contour(&horizontal_10282(None), (80.0, 60.0, 100.0), 72.0, 53.0, 30.0, true);
    let found = first_turns(&world);
    assert!(
        matches!(found.as_slice(), [w] if w.contains("other way round of table B") && w.contains("rollover false")),
        "{found:?}"
    );
    blocks(&world, "ft-10282-other-way");

    let clear = box_contour(&horizontal_10282(Some(false)), (80.0, 60.0, 100.0), 72.0, 53.0, 30.0, true);
    let mut cached = cache(&clear);
    cached.path.moves.truncate(1);
    let cut_to = Point3::new(54.0, cached.path.moves[0].to.y, cached.path.moves[0].to.z);
    let mut cut = camcraft_app::cl::Move::new(MoveKind::Feed, cached.path.moves[0].to, cut_to, Some(500.0));
    cut.axis = cached.path.moves[0].axis;
    cached.path.moves.push(cut);
    model::find_by_name(&clear, "OP").expect("op").entity_view(&clear).set(cached);
    assert_eq!(first_turns(&clear), Vec::<String>::new());
    let path = tmp_nc("ft-10282-rollover-false");
    let nc = posting::post_setup(&clear, &path).expect("posts").program;
    let _ = std::fs::remove_file(&path);
    assert!(nc.contains("A-30.") && nc.contains("B180."), "{nc:.900}");
}

#[test]
fn the_spindle_housing_on_the_first_turn_against_the_work_holds_the_post() {
    let world = box_contour(&tilthead_10282(3000.0, 500.0, 20000.0), (20.0, 100.0, 400.0), 60.99, -203.0, 45.0, false);
    let found = first_turns(&world);
    assert!(
        matches!(found.as_slice(), [w] if w.contains("spindle housing") && w.contains("through the ")),
        "{found:?}"
    );
    blocks(&world, "ft-10282-housing");

    let clear = box_contour(&tilthead_10282(10000.0, 1800.0, 10800.0), (20.0, 100.0, 400.0), 60.99, -203.0, 45.0, false);
    assert_eq!(first_turns(&clear), Vec::<String>::new());
    let path = tmp_nc("ft-10282-housing-clear");
    let nc = posting::post_setup(&clear, &path).expect("posts").program;
    let _ = std::fs::remove_file(&path);
    assert!(nc.contains("A45.") && nc.contains("B180."), "{nc:.900}");
}
