//! #8908: the height that each post states for the setup probe. The path starts
//! over all the stock of its setup, and none of the eight posts that write this probe
//! states a lower Z before the touch. At a new work offset they go across at the lift
//! height and then down (#9963). Siemens 840D has no lift to a safe Z of the machine, so
//! it refuses a new work offset inside one program (#10000). In the work offset of the
//! setup before it they go down to that height and then across at it (not Haas, where the
//! machine states its safe retract, or where there is no machine).
//! Gate map: covers app::operation::job, app::rest::standing_stock and app::posting.
//! Provenance: our own blocks, our own numbers.

use super::*;

/// Setup1: a block of 80 x 80 x 316 and a hole at (`hole_x`, 0) in its top. Setup2,
/// in the same hold: its own block of 60 x 90 x 290 from X-50 to X10, and the probe
/// at (-20, 0). The stock stands to 316 at X > 10. The stroke of the machine ends
/// at 336.55, so 25 over that stock is past it.
fn beside_a_high_side(hole_x: f64, machine: bool) -> (World, History) {
    beside_a_side([316.0, 290.0], hole_x, machine.then_some(LOW_CEILING))
}

/// The same with a side that is `side` high and a block of the probe that is `own`
/// high, on `machine`.
fn beside_a_side([side, own]: [f64; 2], hole_x: f64, machine: Option<&str>) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    block(&world, &mut h, "Setup1", [80.0, 80.0, side]);
    add_tool(&world, &mut h, "DR-0400");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(hole_x, 0.0), side, side - 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let at = camcraft_app::schema::Location { pos: Point3::new(-20.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 90.0, dz: own }, at).expect("its own block"));
    if let Some(name) = machine {
        let text = camcraft_app::posting::builtin_machine_text(name).expect("the machine");
        let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
        m.spindle_max = None; // the drill of Setup1 is faster
        h.execute(&world, LoadMachine::new(&world, "its.mch".into(), Some(m)).expect("mounts"));
    }
    (world, h)
}

fn post_with(world: &World, post: &str) -> Result<String, String> {
    let file = std::env::temp_dir().join(format!("camcraft-8908-way-{}-{post}.nc", std::process::id()));
    let out = posting::post_script(world, &file, builtin_post_text(post).expect("the post")).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&file);
    out.map(|p| p.program)
}

/// The eight posts that write this probe.
const EACH_POST: [&str; 8] = ["Fanuc", "Doosan DNM", "Siemens 840D", "Mazak", "Mach4", "LinuxCNC", "Tormach PathPilot", "Haas"];

/// What `post` writes from the start of the setup of the probe to its first touch,
/// with no comment and no block number.
fn approach(world: &World, post: &str) -> Vec<String> {
    let text = post_with(world, post).unwrap_or_else(|e| panic!("{post}: {e}"));
    let at = text.to_uppercase().find("SETUP: SETUP2").unwrap_or_else(|| panic!("{post}: no second setup"));
    let lines = text[at..].lines().skip(1).take_while(|l| !l.contains("G31") && !l.contains("G38") && !l.contains("MEAS"));
    let code = lines.filter(|l| !l.starts_with('(') && !l.starts_with(';')).map(|l| l.split(" (").next().unwrap_or(l));
    code.map(|l| l.split(' ').filter(|w| !(w.starts_with('N') && w[1..].chars().all(|c| c.is_ascii_digit()))).collect::<Vec<_>>().join(" ")).collect()
}

/// The posts that write the probe at a new work offset inside one program. Siemens 840D
/// refuses it, because it has no lift to a safe Z of the machine (#10000).
fn at_a_new_offset(world: &World) -> Vec<&'static str> {
    let why = post_with(world, "Siemens 840D").expect_err("no lift to a safe Z");
    assert!(why.contains("no lift to a machine safe Z"), "{why}");
    EACH_POST.into_iter().filter(|post| *post != "Siemens 840D").collect()
}

/// Each Z that the lines state in the work offset: a line that goes to a position
/// of the machine (`G53`, `G28`, `G30`) is the lift to the top, and is left out.
fn stated_z(lines: &[String]) -> Vec<f64> {
    let of_work = lines.iter().filter(|l| !l.split(' ').any(|w| matches!(w, "G53" | "G28" | "G30")));
    of_work.flat_map(|l| l.split(' ')).filter_map(|w| w.strip_prefix('Z')).filter_map(|z| z.parse().ok()).collect()
}

/// With no machine there is room, so the probe goes 25 over the high side, from a
/// hole at the probe point and from one over that side.
#[test]
fn with_room_the_probe_goes_over_the_stock_beside_its_way() {
    for hole_x in [-20.0, 30.0] {
        let (world, mut h) = beside_a_high_side(hole_x, false);
        assert_eq!(path_of(&world, &mut h), Ok((290.0, 316.0 + OVER)), "hole at {hole_x}");
        assert_eq!(posted_way(&world), ["G00 X-20. Y0.", "G00 G43 H01 Z341."]);
    }
}

/// The clearance of the operation is 315, and its path starts at 341, over the side
/// of 316. Before the first touch, no post states a height under the start of the
/// path, at a new work offset and in the one of before: `G43 H.. Z315.` was the first
/// height of Fanuc and Doosan DNM.
#[test]
fn no_post_states_a_height_under_the_start_of_the_path() {
    let (world, mut h) = beside_a_high_side(30.0, false);
    let mut bad = Vec::new();
    for same in [false, true] {
        if same {
            in_the_same_offset(&world, &mut h);
        }
        assert_eq!(path_of(&world, &mut h), Ok((290.0, 341.0)));
        for post in if same { EACH_POST.to_vec() } else { at_a_new_offset(&world) } {
            let way = approach(&world, post);
            let zs = stated_z(&way);
            if zs.is_empty() || zs.iter().any(|z| *z != 341.0) {
                bad.push(format!("{post}, same offset {same}: {zs:?} in {way:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The setup of the probe in the work offset of the setup before it.
fn in_the_same_offset(world: &World, h: &mut History) {
    h.execute(world, SetSetupWorkOffset::new(world, "Setup2", Some(0)).expect("G54"));
}

/// What brings the probe across, and at which height. At a new work offset the posts that
/// write it are at the lift height when they go across, and then go down over the touch (#9963). In the
/// same offset seven posts go down where the tool is, and then across at that height, over
/// the side of 316. So the height that they state first has to be over that side.
#[test]
fn a_probe_in_the_same_offset_goes_down_before_it_goes_across() {
    let (world, mut h) = beside_a_high_side(30.0, false);
    let down_first = |world: &World, posts: &[&'static str]| -> Vec<&str> {
        let first = |way: &[String], axis: char| way.iter().position(|l| !stated_z(std::slice::from_ref(l)).is_empty() && axis == 'Z' || axis == 'X' && l.contains(" X-20")).expect("the axis");
        posts.iter().copied().filter(|post| { let way = approach(world, post); first(&way, 'Z') < first(&way, 'X') }).collect()
    };
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 341.0)));
    assert!(down_first(&world, &at_a_new_offset(&world)).is_empty(), "G55 after G54");
    in_the_same_offset(&world, &mut h);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 341.0)));
    assert_eq!(down_first(&world, &EACH_POST), EACH_POST[..7], "G54 after G54");
    assert_eq!(posted_first(&world), ["G00 G43 H01 Z341.", "G00 X-20. Y0. Z341."]);
}

/// The first two rapids of the probe in the program of Fanuc.
fn posted_first(world: &World) -> Vec<String> {
    approach(world, "Fanuc").into_iter().filter(|l| l.starts_with("G00")).take(2).collect()
}

/// Haas goes across at the top of the machine, with no machine and where the machine states
/// its safe retract. A machine that states none (its Z stroke ends at 100) lifts with `G28`
/// at a new work offset, and Haas goes across at that height too, and then down (#9963).
/// In the offset of the setup before it, Haas goes down to the clearance where the tool is,
/// and then across at it, as Fanuc does.
#[test]
fn haas_with_no_stated_safe_retract_goes_down_first_only_in_the_same_offset() {
    let ends = |way: &[String], end: &[&str]| way.len() >= end.len() && way[way.len() - end.len()..] == *end;
    for machine in [false, true] {
        let (world, mut h) = beside_a_high_side(30.0, machine);
        clearance(&world, &mut h, 330.0);
        assert_eq!(path_of(&world, &mut h), Ok((290.0, 330.0)));
        let top = approach(&world, "Haas");
        assert!(ends(&top, &["G53 G0 Z0.", "G0 X-20. Y0.", "G0 X-20. Y0. Z330."]), "machine {machine}: {top:?}");
    }
    let (world, mut h) = beside_a_side([80.0, 54.0], 30.0, Some("LinuxCNC 3-axis"));
    clearance(&world, &mut h, 90.0);
    assert_eq!(path_of(&world, &mut h), Ok((54.0, 90.0)));
    let across = approach(&world, "Haas");
    assert!(ends(&across, &["G0 X-20. Y0.", "G0 X-20. Y0. Z90."]), "{across:?}");
    let (lift, tool) = (across.iter().rposition(|l| l == "G91 G28 Z0"), across.iter().position(|l| l.ends_with(" M6")));
    assert!(lift > tool && tool.is_some() && stated_z(&across) == [90.0] && !across.iter().any(|l| l.contains("G53")), "{across:?}");
    in_the_same_offset(&world, &mut h);
    assert_eq!(path_of(&world, &mut h), Ok((54.0, 90.0)));
    let down = approach(&world, "Haas");
    assert!(ends(&down, &["G0 Z90.", "G0 X-20. Y0. Z90."]) && !down.iter().any(|l| l.contains("G53")), "{down:?}");
}
