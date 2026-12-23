//! #6483: a hole that a Bore ahead opened with an end mill is an entry
//! for the pre-drilled pocket, like a drilled hole. The usual sequence:
//! a pilot drill, an end mill that opens the pilot by helical
//! interpolation, then the pocket tool straight down the opened hole.
//! The pilot alone is narrower than the pocket tool plus clearance.
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;

/// The D4 end mill opens a hole of `radius` at the pocket's centre, down
/// to the pocket floor.
fn bore(radius: f64) -> OpParams {
    let hole = Hole {
        xy: Point2::new(0.0, 0.0),
        radius,
        entry_z: TOP,
        floor_z: FLOOR,
        through: false,
        stepped: false,
    };
    OpParams::Bore {
        entry: Entry3D::Helix,
        pass_start: Default::default(),
        break_through: None,
        strategy: Default::default(),
        links: Links::PLANAR,
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 1.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        holes: vec![hole],
        picks: Default::default(),
    }
}

/// The pilot (D4 drill), the bore when `radius` is given, then the pocket.
fn job_with_bore(radius: Option<f64>, p: OpParams) -> (World, History, Result<Toolpath, String>) {
    let (world, mut h) = world();
    create(&world, &mut h, "D1", "DR-0400", drill(FLOOR, 2.0));
    generate(&world, &mut h, "D1");
    if let Some(r) = radius {
        create(&world, &mut h, "B1", "EM-0400-2FL", bore(r));
        generate(&world, &mut h, "B1");
    }
    create(&world, &mut h, "P1", "EM-0400-2FL", p);
    let made = GenerateOperation::new(&world, "P1")
        .map(|g| h.execute(&world, g))
        .map_err(|e| e.to_string());
    let e = model::find_by_name(&world, "P1").expect("op");
    let t = made.and_then(|()| {
        model::toolpath_of(&world, &e)
            .map(|t| t.path.clone())
            .ok_or_else(|| "no path".to_string())
    });
    (world, h, t)
}

#[test]
fn the_pocket_plunges_down_the_hole_that_a_bore_opened() {
    let (world, _h, t) = job_with_bore(Some(3.0), waterline(pocket(true)));
    let t = t.unwrap_or_else(|e| panic!("generates: {e}"));
    assert_eq!(
        helix_moves(&t),
        0,
        "no helix: the opened hole serves each level"
    );
    assert!(first_entry_is_plunge(&t, FLOOR));
    assert!(
        !noted(&t, "not used"),
        "the pilot under the opened hole is not named: {:?}",
        t.notes
    );
    // The first descent to each level is the straight plunge at the
    // hole's centre: the D4 disc is inside the D6 hole that the bore
    // opened. A later re-entry is on a column that this path cleared.
    assert!(first_entry_is_plunge(&t, 16.0));
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR]);
    let nc = std::env::temp_dir().join(format!("camcraft-milled-hole-{}.nc", std::process::id()));
    let text = posting::post_script(&world, &nc, FANUC)
        .map(|p| p.program)
        .unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let at = lines
        .iter()
        .rposition(|l| *l == "G01 X0. Y0. Z12. F200.")
        .unwrap_or_else(|| panic!("no plunge to Z12 at X0 Y0\n{text}"));
    assert!(
        lines[at - 1].starts_with("G00 X0. Y0. Z") || lines[at - 1].starts_with("G01 X0. Y0. Z"),
        "{:?}",
        &lines[at.saturating_sub(2)..=at]
    );
}

#[test]
fn pre_drilled_only_is_served_by_the_opened_hole_and_refused_without_it() {
    let (_w, _h, t) = job_with_bore(Some(3.0), only(waterline(pocket(true))));
    let t = t.unwrap_or_else(|e| panic!("the opened hole serves: {e}"));
    assert_eq!(helix_moves(&t), 0);
    let (_w, _h, t) = job_with_bore(None, only(waterline(pocket(true))));
    let why = t.expect_err("the pilot alone is too narrow");
    assert!(
        why.contains("the drilled hole at (0.000, 0.000) is 4.000 mm across"),
        "{why}"
    );
}

#[test]
fn a_bore_narrower_than_the_tool_plus_clearance_keeps_the_asked_helix_and_says_so() {
    let (_w, _h, t) = job_with_bore(Some(2.05), pocket(true));
    let t = t.unwrap_or_else(|e| panic!("generates: {e}"));
    assert!(helix_moves(&t) > 0, "the asked helix stands");
    assert!(
        noted(&t, "the milled hole at (0.000, 0.000) is 4.100 mm across"),
        "{:?}",
        t.notes
    );
    assert!(
        noted(&t, "the drilled hole at (0.000, 0.000) is 4.000 mm across"),
        "no proved hole: the pilot is named too"
    );
}

fn bore_at(x: f64, y: f64, floor: f64) -> OpParams {
    let mut op = bore(3.0);
    if let OpParams::Bore { holes, .. } = &mut op {
        holes[0].xy = Point2::new(x, y);
        holes[0].floor_z = floor;
    }
    op
}

#[test]
fn a_yawed_bore_keeps_its_world_centre_even_with_an_opening_at_the_wrong_xy() {
    for decoy in [false, true] {
        let (world, mut h) = world();
        let rot = camcraft_app::geometry::quat_from_euler(0.0, 0.0, std::f64::consts::FRAC_PI_2);
        let at = Location {
            pos: Point3::new(0.0, 0.0, TOP),
            rot,
        };
        h.execute(
            &world,
            camcraft_app::commands::SetWcsOrigin::new(&world, at).expect("yaw"),
        );
        create(
            &world,
            &mut h,
            "B1",
            "EM-0400-2FL",
            bore_at(5.0, 0.0, FLOOR),
        );
        generate(&world, &mut h, "B1");
        if decoy {
            // World (0,5) becomes (5,0) in the planning frame. This
            // opening reaches the first level only.
            create(&world, &mut h, "B2", "EM-0400-2FL", bore_at(0.0, 5.0, 14.0));
            generate(&world, &mut h, "B2");
        }
        create(
            &world,
            &mut h,
            "P1",
            "EM-0400-2FL",
            only(waterline(pocket(true))),
        );
        let t = generate(&world, &mut h, "P1");
        let entry = t
            .moves
            .iter()
            .find(|m| m.kind == MoveKind::Plunge && (m.to.z - FLOOR).abs() < 1e-6)
            .expect("floor entry");
        assert!((entry.to.x - 5.0).hypot(entry.to.y) < 1e-6, "{entry:?}");
        let reports = |xy: &str, floor: &str| {
            t.notes.iter().any(|n| {
                n.contains(&format!("the milled hole at {xy} is 6.000 mm across"))
                    && n.contains(floor)
            })
        };
        assert!(reports("(5.000, 0.000)", "Z 12.000"), "{:?}", t.notes);
        if decoy {
            assert!(reports("(0.000, 5.000)", "Z 14.000"), "{:?}", t.notes);
        }
        let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
        assert!(
            sheet.contains("X 5.000  Y 0.000  to Z 12.000  hole D 6.000 by B1"),
            "{sheet}"
        );
    }
}

#[test]
fn pre_drilled_only_refuses_a_milled_hole_that_cannot_serve_the_floor() {
    for shallow in [true, false] {
        let op = if shallow {
            bore_at(5.0, 0.0, 14.0)
        } else {
            bore(2.05)
        };
        let (world, mut h) = world();
        let rot = camcraft_app::geometry::quat_from_euler(0.0, 0.0, std::f64::consts::FRAC_PI_2);
        let at = Location {
            pos: Point3::new(0.0, 0.0, TOP),
            rot,
        };
        h.execute(
            &world,
            camcraft_app::commands::SetWcsOrigin::new(&world, at).expect("yaw"),
        );
        create(&world, &mut h, "B1", "EM-0400-2FL", op);
        generate(&world, &mut h, "B1");
        create(
            &world,
            &mut h,
            "P1",
            "EM-0400-2FL",
            only(waterline(pocket(true))),
        );
        let why = GenerateOperation::new(&world, "P1")
            .err()
            .expect("refused")
            .to_string();
        assert!(
            why.contains("entry refused: pre-drilled only is on"),
            "{why}"
        );
        if shallow {
            assert!(why.contains("above this level at Z 12.000"), "{why}");
            assert!(
                why.contains("(5.000, 0.000)") && why.contains("6.000 mm across"),
                "{why}"
            );
        } else {
            assert!(why.contains("4.100 mm across"), "{why}");
        }
        let e = model::find_by_name(&world, "P1").expect("pocket");
        assert!(model::toolpath_of(&world, &e).is_none());
    }
}

#[test]
fn a_circular_cut_also_serves_a_pre_drilled_only_entry() {
    let (world, mut h) = world();
    let circular = OpParams::Circular {
        pass_start: Default::default(),
        links: Links::PLANAR,
        center: Point2::new(0.0, 0.0),
        radius: 3.0,
        vault: false,
        stepover: 1.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 1.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        tilt: None,
        picks: Default::default(),
    };
    create(&world, &mut h, "C1", "EM-0400-2FL", circular);
    generate(&world, &mut h, "C1");
    create(
        &world,
        &mut h,
        "P1",
        "EM-0400-2FL",
        only(waterline(pocket(true))),
    );
    let t = generate(&world, &mut h, "P1");
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR]);
    assert!(
        noted(&t, "the milled hole at (0.000, 0.000) is 6.000 mm across"),
        "{:?}",
        t.notes
    );
}

const PILOT: &str = "DR-0300";
const OPENER: &str = "EM-0600-4FL";
const ROUGHER: &str = "EM-0800-4FL";

fn roughing_job(pilot: bool) -> (World, History) {
    let (world, mut h) = world();
    for name in [PILOT, OPENER, ROUGHER] {
        let (_, tool) = catalog()
            .into_iter()
            .find(|(n, _)| *n == name)
            .expect("catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    if pilot {
        create(&world, &mut h, "D1", PILOT, drill(FLOOR, 1.5));
        generate(&world, &mut h, "D1");
    }
    create(&world, &mut h, "B1", OPENER, bore(4.6));
    generate(&world, &mut h, "B1");
    create(&world, &mut h, "P1", ROUGHER, only(waterline(pocket(true))));
    let t = generate(&world, &mut h, "P1");
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR]);
    assert!(
        noted(&t, "the milled hole at (0.000, 0.000) is 9.200 mm across"),
        "{:?}",
        t.notes
    );
    (world, h)
}

#[test]
fn the_sheet_reports_the_opener_with_and_without_a_pilot() {
    for pilot in [true, false] {
        let (world, _h) = roughing_job(pilot);
        let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
        let entries: Vec<_> = sheet.lines().filter(|l| l.contains("hole D ")).collect();
        assert_eq!(entries.len(), 1, "{sheet}");
        assert!(
            entries[0].contains("X 0.000  Y 0.000  to Z 12.000  hole D 9.200 by B1 (EM-0600-4FL)"),
            "{sheet}"
        );
    }
}

#[test]
fn the_sheet_reports_the_bore_when_the_wider_drill_only_reached_the_floor_at_its_tip() {
    let (world, mut h) = world();
    create(&world, &mut h, "D1", "DR-0600", drill(FLOOR, 3.0));
    generate(&world, &mut h, "D1");
    create(&world, &mut h, "B1", "EM-0400-2FL", bore(2.75));
    generate(&world, &mut h, "B1");
    create(
        &world,
        &mut h,
        "P1",
        "EM-0400-2FL",
        only(waterline(pocket(true))),
    );
    generate(&world, &mut h, "P1");
    let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
    assert!(
        sheet.contains("to Z 12.000  hole D 5.500 by B1 (EM-0400-2FL)"),
        "{sheet}"
    );
    assert!(
        !sheet.contains("to Z 12.000  hole D 6.000 by D1"),
        "{sheet}"
    );
}

#[test]
fn a_hole_drilled_small_and_opened_by_a_bore_above_the_bottom_is_not_open_below_that_depth() {
    // Decided at PR #6486: the D4 pilot is under the D4 tool plus clearance,
    // and the Bore opens D6 only down to Z 15 - above the floor at Z 12.
    // Below Z 15 the hole is the pilot's, not open at the milled width: the
    // floor level keeps its asked helix and the note names the limit.
    let (world, mut h) = world();
    create(&world, &mut h, "D1", "DR-0400", drill(FLOOR, 2.0));
    generate(&world, &mut h, "D1");
    create(&world, &mut h, "B1", "EM-0400-2FL", bore_at(0.0, 0.0, 15.0));
    generate(&world, &mut h, "B1");
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true));
    let t = generate(&world, &mut h, "P1");
    assert!(
        noted(
            &t,
            "the milled hole at (0.000, 0.000) is 6.000 mm across - stock and tip limit entry to Z 15.000"
        ),
        "{:?}",
        t.notes
    );
    assert!(
        first_entry_is_plunge(&t, 16.0),
        "the level above the limit still dives down the hole: {:?}",
        t.notes
    );
    assert!(
        !first_entry_is_plunge(&t, FLOOR),
        "below Z 15 the hole is not open: the floor is not entered down it"
    );
    assert!(helix_moves(&t) > 0, "the floor level keeps its asked helix");
}

#[test]
fn the_sheet_keeps_the_drilled_hole_when_the_milled_hole_is_too_narrow() {
    // Decided at PR #6486: a milled hole too narrow for the tool is not
    // reported first; the drilled hole the entry really goes down stays.
    // A D3 cutter opens D3.500 - narrower than the D4 pocket tool - so the
    // milled hole is skipped on width and the proved D6 drill (open to
    // Z 12, inside the 6.2 mm relief) is the entry the sheet reports.
    let (world, mut h) = world();
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0300-2FL").expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0300-2FL", tool).expect("tool"));
    create(&world, &mut h, "D1", "DR-0600", drill(10.0, 3.0));
    generate(&world, &mut h, "D1");
    create(&world, &mut h, "B1", "EM-0300-2FL", bore(1.75));
    generate(&world, &mut h, "B1");
    create(&world, &mut h, "P1", "EM-0400-2FL", waterline(pocket(true)));
    generate(&world, &mut h, "P1");
    let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
    assert!(
        sheet.contains("to Z 12.000  hole D 6.000 by D1 (DR-0600)"),
        "the too-narrow milled hole D 3.500 is not reported: {sheet}"
    );
    assert!(!sheet.contains("hole D 3.500"), "{sheet}");
}

#[test]
fn the_sheet_keeps_the_drilled_hole_when_the_milled_hole_is_not_open_to_the_entry_depth() {
    // Decided at PR #6486: the Bore opens D6 only to Z 15, above the entry
    // depth at Z 12; the milled hole is not proved open to it, so the
    // drilled hole (open to Z 10) stays reported.
    let (world, mut h) = world();
    create(&world, &mut h, "D1", "DR-0600", drill(10.0, 3.0));
    generate(&world, &mut h, "D1");
    create(&world, &mut h, "B1", "EM-0400-2FL", bore_at(0.0, 0.0, 15.0));
    generate(&world, &mut h, "B1");
    create(&world, &mut h, "P1", "EM-0400-2FL", waterline(pocket(true)));
    generate(&world, &mut h, "P1");
    let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
    assert!(
        sheet.contains("to Z 12.000  hole D 6.000 by D1 (DR-0600)"),
        "{sheet}"
    );
    assert!(!sheet.contains("by B1"), "the milled hole is not proved open to Z 12: {sheet}");
}

#[path = "milled_replay.rs"]
mod replay;

#[path = "milled_edits.rs"]
mod edits;
