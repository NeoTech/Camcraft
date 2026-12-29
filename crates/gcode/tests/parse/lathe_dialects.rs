//! 2-axis lathe dialect parsing (`fanuc-lathe` and `tormach-lathe`) into `cl::Toolpath` sections (#2226).
//! Provenance: RS-274/NGC (NISTIR 6556), ISO 6983, Fanuc 0i-F turning manuals (B-64602EN/01, B-64604EN-1/01), LinuxCNC lathe reference, and CamCraft's own recorded golden lathe programs.

use camcraft_cl::cl::{ArcPlane, MoveKind};
use camcraft_gcode::{
    Dialect, FeedMode, GcodeError, LatheDialect, ParseOptions, ParsedProgram, ReferencePositions,
    SpindleDir, parse_with_move_limit,
};

use super::parse_in_time;

const FANUC_BUSHING: &str =
    include_str!("../../../../examples/catalog/turning/bushing/bushing.nc");
const FANUC_CONE_THREAD: &str =
    include_str!("../../../../examples/catalog/turning/cone-thread/cone-thread.nc");
const FANUC_GROOVE_PART: &str =
    include_str!("../../../../examples/catalog/turning/groove-part-off/groove-part-off.nc");
const FANUC_TAPER_FINISH: &str =
    include_str!("../../../../examples/catalog/turning/taper-finish/taper-finish.nc");
const FANUC_CONTOUR: &str =
    include_str!("../../../../examples/catalog/turning/contour-finishes/contour-finishes.nc");
const TORMACH_TOOL_CHANGE: &str =
    include_str!("../../../post/tests/recorded/golden/tormach-lathe/tool_change.nc");

fn fanuc_opts() -> ParseOptions {
    ParseOptions {
        dialect: Dialect::fanuc_lathe(),
        references: ReferencePositions::zero(),
        ..Default::default()
    }
}

fn tormach_opts() -> ParseOptions {
    ParseOptions {
        dialect: Dialect::tormach_lathe(),
        references: ReferencePositions::zero(),
        ..Default::default()
    }
}

fn parse_ok(nc: &str, opts: &ParseOptions) -> ParsedProgram {
    parse_in_time(nc, opts).unwrap_or_else(|e| panic!("expected parse success, got: {e}"))
}

fn parse_err(nc: &str, opts: &ParseOptions) -> GcodeError {
    match parse_in_time(nc, opts) {
        Ok(p) => panic!("expected refusal, got {} sections", p.sections.len()),
        Err(e) => e,
    }
}

#[test]
fn lathe_dialect_presets_keep_milling_defaults_untouched() {
    assert!(!Dialect::rs274().is_lathe());
    assert!(!Dialect::fanuc().is_lathe());
    assert!(!Dialect::tormach().is_lathe());
    assert_eq!(Dialect::fanuc_lathe().lathe, Some(LatheDialect::FanucSystemA));
    assert_eq!(Dialect::tormach_lathe().lathe, Some(LatheDialect::Tormach));
}

#[test]
fn golden_fanuc_lathe_catalog_programs_parse_into_meridian_toolpaths() {
    for (name, nc) in [
        ("bushing", FANUC_BUSHING),
        ("cone-thread", FANUC_CONE_THREAD),
        ("groove-part-off", FANUC_GROOVE_PART),
        ("taper-finish", FANUC_TAPER_FINISH),
        ("contour-finishes", FANUC_CONTOUR),
    ] {
        let p = parse_ok(nc, &fanuc_opts());
        assert!(p.is_lathe(), "{name}: ParsedProgram::is_lathe must be true");
        assert!(!p.sections.is_empty(), "{name}: expected non-empty sections");
        for sec in &p.sections {
            assert!(sec.is_lathe, "{name}: section {} must be lathe", sec.index);
            assert_eq!(sec.move_lines.len(), sec.toolpath.moves.len());
            for mv in &sec.toolpath.moves {
                assert!(mv.from.y.abs() <= 1e-9 && mv.to.y.abs() <= 1e-9, "{name}: move off XZ meridian");
            }
        }
    }
    // Check bushing T0101 / T0202 and diameter-to-radius X10.4 -> x=5.2.
    let bushing = parse_ok(FANUC_BUSHING, &fanuc_opts());
    assert_eq!(bushing.tools, vec![1, 2]);
    let s0 = &bushing.sections[0];
    assert_eq!(s0.tool_number, Some(1));
    assert_eq!(s0.tool_offset, Some(1));
    assert_eq!(s0.spindle_cap_rpm, Some(5000.0));
    assert_eq!(s0.spindle_rpm, Some(4000.0));
    assert_eq!(s0.spindle_dir, SpindleDir::Cw);
    let first = &s0.toolpath.moves[0];
    assert_eq!(first.kind, MoveKind::Rapid);
    assert!((first.to.x - 5.2).abs() < 1e-6, "X10.4 diameter -> 5.2 radius, got {}", first.to.x);
    assert!((first.to.z - 57.6).abs() < 1e-6);
    // Feed move F0.01 mm/rev * 4000 RPM = 40.0 mm/min.
    let feed_mv = &s0.toolpath.moves[1];
    assert_eq!(feed_mv.kind, MoveKind::Feed);
    assert!((feed_mv.feed.unwrap_or(0.0) - 40.0).abs() < 1e-6);
}

#[test]
fn golden_tormach_lathe_tool_change_and_g33_parse() {
    let p = parse_ok(TORMACH_TOOL_CHANGE, &tormach_opts());
    assert!(p.is_lathe());
    assert_eq!(p.tools, vec![1, 2]);
    assert_eq!(p.final_modal.feed_mode, FeedMode::PerRevolution);
    // Section with T0101 face cut X24 -> X0 at F0.125 * 1200 = 150 mm/min.
    let t1 = p.sections.iter().find(|s| s.tool_number == Some(1) && s.spindle_dir == SpindleDir::Cw)
        .expect("T0101 cutting section");
    assert_eq!(t1.tool_offset, Some(1));
    let cut = t1.toolpath.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("face feed");
    assert!((cut.from.x - 12.0).abs() < 1e-6);
    assert!(cut.to.x.abs() < 1e-6);
    assert!((cut.feed.unwrap_or(0.0) - 150.0).abs() < 1e-6);
    // Section with T0202 M4 G33 Z8 K2 at S800 -> feed = 1600 mm/min, axial meridian chord.
    let t2 = p.sections.iter().find(|s| s.tool_number == Some(2) && s.spindle_dir == SpindleDir::Ccw)
        .expect("T0202 threading section");
    assert_eq!(t2.tool_offset, Some(2));
    let g33 = t2.toolpath.moves.iter().find(|m| (m.to.z - 8.0).abs() < 1e-6 && m.kind == MoveKind::Feed)
        .expect("G33 thread pass");
    assert!(g33.arc.is_none());
    assert!((g33.from.x - 5.6).abs() < 1e-6 && (g33.to.x - 5.6).abs() < 1e-6);
    assert!((g33.feed.unwrap_or(0.0) - 1600.0).abs() < 1e-6);
}

#[test]
fn g7_diameter_and_g8_radius_mode_produce_identical_cl_radius() {
    let nc_g7 = "G21 G18 G7 G90 G95\nT0101\nG97 S1000 M3\nG0 X20. Z5.\nG1 X16. Z-10. F0.1\nM30\n";
    let nc_g8 = "G21 G18 G8 G90 G95\nT0101\nG97 S1000 M3\nG0 X10. Z5.\nG1 X8. Z-10. F0.1\nM30\n";
    let p7 = parse_ok(nc_g7, &tormach_opts());
    let p8 = parse_ok(nc_g8, &tormach_opts());
    let m7 = &p7.sections[0].toolpath.moves;
    let m8 = &p8.sections[0].toolpath.moves;
    assert_eq!(m7.len(), m8.len());
    for (a, b) in m7.iter().zip(m8.iter()) {
        assert!((a.to.x - b.to.x).abs() < 1e-9, "G7 x={} vs G8 x={}", a.to.x, b.to.x);
        assert!((a.to.z - b.to.z).abs() < 1e-9);
    }
    assert!((m7[0].to.x - 10.0).abs() < 1e-9);
    assert!((m7[1].to.x - 8.0).abs() < 1e-9);
}

#[test]
fn g18_xz_arcs_keep_radial_i_under_g7_diameter_mode() {
    let nc = "G21 G18 G7 G90 G91.1 G95\nT0101\nG97 S1000 M3\nG0 X20. Z10.\nG2 X24. Z8. I2. K0. F0.1\nM30\n";
    let p = parse_ok(nc, &tormach_opts());
    let arc_mv = p.sections[0].toolpath.moves.iter().find(|m| m.arc.is_some()).expect("G2 XZ arc");
    let arc = arc_mv.arc.expect("arc data");
    assert_eq!(arc.plane, ArcPlane::Xz);
    assert!(!arc.ccw);
    assert!((arc_mv.from.x - 10.0).abs() < 1e-6);
    assert!((arc_mv.to.x - 12.0).abs() < 1e-6);
    assert!((arc.center.x - 12.0).abs() < 1e-6);
    assert!((arc.center.y - 10.0).abs() < 1e-6);
}

#[test]
fn g96_css_respects_g50_and_g96_d_clamp_and_refuses_unclamped() {
    let unclamped = "G21 G18 G99\nT0101\nG96 S200 M03\nG0 X20. Z2.\nG1 Z-5. F0.1\nM30\n";
    let err = parse_err(unclamped, &fanuc_opts());
    assert_eq!(err.line(), 3);

    // Fanuc G50 S2500 + G96 S200 at X20 (r=10): ideal RPM = 1000*200/(2*pi*10) = 3183.1 -> clamped to 2500.
    let fanuc_css = "G21 G18 G99\nT0101\nG50 S2500\nG96 S200 M03\nG0 X20. Z2.\nG1 Z-5. F0.1\nM05\nG97\nM30\n";
    let p = parse_ok(fanuc_css, &fanuc_opts());
    let sec = &p.sections[0];
    assert_eq!(sec.spindle_cap_rpm, Some(2500.0));
    assert_eq!(sec.css_m_min, Some(200.0));
    let cut = sec.toolpath.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("cut");
    assert!((cut.feed.unwrap_or(0.0) - 250.0).abs() < 1e-4);

    // Tormach G96 D3000 S150 at X100 (r=50): ideal RPM = 1000*150/(2*pi*50) = 477.465 < 3000.
    let tormach_css = "G7 G18 G21 G90 G95\nT0101\nG96 D3000 S150 M3\nG0 X100. Z2.\nG1 Z-5. F0.2\nM5\nG97\nM30\n";
    let pt = parse_ok(tormach_css, &tormach_opts());
    let cut_t = pt.sections[0].toolpath.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("cut");
    let expected = 0.2 * (1000.0 * 150.0 / (std::f64::consts::TAU * 50.0));
    assert!((cut_t.feed.unwrap_or(0.0) - expected).abs() < 1e-3);
}

#[test]
fn fanuc_two_block_g76_and_tormach_one_block_g76_expand_to_axial_passes() {
    let fanuc_g76 = "\
G21 G18 G99
T0303
G97 S800 M03
G00 X22. Z5.
G76 P020060 Q100 R0.05
G76 X18.16 Z-20. P920 Q300 F1.5
M30
";
    let pf = parse_ok(fanuc_g76, &fanuc_opts());
    let feeds: Vec<_> = pf.sections[0].toolpath.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(feeds.len() >= 4, "expected roughing + 2 finish passes, got {}", feeds.len());
    for mv in &feeds {
        assert!(mv.arc.is_none(), "G76 axial passes must have no helical arc");
        assert!((mv.from.z - 5.0).abs() < 1e-6 && (mv.to.z - (-20.0)).abs() < 1e-6);
        assert!((mv.feed.unwrap_or(0.0) - 1200.0).abs() < 1e-6);
    }
    let last_r = feeds.last().expect("last pass").to.x;
    assert!((last_r - 9.08).abs() < 1e-6, "root dia 18.16 -> radius 9.08, got {last_r}");

    let tormach_g76 = "\
G7 G18 G21 G90 G95
T0303
G97 S800 M3
G0 X22. Z5.
G76 P1.5 Z-20. I-2. J0.6 K1.8 R1 Q0 H1
M30
";
    let pt = parse_ok(tormach_g76, &tormach_opts());
    let tfeeds: Vec<_> = pt.sections[0].toolpath.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    // K=1.8 dia, J=0.6 dia, R1 -> 3 equal rungs + 1 spring = 4 passes.
    assert_eq!(tfeeds.len(), 4);
    // Drive line r=11, I=-2 dia (-1 rad) -> peak r=10, K=1.8 dia (0.9 rad) -> root r=9.1.
    assert!((tfeeds[0].to.x - 9.7).abs() < 1e-6);
    assert!((tfeeds[2].to.x - 9.1).abs() < 1e-6);
    assert!((tfeeds[3].to.x - 9.1).abs() < 1e-6);
}

#[test]
fn fanuc_g71_g70_and_g72_and_g83_expand_and_skip_contour_blocks() {
    let g71_nc = "\
G21 G18 G99
T0101
G97 S1200 M03
G00 X30. Z2.
G71 U2.0 R0.5
G71 P100 Q200 U0.4 W0.1 F0.2
N100 G00 X12.
G01 Z-20. F0.1
N200 X30.
G70 P100 Q200
M30
";
    let p = parse_ok(g71_nc, &fanuc_opts());
    let feeds: Vec<_> = p.sections[0].toolpath.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    // Roughing passes + G70 finish contour (Z-20 then X30); contour N100..N200 must NOT double-run.
    assert!(feeds.len() >= 6);
    let min_r = feeds.iter().map(|m| m.to.x).fold(f64::INFINITY, f64::min);
    assert!((min_r - 6.0).abs() < 1e-6, "G70 finish must reach X12 dia (r=6), got {min_r}");
    let g70_z_hits = feeds.iter().filter(|m| (m.to.z - (-20.0)).abs() < 1e-6 && (m.to.x - 6.0).abs() < 1e-6).count();
    assert_eq!(g70_z_hits, 1, "contour must execute once in G70, never re-executed inline after G71");

    // G72 facing cycle.
    let g72_nc = "\
G21 G18 G99
T0101
G97 S1000 M03
G00 X30. Z4.
G72 W1.0 R0.5
G72 P10 Q20 U0.0 W0.0 F0.15
N10 G00 Z0.
N20 G01 X0.
M30
";
    let p72 = parse_ok(g72_nc, &fanuc_opts());
    let f72: Vec<_> = p72.sections[0].toolpath.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert_eq!(f72.len(), 4);
    assert!(f72.last().expect("last").to.z.abs() < 1e-6);

    // G83 face peck drilling with incremental R (Fanuc B-64604EN-1/01 §4.3) and micron Q.
    let g83_nc = "\
G21 G18 G99
T0202
G97 S1000 M03
G00 X0. Z5.
G83 Z-10. R-3. Q4000 P500 F0.1
G80
M30
";
    let p83 = parse_ok(g83_nc, &fanuc_opts());
    let f83: Vec<_> = p83.sections[0].toolpath.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    // z_retract = 5 + (-3) = 2, z_bottom = -10, span = 12, Q = 4.0 mm -> 3 pecks (-2, -6, -10).
    assert_eq!(f83.len(), 3);
    assert!((f83[0].to.z - (-2.0)).abs() < 1e-6);
    assert!((f83[2].to.z - (-10.0)).abs() < 1e-6);
    assert_eq!(p83.dwells.len(), 1);
    assert!((p83.dwells[0].seconds - 0.5).abs() < 1e-6);
}

#[test]
fn milling_words_and_missing_spindle_speed_are_refused_with_line_numbers() {
    let cases = [
        ("Y word", "G21 G18 G99\nT0101\nG97 S1000 M03\nG0 X10. Y5. Z2.\n", 4),
        ("G17 plane", "G21 G17 G99\n", 1),
        ("G19 plane", "G21\nG19\n", 2),
        ("G43 length comp", "G21 G18\nG43 H1 Z5.\n", 2),
        ("M06 tool change", "G21 G18\nT0101\nM06\n", 3),
        ("H word", "G21 G18\nT0101\nH1\n", 3),
        ("G99 missing S", "G21 G18 G99\nT0101\nG0 X20. Z2.\nG1 Z-5. F0.1\n", 4),
        ("G95 missing S", "G7 G18 G21 G90 G95\nT0101\nG0 X20. Z2.\nG1 Z-5. F0.1\n", 4),
        ("G28 missing ref", "G21 G18\nG28 U0 W0\n", 2),
    ];
    for (label, nc, expected_line) in cases {
        let mut opts = if label.contains("G95") { tormach_opts() } else { fanuc_opts() };
        if label.contains("G28") {
            opts.references = ReferencePositions::default();
        }
        let err = parse_err(nc, &opts);
        assert_eq!(err.line(), expected_line, "{label}: wrong error line in {err}");
    }
}

#[test]
fn move_limit_caps_lathe_programs() {
    let nc = "G21 G18 G99\nT0101\nG97 S1000 M03\nG0 X20. Z5.\nG76 P020060 Q100 R0.05\nG76 X10. Z-20. P5000 Q100 F1.0\nM30\n";
    let err = parse_with_move_limit(nc, &fanuc_opts(), 10).expect_err("move budget must refuse");
    assert_eq!(err.line(), 6);
}
