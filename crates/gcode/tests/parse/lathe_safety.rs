//! Provenance: CamCraft's Fanuc and Tormach post contracts and synthetic G18 programs (#2226).

use camcraft_gcode::{Dialect, ParseOptions};

use super::parse_in_time;

fn refused(nc: &str, dialect: Dialect, line: usize, word: &str) {
    let opts = ParseOptions { dialect, ..Default::default() };
    let err = parse_in_time(nc, &opts).expect_err("unsafe cycle must be refused");
    assert_eq!(err.line(), line, "{nc}\n{err}");
    assert!(err.to_string().contains(word), "missing {word} in {err}");
}

#[test]
fn fanuc_g83_cannot_silently_move_the_drill_onto_the_spindle_axis() {
    // Without X, the drill is still at the last programmed diameter.
    // With U, the commanded diameter changes relative to that start.
    for (start, step) in [("X4.", ""), ("X0.", "U4.")] {
        let nc = format!("G21 G18 G99\nT0101\nG97 S1000 M03\nG0 {start} Z5.\nG83 {step} Z-10. R-3. Q4000 F0.1\nG80\nM30\n");
        refused(&nc, Dialect::fanuc_lathe(), 5, "G83");
    }
}

#[test]
fn tormach_g18_drilling_requires_the_posted_expanded_moves() {
    // The Tormach lathe post expands drilling on X0 into G0/G1 moves.
    let nc = "G7 G18 G21 G90 G95\nT0101\nG97 S1000 M3\nG0 X0. Z5.\nG83 Z-10. R2. Q4. F0.1\nG80\nM30\n";
    refused(nc, Dialect::tormach_lathe(), 5, "G83");
}

const LEAD_IN: &str = "G21 G18 G99\nT0101\nG97 S1200 M03\nG0 X30. Z2.\n";
const ROUGH: &str = "G71 U2. R0.5\nG71 P100 Q200 U0.4 W0.1 F0.2\n";

#[test]
fn a_spindle_stop_inside_a_rough_or_finish_contour_cannot_be_skipped() {
    // The contour is read by the cycle before ordinary interpretation
    // reaches it. Report the line with M05, not the calling block.
    let contour = "N100 G0 X12.\nN110 G1 Z-20. F0.1 M05\nN200 X30.\n";
    let rough = format!("{LEAD_IN}{ROUGH}{contour}G70 P100 Q200\nM30\n");
    refused(&rough, Dialect::fanuc_lathe(), 8, "M");
    let finish = format!("{LEAD_IN}G70 P100 Q200\n{contour}M30\n");
    refused(&finish, Dialect::fanuc_lathe(), 7, "M");
}

#[test]
fn g71_cannot_skip_a_stop_between_the_call_and_its_first_contour_block() {
    let nc = format!("{LEAD_IN}{ROUGH}M05\nN100 G0 X12.\nN200 G1 Z-20. F0.1\nG70 P100 Q200\nM30\n");
    let opts = ParseOptions { dialect: Dialect::fanuc_lathe(), ..Default::default() };
    let err = parse_in_time(&nc, &opts).expect_err("G71 would skip the spindle stop");
    assert_eq!(err.line(), 7, "{err}");
    let reason = err.to_string();
    assert!(reason.contains("M05") || reason.contains("contour"), "{reason}");
}

#[test]
fn g71_cannot_select_the_first_of_two_contours_with_the_same_start_label() {
    let nc = format!("{LEAD_IN}{ROUGH}N100 G0 X12.\nN100 G0 X18.\nN200 G1 Z-20. F0.1\nM30\n");
    refused(&nc, Dialect::fanuc_lathe(), 6, "N100");
}

#[test]
fn fanuc_g32_taper_preserves_axial_lead_in_the_path_feed() {
    let nc = "G21 G18 G99\nT0101\nG97 S1000 M03\nG0 X30. Z0.\nG32 X20. Z-10. F1.\nM30\n";
    let opts = ParseOptions { dialect: Dialect::fanuc_lathe(), ..Default::default() };
    let program = parse_in_time(nc, &opts).expect("shallow Fanuc taper");
    let feeds: Vec<_> = program.sections.iter().flat_map(|s| &s.toolpath.moves).filter_map(|m| m.feed).collect();
    assert_eq!(feeds.len(), 1, "{feeds:?}");
    // Fanuc post, G32 taper rule. Ten turns at 1000 RPM move 10 mm
    // along Z and 5 mm radially in 0.01 minutes.
    let expected = 10.0_f64.hypot(5.0) / 0.01;
    assert!((feeds[0] - expected).abs() < 1e-6, "path feed {feeds:?} vs {expected}");
    println!("Fanuc G32 taper path feed {} mm/min", feeds[0]);
}

#[test]
fn fanuc_g32_refuses_a_taper_steeper_than_45_degrees() {
    // 5 mm radial travel over 4 mm axial travel.
    let nc = "G21 G18 G99\nT0101\nG97 S1000 M03\nG0 X30. Z0.\nG32 X20. Z-4. F1.\nM30\n";
    refused(nc, Dialect::fanuc_lathe(), 5, "G32");
}

#[test]
fn motion_conflicts_and_unused_corner_radius_cannot_change_the_cut_silently() {
    let opts = ParseOptions { dialect: Dialect::fanuc_lathe(), ..Default::default() };
    for block in ["G1 G0 X10. F0.2", "G4 P1 G1 Z-20. F0.2"] {
        let nc = format!("{LEAD_IN}{block}\nM30\n");
        let err = parse_in_time(&nc, &opts).expect_err("conflicting motion on one block");
        assert_eq!(err.line(), 5, "{nc}\n{err}");
    }
    let nc = format!("{LEAD_IN}G1 X10. R2. F0.2\nM30\n");
    refused(&nc, Dialect::fanuc_lathe(), 5, "R");
}

#[test]
fn system_a_and_pathpilot_do_not_share_distance_feed_and_threading_codes() {
    for code in ["G90", "G94"] {
        let nc = format!("{LEAD_IN}{code} X20. Z-10. F0.2\nM30\n");
        refused(&nc, Dialect::fanuc_lathe(), 5, code);
    }
    let nc = "G7 G18 G21 G90 G95\nT0101\nG97 S1000 M3\nG0 X30. Z0.\nG32 Z-10. F1.\nM30\n";
    refused(nc, Dialect::tormach_lathe(), 5, "G32");
}

#[test]
fn fanuc_type_one_g71_refuses_reversals_on_either_axis() {
    for reversal in ["X18.", "Z-6."] {
        let nc = format!("{LEAD_IN}{ROUGH}N100 G0 X12.\nN110 G1 Z-8. F0.1\nN120 X20.\nN130 {reversal}\nN200 X30. Z-20.\nM30\n");
        refused(&nc, Dialect::fanuc_lathe(), 6, "G71");
    }
}

#[test]
fn fanuc_g76_refuses_runout_or_an_incomplete_thread_endpoint() {
    // The middle pair in P(mm)(rr)(aa) asks for a run-out. The two
    // other cases omit one of the required endpoint coordinates.
    for (p, end, line) in [
        ("021060", "X18.16 Z-20.", 5),
        ("020060", "Z-20.", 6),
        ("020060", "X18.16", 6),
    ] {
        let nc = format!("{LEAD_IN}G76 P{p} Q100 R0.05\nG76 {end} P920 Q300 F1.5\nM30\n");
        refused(&nc, Dialect::fanuc_lathe(), line, "G76");
    }
}

#[test]
fn g96_feed_per_revolution_reports_the_peak_on_each_move() {
    let nc = "G21 G18 G99\nT0101\nG50 S5000\nG96 S200 M03\nG0 X100. Z2.\nG1 Z0. F1.\nG1 X0.\nM30\n";
    let opts = ParseOptions { dialect: Dialect::fanuc_lathe(), ..Default::default() };
    let program = parse_in_time(nc, &opts).expect("clamped CSS facing");
    let feeds: Vec<_> = program.sections.iter().flat_map(|s| &s.toolpath.moves).filter_map(|m| m.feed).collect();
    assert_eq!(feeds.len(), 2, "{feeds:?}");
    // 200 m/min divided by the circumference in mm gives rev/min.
    // At F1 the feed in mm/min equals RPM. The face reaches the clamp.
    let axial = 200_000.0 / (std::f64::consts::PI * 100.0);
    assert!((feeds[0] - axial).abs() < 1e-6, "axial feed {feeds:?}");
    assert!((feeds[1] - 5000.0).abs() < 1e-6, "facing feed {feeds:?}");
    println!("Fanuc G96: axial {} mm/min, facing peak {} mm/min", feeds[0], feeds[1]);
}

#[test]
fn g97_after_surface_speed_cannot_reuse_the_previous_fixed_rpm() {
    let setup = "G21 G18 G99\nT0101\nG97 S900 M03\nG0 X30. Z2.\nG50 S3000\nG96 S150\n";
    let cut = "G1 Z-10. F0.2\nM30\n";
    let missing = format!("{setup}G97\n{cut}");
    refused(&missing, Dialect::fanuc_lathe(), 8, "S");

    let explicit = format!("{setup}G97 S800\n{cut}");
    let opts = ParseOptions { dialect: Dialect::fanuc_lathe(), ..Default::default() };
    let program = parse_in_time(&explicit, &opts).expect("fixed speed restored with S800");
    let feeds: Vec<_> = program.sections.iter().flat_map(|s| &s.toolpath.moves).filter_map(|m| m.feed).collect();
    assert_eq!(feeds.len(), 1, "{feeds:?}");
    assert!((feeds[0] - 160.0).abs() < 1e-6, "800 RPM at 0.2 mm/rev gives 160 mm/min, got {feeds:?}");
}

#[test]
fn g71_refuses_an_allowance_that_leaves_no_roughing_pass() {
    // The bar starts at radius 15 and the contour at 6. U20 leaves
    // 10 mm radially, more than the 9 mm available for stock removal.
    let call = "G71 U2. R0.5\nG71 P100 Q200 U20. W0.1 F0.2\n";
    let nc = format!("{LEAD_IN}{call}N100 G0 X12.\nN200 G1 Z-20. F0.1\nM30\n");
    refused(&nc, Dialect::fanuc_lathe(), 6, "G71");
}

#[test]
fn g70_refuses_a_forward_contour_that_would_run_twice() {
    let nc = format!("{LEAD_IN}G70 P100 Q200\nN100 G0 X12.\nN200 G1 Z-20. F0.1\nM30\n");
    refused(&nc, Dialect::fanuc_lathe(), 5, "G70");
}

fn refused_lathe_y_change(nc: &str, opts: &ParseOptions, code: &str) {
    let err = parse_in_time(nc, opts).expect_err("two-axis motion cannot change machine Y");
    assert_eq!(err.line(), 3, "{nc}\n{err}");
    let reason = err.to_string();
    assert!(reason.contains(code) && reason.contains('Y'), "{nc}\n{reason}");
}

#[test]
fn lathe_reference_return_requires_the_active_origins_y_and_uses_machine_mm() {
    use camcraft_geometry::geometry::Point3;

    for code in ["G28", "G30"] {
        let nc = format!("G21 G18 G54\nG0 X24. Z5.\n{code}\nM30\n");
        for dialect in [Dialect::fanuc_lathe(), Dialect::tormach_lathe()] {
            let mut opts = ParseOptions { dialect, ..Default::default() };
            opts.references.wcs_origins[0] = Some(Point3::new(3.0, 7.0, -12.0));
            let home = |y| Some(Point3::new(43.0, y, 48.0));
            if code == "G28" {
                opts.references.g28 = home(8.0);
            } else {
                opts.references.g30 = home(8.0);
            }
            refused_lathe_y_change(&nc, &opts, code);

            if code == "G28" {
                opts.references.g28 = home(7.0);
            } else {
                opts.references.g30 = home(7.0);
            }
            let program = parse_in_time(&nc, &opts).expect("reference lies in the active XZ plane");
            let section = &program.sections[0];
            assert_eq!(section.move_lines, [2, 3]);
            let back = &section.toolpath.moves[1];
            // X24 is a diameter. The machine X difference 43 - 3 is already a radius.
            assert_eq!(back.from, Point3::new(12.0, 0.0, 5.0));
            assert_eq!(back.to, Point3::new(40.0, 0.0, 60.0));
        }
    }
}

#[test]
fn lathe_offset_change_after_motion_requires_equal_y_and_preserves_the_machine_cursor() {
    use camcraft_geometry::geometry::Point3;

    let nc = "G21 G18 G54\nG0 X24. Z5.\nG55\nG0 Z20.\nM30\n";
    for dialect in [Dialect::fanuc_lathe(), Dialect::tormach_lathe()] {
        let mut opts = ParseOptions { dialect, ..Default::default() };
        opts.references.wcs_origins[0] = Some(Point3::new(3.0, 7.0, -12.0));
        opts.references.wcs_origins[1] = Some(Point3::new(8.0, 8.0, -22.0));
        refused_lathe_y_change(nc, &opts, "G55");

        opts.references.wcs_origins[1] = Some(Point3::new(8.0, 7.0, -22.0));
        let program = parse_in_time(nc, &opts).expect("G54 and G55 share one XZ plane");
        assert_eq!(program.sections.len(), 2);
        let first = &program.sections[0];
        let next = &program.sections[1];
        assert_eq!(first.move_lines, [2]);
        assert_eq!(next.move_lines, [4]);
        assert_eq!(first.toolpath.moves[0].to, Point3::new(12.0, 0.0, 5.0));
        // G55 leaves the machine at (15, 7, -7). Only the local coordinates change.
        let step = &next.toolpath.moves[0];
        assert_eq!(step.from, Point3::new(7.0, 0.0, 15.0));
        assert_eq!(step.to, Point3::new(7.0, 0.0, 20.0));
    }
}
