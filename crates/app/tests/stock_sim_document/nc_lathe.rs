//! Provenance: CamCraft's two lathe posts, the tool orientation table and synthetic meridian cuts (#2226).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, History, LoadMachine, SetStock, SetWcsOrigin};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::{AxisDirection, AxisLimits, Machine};
use camcraft_app::nc_sim::{play_seed, simulate_nc_text, NcFindingKind, NcSimError, NcSimOptions};
use camcraft_app::schema::Location;
use camcraft_app::stock::{stock_mesh, StockShape};
use camcraft_app::stock_play::{FieldPlay, PlayInputs};
use camcraft_app::stock_sim::FIELD_VERDICT_EPS;
use camcraft_app::stock_view::{FieldView, DEFAULT_TEXELS};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_gcode::{parse_with, Dialect, ParseOptions, ReferencePositions};
use camcraft_sim::fixture::FixtureBox;

#[path = "nc_lathe/golden.rs"]
mod golden;

const QUADRANTS: [(f64, f64); 4] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
const TURN: &str = "TN-1600-0R8";
const MILL: &str = "EM-0400-2FL";

fn lathe_machine() -> Machine {
    let axis = |name: &str, travel| AxisLimits {
        name: name.into(), travel: Some(travel), feed: Some(5000.0), rapid: Some(15000.0),
        ..Default::default()
    };
    Machine {
        model: "Test 2-axis Lathe".into(), kind: Some("lathe".into()),
        spindle_min: Some(25.0), spindle_max: Some(6000.0),
        axes: vec![axis("X", (-5.0, 320.0)), axis("Z", (-615.0, 615.0))],
        ..Default::default()
    }
}

fn bar_world(diameter: f64, height: f64, names: &[&str], machine: Machine) -> World {
    bar_world_at(diameter, height, names, machine, Location::default())
}

fn bar_world_at(diameter: f64, height: f64, names: &[&str], machine: Machine, location: Location) -> World {
    let world = new_world();
    let mut h = History::default();
    let shape = StockShape::Cylinder { diameter, height };
    h.execute(&world, SetStock::new(&world, shape, location).expect("cylinder stock"));
    for &name in names {
        // cone-thread.nc uses a 1.2 mm crest on the same 60 degree V as the catalog insert.
        let key = if name == "TD-1200-60" { "TD-0866-60" } else { name };
        let (_, mut tool) = catalog().into_iter().find(|(n, _)| *n == key).expect("catalog tool");
        if name == "TD-1200-60" {
            tool.width = 1.2;
        }
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    h.execute(&world, SetWcsOrigin::new(&world, Location::default()).expect("wcs"));
    h.execute(&world, LoadMachine::new(&world, "test.mch".into(), Some(machine)).expect("machine"));
    world
}

fn parse_opts(mut dialect: Dialect, start: Point3) -> ParseOptions {
    dialect.initial_position = start;
    // These are radii in machine mm. Park outside every test blank.
    let park = Some(Point3::new(50.0, 0.0, 120.0));
    let references = ReferencePositions { g28: park, g30: park, ..ReferencePositions::zero() };
    ParseOptions { dialect, references, ..Default::default() }
}

fn sim_opts() -> NcSimOptions {
    NcSimOptions {
        initial_position_known: true, target: Some(Vec::new()), fixtures: Some(Vec::new()),
        ..Default::default()
    }
}

fn play(world: &World, text: &str, parse: &ParseOptions) -> FieldView {
    let parsed = parse_with(text, parse).expect("NC parses");
    let seed = play_seed(world, &parsed, &sim_opts(), DEFAULT_TEXELS).expect("playback seed");
    let total = seed.index().total();
    let expected: usize = parsed.sections.iter().filter(|s| s.tool_number.is_some())
        .map(|s| s.toolpath.moves.len()).sum();
    assert_eq!(total, expected);
    let mut play = FieldPlay::from_seed(seed).expect("field playback");
    play.seek(total).expect("seek to end");
    play.view()
}

#[test]
fn synthetic_fanuc_and_tormach_turning_match_revolved_geometry_and_deviation_within_eps() {
    let world = bar_world(24.0, 26.0, &[TURN], lathe_machine());
    // The orientation 2 control point touches the face at Z25 and the
    // turned wall at X16. Overlap each 1 mm cut with the 1.6 mm nose.
    let passes = "\
G0 X26. Z27.
G1 Z25. F0.1
G1 X-1.6
G0 Z27.
G0 X22.
G1 Z15.
G1 X26.
G0 Z27.
G0 X20.
G1 Z15.
G1 X26.
G0 Z27.
G0 X18.
G1 Z15.
G1 X26.
G0 Z27.
G0 X16.
G1 Z15.
G1 X26.
M5
M30
";
    let fanuc = format!("G21 G18 G40 G80 G99 G54\nT0101\nG50 S3000\nG96 S150 M03\n{passes}");
    let tormach = format!("G7 G18 G21 G90 G95 G54\nT0101\nG96 D3000 S150 M3\n{passes}");
    // An intentionally oversized target makes the deviation test sensitive to missed cuts.
    let target = stock_mesh(&StockShape::Cylinder { diameter: 24.0, height: 25.0 }).expect("target");
    let opts = NcSimOptions { target: Some(target), ..sim_opts() };
    let start = Point3::new(30.0, 0.0, 35.0);
    let fp = parse_opts(Dialect::fanuc_lathe(), start);
    let tp = parse_opts(Dialect::tormach_lathe(), start);
    let frep = simulate_nc_text(&world, &fanuc, &fp, &opts).expect("Fanuc simulation");
    let trep = simulate_nc_text(&world, &tormach, &tp, &opts).expect("Tormach simulation");
    for report in [&frep, &trep] {
        let top = report.stock.max_top_z_mm.expect("faced top");
        assert!((top - 25.0).abs() <= FIELD_VERDICT_EPS, "faced top={top} mm");
        let dev = report.deviation.as_ref().expect("target deviation");
        assert!(dev.gouge_cells > 0 && dev.max_gouge > 9.0, "max gouge {} mm", dev.max_gouge);
        assert!(!report.is_clean());
        println!("Face Z{top} mm, max gouge {} mm, {} gouge cells", dev.max_gouge, dev.gouge_cells);
    }
    let fdev = frep.deviation.expect("Fanuc deviation");
    let tdev = trep.deviation.expect("Tormach deviation");
    assert!((fdev.max_gouge - tdev.max_gouge).abs() <= FIELD_VERDICT_EPS);
    assert_eq!(fdev.gouge_cells, tdev.gouge_cells);
    let view = play(&world, &fanuc, &fp);
    for (x, y) in QUADRANTS {
        let d = |r: f64, z| view.stock.distance(Point3::new(r * x, r * y, z));
        assert!(d(10.0, 20.0) > 0.0, "cut OD must be air");
        assert!(d(5.0, 20.0) < 0.0, "turned shaft must stay solid");
        assert!(d(10.0, 5.0) < 0.0, "uncut base must stay solid");
    }
}

#[test]
fn translated_inverted_spindle_maps_g18_endpoints_and_arc_centre_together() {
    let mut machine = lathe_machine();
    machine.axes[1].direction = AxisDirection::Inverted;
    let world = bar_world(24.0, 16.0, &[TURN], machine);
    let mut opts = sim_opts();
    opts.wcs_origins[0] = Some([3.0, -2.0, 16.0]);
    let parse = parse_opts(Dialect::tormach_lathe(), Point3::new(16.0, 0.0, -5.0));
    let nc = "G21 G18 G7 G90 G91.1 G95\nT0101\nG97 S1000 M3\nG0 X20. Z10.\nG2 X24. Z8. I2. K0. F0.1\nM30\n";
    let parsed = parse_with(nc, &parse).expect("arc");
    let inputs: PlayInputs = play_seed(&world, &parsed, &opts, DEFAULT_TEXELS).expect("arc seed").into();
    let op = &inputs.ops[0];
    let plan = op.lathe.expect("turning plan");
    assert_eq!(plan.axis.origin(), Point3::new(3.0, -2.0, 16.0));
    assert_eq!(plan.axis.dir(), [0.0, 0.0, -1.0]);
    assert_eq!(op.radius, plan.feature());
    let mv = op.moves.iter().find(|m| m.arc.is_some()).expect("arc move");
    let arc = mv.arc.expect("G18 arc");
    assert!(arc.ccw, "the Z reversal changes the arc sense");
    // Program (r, z) = (10, 10) -> (12, 8), centre (12, 10).
    // Add 0.8 to both coordinates before applying the frame signs.
    for (got, want) in [
        (mv.from.x, 13.8), (mv.from.z, 5.2), (mv.to.x, 15.8), (mv.to.z, 7.2),
        (arc.center.x, 15.8), (arc.center.y, 5.2),
    ] {
        assert!((got - want).abs() <= FIELD_VERDICT_EPS, "{got} vs {want}");
    }
}

#[test]
fn blade_touched_off_at_minus_z_cuts_from_that_corner_to_the_other_edge() {
    let world = bar_world(12.0, 12.0, &["GT-0300"], lathe_machine());
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(10.0, 0.0, 14.0));
    let nc = "G21 G18 G99 G54\nT0101\nG97 S1200 M03\nG00 X16. Z4.\nG01 X8. F0.1\nM30\n";
    let view = play(&world, nc, &parse);
    // q2, width 3 mm. The steel occupies Z4..7, centred at Z5.5.
    for (x, y) in QUADRANTS {
        let d = |r: f64, z| view.stock.distance(Point3::new(r * x, r * y, z));
        assert!(d(5.0, 3.5) < 0.0 && d(5.0, 6.5) > 0.0);
        assert!(d(5.0, 7.5) < 0.0 && d(3.0, 6.5) < 0.0);
    }
}

#[test]
fn lathe_axial_g83_drill_cuts_spindle_axis_and_refuses_off_axis() {
    let world = bar_world(24.0, 30.0, &["DR-0600"], lathe_machine());
    let nc = "G21 G18 G99 G54\nT0101\nG97 S1200 M03\nG00 X0. Z32.\nG83 Z10. R-1. Q5000 F0.1\nG80\nM05\nM30\n";
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(0.0, 0.0, 35.0));
    let rep = simulate_nc_text(&world, nc, &parse, &sim_opts()).expect("axial G83 simulates");
    assert!(rep.findings.is_empty(), "{:?}", rep.findings);
    let view = play(&world, nc, &parse);
    assert!(view.stock.distance(Point3::new(0.0, 0.0, 20.0)) > 0.0, "drilled bore must be air");
    assert!(view.stock.distance(Point3::new(8.0, 0.0, 20.0)) < 0.0, "outer bar must remain solid");

    let off_axis = "G21 G18 G99 G54\nT0101\nG97 S1200 M03\nG00 X10. Z32.\nG01 Z10. F0.1\nM05\nM30\n";
    let err = simulate_nc_text(&world, off_axis, &parse, &sim_opts()).expect_err("off-axis drill refused");
    assert!(err.to_string().contains("axially on the spindle axis"), "{err}");
}

#[test]
fn cross_kind_machine_and_tool_refusals_and_millturn_acceptance() {
    let lathe_nc = "G21 G18 G99 G54\nT0101\nG97 S1000 M03\nG00 X26. Z31.\nG01 X20. Z25. F0.1\nM05\nM30\n";
    let mill_nc = "G21 G17 G90 G94 G54\nT1 M6\nS3000 M3\nG0 X0 Y0 Z35\nG1 Z29 F300\nG0 Z35\nM5\nM30\n";
    let lparse = parse_opts(Dialect::fanuc_lathe(), Point3::new(30.0, 0.0, 35.0));
    let mparse = parse_opts(Dialect::rs274(), Point3::new(0.0, 0.0, 40.0));
    let mill = Machine { model: "Test Mill".into(), kind: Some("mill".into()), ..Default::default() };
    let w_mill = bar_world(24.0, 30.0, &[TURN], mill);
    let err = simulate_nc_text(&w_mill, lathe_nc, &lparse, &sim_opts()).expect_err("mill refuses lathe");
    assert!(err.to_string().contains("Lathe or MillTurn"), "{err}");
    let w_lathe = bar_world(24.0, 30.0, &[MILL], lathe_machine());
    let err = simulate_nc_text(&w_lathe, mill_nc, &mparse, &sim_opts()).expect_err("lathe refuses mill");
    assert!(err.to_string().contains("a milling program requires a Mill or MillTurn machine"), "{err}");

    let both = Machine { model: "Test MillTurn".into(), kind: Some("mill-turn".into()), ..Default::default() };
    let w_mt = bar_world(24.0, 30.0, &[TURN, MILL], both);
    simulate_nc_text(&w_mt, lathe_nc, &lparse, &sim_opts()).expect("mill-turn accepts turning");
    let mill_opts = NcSimOptions { tool_map: vec![(1, MILL.into())], ..sim_opts() };
    simulate_nc_text(&w_mt, mill_nc, &mparse, &mill_opts).expect("mill-turn accepts milling");

    let err = simulate_nc_text(&w_lathe, lathe_nc, &lparse, &sim_opts()).expect_err("end mill on lathe refused");
    assert!(matches!(err, NcSimError::UnmappedTools { .. }), "{err}");
    let err = simulate_nc_text(&w_mill, mill_nc, &mparse, &sim_opts()).expect_err("turning insert on mill refused");
    assert!(matches!(err, NcSimError::UnmappedTools { .. }), "{err}");
}

#[test]
fn lathe_spindle_stopped_finding_names_exact_line_and_skips_air_and_rapids() {
    let world = bar_world(24.0, 30.0, &[TURN], lathe_machine());
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(30.0, 0.0, 35.0));
    let stopped = "G21 G18 G98 G54\nT0101\nG97 S1200 M03\nM05\n";
    let cut = format!("{stopped}G00 X26. Z25.\nG01 X18. Z15. F120\nG00 X26. Z35.\nM30\n");
    let report = simulate_nc_text(&world, &cut, &parse, &sim_opts()).expect("stopped cut");
    let hits: Vec<_> = report.findings.iter()
        .filter(|f| f.kind == NcFindingKind::SpindleStopped).map(|f| f.line).collect();
    assert_eq!(hits, vec![6], "{:?}", report.findings);
    assert!(!report.is_clean());
    println!("Fanuc stopped spindle: lines {hits:?}");
    let air = format!("{stopped}G00 X30. Z25.\nG01 X28. Z20. F120\nG28 U0 W0\nM30\n");
    let rep = simulate_nc_text(&world, &air, &parse, &sim_opts()).expect("feed in air");
    assert!(rep.findings.is_empty(), "air and rapid clear of the bar: {:?}", rep.findings);
}

#[test]
fn a_rapid_into_a_bar_is_reported_and_does_not_remove_any_stock() {
    let world = bar_world(40.0, 30.0, &[TURN], lathe_machine());
    let mut opts = sim_opts();
    opts.wcs_origins[0] = Some([0.0, 0.0, 30.0]);
    opts.fixtures = Some(vec![FixtureBox {
        min: Point3::new(-21.0, -21.0, -5.0), max: Point3::new(21.0, 21.0, -1.0),
    }]);
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(30.0, 0.0, 10.0));
    let text = "G21 G18 G98 G54\nT0101\nG97 S1200 M03\nG0 X50. Z2.\nG0 X20. Z-10.\nM05\nG1 X50. Z2. F100\nM30\n";
    let report = simulate_nc_text(&world, text, &parse, &opts).expect("judge rapid");
    // The stopped feed retraces the rapid. If the rapid cut the stock,
    // the feed would no longer remove it and the line 7 hit would vanish.
    let hits: Vec<_> = report.findings.iter().map(|f| (f.line, f.kind)).collect();
    assert_eq!(hits, [(5, NcFindingKind::RapidInStock), (7, NcFindingKind::SpindleStopped)]);
    assert!(!report.is_clean());
    let notes = report.notes.join(" ").to_lowercase();
    for limit in ["holder", "fixture", "side walls"] {
        assert!(notes.contains(limit), "{limit} absent: {notes}");
    }
    println!("Fanuc translated bar: {hits:?}");
}

#[test]
fn a_blank_too_thin_for_the_field_cannot_pass_as_empty_stock() {
    let world = bar_world(24.0, 0.04, &[TURN], lathe_machine());
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(16.0, 0.0, 3.0));
    let text = "G21 G18 G99 G54\nT0101\nG97 S1200 M03\nG0 X26. Z2.\nG1 Z0. F0.1\nG1 X0.\nM30\n";
    let err = simulate_nc_text(&world, text, &parse, &sim_opts()).expect_err("unresolved 0.04 mm blank");
    let reason = err.to_string().to_lowercase();
    assert!(reason.contains("stock") && reason.contains("field"), "{reason}");
}

#[test]
fn a_rapid_can_retrace_a_groove_only_after_the_feed_has_cleared_it() {
    let world = bar_world(12.0, 12.0, &["GT-0300"], lathe_machine());
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(10.0, 0.0, 14.0));
    let setup = "G21 G18 G99 G54\nT0101\nG97 S1200 M03\nG0 X16. Z4.\n";
    // The blade enters 2 mm of material at Z4..7 on an uncut bar.
    let uncut = format!("{setup}G0 X8.\nM30\n");
    let hit = simulate_nc_text(&world, &uncut, &parse, &sim_opts()).expect("rapid into uncut bar");
    let hits: Vec<_> = hit.findings.iter().map(|f| (f.line, f.kind)).collect();
    assert_eq!(hits, [(5, NcFindingKind::RapidInStock)]);
    // Feed along that radius, retract and re-enter the same channel.
    let cut = format!("{setup}G1 X8. F0.1\nG0 X16.\nG0 X8.\nM30\n");
    let clear = simulate_nc_text(&world, &cut, &parse, &sim_opts()).expect("rapid in cleared groove");
    assert!(clear.findings.is_empty(), "{:?}", clear.findings);
}

#[test]
fn a_separate_geometry_offset_cannot_use_the_station_tool_alone() {
    let world = bar_world(24.0, 30.0, &[TURN], lathe_machine());
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(30.0, 0.0, 35.0));
    let text = "G21 G18 G99 G54\nT0102\nG97 S1200 M03\nG0 X26. Z25.\nG1 X18. F0.1\nM30\n";
    let err = simulate_nc_text(&world, text, &parse, &sim_opts()).expect_err("T1 is known but offset 2 is not");
    let reason = err.to_string();
    assert!(reason.contains("T0102") && reason.contains("offset"), "{reason}");
}

#[test]
fn g98_spindle_start_without_speed_names_the_first_cut_after_a_rapid() {
    let world = bar_world(24.0, 30.0, &[TURN], lathe_machine());
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(30.0, 0.0, 35.0));
    let text = "G21 G18 G98 G54\nT0101\nG97 M03\nG0 X26. Z25.\nG1 X18. F120\nM30\n";
    let err = simulate_nc_text(&world, text, &parse, &sim_opts()).expect_err("M03 supplies no speed");
    let reason = err.to_string();
    assert!(reason.contains("line 5:") && reason.contains('S'), "{reason}");
}
