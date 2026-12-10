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
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: TOP, floor_z: FLOOR, through: false, stepped: false };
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
    let made = GenerateOperation::new(&world, "P1").map(|g| h.execute(&world, g)).map_err(|e| e.to_string());
    let e = model::find_by_name(&world, "P1").expect("op");
    let t = made.and_then(|()| model::toolpath_of(&world, &e).map(|t| t.path.clone()).ok_or_else(|| "no path".to_string()));
    (world, h, t)
}

#[test]
fn the_pocket_plunges_down_the_hole_that_a_bore_opened() {
    let (world, _h, t) = job_with_bore(Some(3.0), waterline(pocket(true)));
    let t = t.unwrap_or_else(|e| panic!("generates: {e}"));
    assert_eq!(helix_moves(&t), 0, "no helix: the opened hole serves each level");
    assert!(first_entry_is_plunge(&t, FLOOR));
    assert!(!noted(&t, "not used"), "the pilot under the opened hole is not named: {:?}", t.notes);
    // The first descent to each level is the straight plunge at the
    // hole's centre: the D4 disc is inside the D6 hole that the bore
    // opened. A later re-entry is on a column that this path cleared.
    assert!(first_entry_is_plunge(&t, 16.0));
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR]);
    let nc = std::env::temp_dir().join(format!("camcraft-milled-hole-{}.nc", std::process::id()));
    let text = posting::post_script(&world, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let at = lines.iter().rposition(|l| *l == "G01 X0. Y0. Z12. F200.").unwrap_or_else(|| panic!("no plunge to Z12 at X0 Y0\n{text}"));
    assert!(lines[at - 1].starts_with("G00 X0. Y0. Z") || lines[at - 1].starts_with("G01 X0. Y0. Z"), "{:?}", &lines[at.saturating_sub(2)..=at]);
}

#[test]
fn pre_drilled_only_is_served_by_the_opened_hole_and_refused_without_it() {
    let (_w, _h, t) = job_with_bore(Some(3.0), only(waterline(pocket(true))));
    let t = t.unwrap_or_else(|e| panic!("the opened hole serves: {e}"));
    assert_eq!(helix_moves(&t), 0);
    let (_w, _h, t) = job_with_bore(None, only(waterline(pocket(true))));
    let why = t.expect_err("the pilot alone is too narrow");
    assert!(why.contains("the drilled hole at (0.000, 0.000) is 4.000 mm across"), "{why}");
}

#[test]
fn a_bore_narrower_than_the_tool_plus_clearance_keeps_the_asked_helix_and_says_so() {
    let (_w, _h, t) = job_with_bore(Some(2.05), pocket(true));
    let t = t.unwrap_or_else(|e| panic!("generates: {e}"));
    assert!(helix_moves(&t) > 0, "the asked helix stands");
    assert!(noted(&t, "the milled hole at (0.000, 0.000) is 4.100 mm across"), "{:?}", t.notes);
    assert!(noted(&t, "the drilled hole at (0.000, 0.000) is 4.000 mm across"), "no proved hole: the pilot is named too");
}
