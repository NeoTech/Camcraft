//! #10249: an island whose outline is broken (a gap, a branch, a crossing) is a
//! wall for the cut of the window round it, as a clean island is (#10214).
//!
//! Each distance is read from the segments of the path to the lines of the
//! drawing. An open line that is no outline keeps the moves of today.
//! Gate map: covers app::operation (contour_sketch, contour_sketch_clear, stamp),
//! camcraft_geometry::sketch_chains (broken) and camcraft_motion::machining2d (contour_keep).
//! Provenance: our own tests over our own made-up drawings.

use super::*;
use camcraft_app::machining2d::Lead;

type Line = [f64; 4];

/// A square island from (75, 55) to (85, 65).
const SQUARE: [Line; 4] = [[75.0, 55.0, 85.0, 55.0], [85.0, 55.0, 85.0, 65.0], [85.0, 65.0, 75.0, 65.0], [75.0, 65.0, 75.0, 55.0]];

fn lines(layer: &str, all: &[Line]) -> String {
    all.iter().map(|[x, y, u, v]| format!("0\nLINE\n8\n{layer}\n10\n{x}\n20\n{y}\n11\n{u}\n21\n{v}\n")).collect()
}

/// The plate and its window of radius 14 at (80, 60), with `more` entities.
fn window(more: &str) -> String {
    plate(&HOLES[2..]).replace("0\nENDSEC\n0\nEOF\n", &format!("{more}0\nENDSEC\n0\nEOF\n"))
}

fn gap() -> Vec<Line> {
    let mut all = SQUARE;
    all[3][3] = 55.5;
    all.to_vec()
}

fn branch() -> Vec<Line> {
    let mut all = SQUARE.to_vec();
    all.push([85.0, 65.0, 87.0, 67.0]);
    all
}

fn bow_tie() -> Vec<Line> {
    vec![[75.0, 55.0, 85.0, 65.0], [85.0, 65.0, 85.0, 55.0], [85.0, 55.0, 75.0, 65.0], [75.0, 65.0, 75.0, 55.0]]
}

/// How near the axis of the tool comes to `all` in the stock, over each segment that cuts.
fn clearance(path: &Toolpath, all: &[Line]) -> f64 {
    let to_line = |[x, y]: [f64; 2], [a, b, c, d]: Line| {
        let (u, v) = (c - a, d - b);
        let t = (((x - a) * u + (y - b) * v) / (u * u + v * v)).clamp(0.0, 1.0);
        (a + t * u - x).hypot(b + t * v - y)
    };
    let mut near = f64::INFINITY;
    for (a, b) in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(0.0005)) {
        if a.z.min(b.z) > TOP { continue }
        // Steps of 0.05 mm at the most, so a crossing reads as nearly nothing.
        let n = ((b.x - a.x).hypot(b.y - a.y) / 0.05).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let p = [a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)];
            near = all.iter().map(|l| to_line(p, *l)).fold(near, f64::min);
        }
    }
    near
}

/// The islands that are no clean closed chain, each as entities and as lines to keep clear of.
fn broken() -> Vec<(&'static str, String, Vec<Line>)> {
    let on = |name, all: Vec<Line>| (name, lines("stays", &all), all);
    let mut side = SQUARE.to_vec();
    side.remove(3);
    let mut corners = SQUARE;
    for [x, y, u, v] in &mut corners {
        let (dx, dy) = ((*u - *x) * 0.03, (*v - *y) * 0.03);
        (*x, *y, *u, *v) = (*x + dx, *y + dy, *u - dx, *v - dy);
    }
    let two = lines("stays", &SQUARE[..2]) + &lines("notes", &SQUARE[2..]);
    vec![
        on("gap", gap()), on("branch", branch()), on("bow tie", bow_tie()), on("no side", side),
        on("open corners", corners.to_vec()), ("two layers", two, SQUARE.to_vec()),
    ]
}

/// The window alone, or its layer, cut on `side` in the drawing with `more`.
fn window_cut(tag: &str, more: &str, side: Side) -> Result<Toolpath, String> {
    cut(tag, &window(more), |_| (layers(&["holes"]), contour(side)))
}

#[test]
fn the_window_stays_clear_of_an_island_with_a_broken_outline() {
    let clean = window_cut("clean", &lines("stays", &SQUARE), Side::Inside).expect("room");
    for (name, dxf, all) in broken() {
        for side in [Side::Inside, Side::Auto] {
            let (_, world, mut h) = sheet(&format!("broken-{name}-{side:?}"), &window(&dxf));
            let path = made(&world, &mut h, one(&world, "holes", 14.0), contour(side)).unwrap_or_else(|e| panic!("{name}: {e}"));
            let near = clearance(&path, &all);
            assert!(near >= RADIUS - GRAZE, "{name}, {side:?}: the tool axis comes to {near:.3} mm of a line of the island");
            assert!(nearest(&path, ISLAND) >= 5.0, "{name}, {side:?}: the tool goes into the island");
            assert!(round(&path, 80.0, 14.0) > 0, "{name}, {side:?}: the window is not cut");
            posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
    // The island with a gap is read as the same island without it.
    let same = window_cut("gap", &lines("stays", &gap()), Side::Inside).expect("room");
    assert_eq!(same.moves, clean.moves);
}

#[test]
fn each_entry_lead_and_tab_stays_clear_of_a_broken_island() {
    for arm in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
        for how in [Lead::None, Lead::Linear { length: 6.0 }, Lead::Arc { radius: 3.0 }] {
            for (name, dxf, all) in broken() {
                let path = cut(&format!("arm-{name}-{arm:?}-{how:?}"), &window(&dxf), |_| {
                    let mut params = contour(Side::Inside);
                    if let OpParams::Contour { entry, lead, stepdown, tab_count, tab_width, tab_height, .. } = &mut params {
                        (*entry, *lead, *stepdown, *tab_count, *tab_width, *tab_height) = (arm, how, 2.0, 2, 3.0, 1.0);
                    }
                    (layers(&["holes"]), params)
                }).unwrap_or_else(|e| panic!("{name}, {arm:?}, {how:?}: {e}"));
                let near = clearance(&path, &all);
                assert!(near >= RADIUS - GRAZE, "{name}, {arm:?}, {how:?}: the tool axis comes to {near:.3} mm of a line of the island");
            }
        }
    }
}

#[test]
fn a_window_with_no_room_refuses_and_names_the_fault_and_its_place() {
    // The corners stand 1.4 mm from the wall of the window, and the tool is 3 mm wide.
    let big = |all: &[Line]| -> Vec<Line> { all.iter().map(|l| [80.0 + (l[0] - 80.0) * 1.78, 60.0 + (l[1] - 60.0) * 1.78, 80.0 + (l[2] - 80.0) * 1.78, 60.0 + (l[3] - 60.0) * 1.78]).collect() };
    for (name, all, fault) in [
        ("gap", gap(), "it is open at X71.100 Y51.100, by a gap of 0.890 mm"),
        ("branch", branch(), "at X88.900 Y68.900 3 curve ends meet"),
        ("bow", bow_tie(), "at X80.000 Y60.000 the outline crosses or touches itself"),
    ] {
        let why = window_cut(&format!("tight-{name}"), &lines("stays", &big(&all)), Side::Inside).expect_err("no room");
        for text in ["broken outline on layer 'stays'", "not picked", fault, "repair that outline", "smaller tool"] {
            assert!(why.contains(text), "{name}: '{text}' is not in: {why}");
        }
    }
    let two = lines("stays", &big(&SQUARE[..2])) + &lines("notes", &big(&SQUARE[2..]));
    let why = window_cut("tight-layers", &two, Side::Inside).expect_err("no room");
    assert!(why.contains("its lines go on on a different layer"), "{why}");
}

/// Lines that stand in the window and are no outline.
fn open_lines() -> Vec<(&'static str, String)> {
    let on = |name, all: &[Line]| (name, lines("notes", all));
    vec![
        on("centre lines past the rim", &[[62.0, 60.0, 98.0, 60.0], [80.0, 42.0, 80.0, 78.0]]),
        on("a centre mark from the middle", &[[80.0, 60.0, 84.0, 60.0], [80.0, 60.0, 76.0, 60.0], [80.0, 60.0, 80.0, 64.0], [80.0, 60.0, 80.0, 56.0]]),
        on("a radius with an open arrowhead", &[[80.0, 60.0, 94.0, 60.0], [94.0, 60.0, 91.5, 60.4], [94.0, 60.0, 91.5, 59.6]]),
        on("a leader", &[[80.0, 60.0, 86.0, 66.0], [86.0, 66.0, 100.0, 66.0]]),
        on("hatch lines from rim to rim", &[[66.0, 60.0, 94.0, 60.0], [70.202, 50.0, 89.798, 50.0], [70.202, 70.0, 89.798, 70.0]]),
        ("one line on two layers", lines("notes", &[[74.0, 60.0, 86.0, 60.0]]) + &lines("more", &[[74.0, 60.0, 80.0, 60.0], [80.0, 60.0, 86.0, 60.0]])),
    ]
}

#[test]
fn an_open_line_in_the_window_keeps_the_moves_of_today() {
    let alone = window_cut("alone", "", Side::Inside).expect("a window");
    assert!(nearest(&alone, ISLAND) < 1.0, "the entry of an empty window is in its middle");
    for (name, dxf) in open_lines() {
        let path = window_cut(&format!("line-{name}"), &dxf, Side::Inside).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(path.moves, alone.moves, "{name}");
    }
}

#[test]
fn an_open_line_that_is_picked_too_is_cut_and_is_no_wall() {
    // Three sides of a square, picked by themselves: the cut goes along them.
    let dxf = window(&lines("stays", &SQUARE[..3]));
    let (_, world, mut h) = sheet("picked", &dxf);
    let (_, sk) = sketch::find(&world, "plate").expect("plate");
    let run_of = sk.data.chains().open[0].id;
    let mut src = one(&world, "holes", 14.0);
    if let SrcRef::Selection(items) = &mut src {
        items.push(GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(run_of) });
    }
    let path = made(&world, &mut h, src, contour(Side::Auto)).expect("both are cut");
    let alone = window_cut("picked-alone", "", Side::Auto).expect("a window");
    assert!(alone.moves.iter().all(|m| path.moves.iter().any(|n| n.to == m.to)), "the window has other moves");
}

/// The plate cut on its outside in a drawing with `more`.
fn plate_cut(tag: &str, more: &str) -> Result<Toolpath, String> {
    cut(tag, &window(more), |_| (layers(&["cut"]), contour(Side::Outside)))
}

#[test]
fn an_outside_cut_stays_clear_of_a_broken_part_and_a_broken_frame() {
    let alone = plate_cut("plate", "").expect("a plate");
    // The frame is open at one corner, and the leads of the plate stay in it.
    let frame = [[10.0, 10.0, 150.0, 10.0], [150.0, 10.0, 150.0, 110.0], [150.0, 110.0, 10.0, 110.0], [10.0, 110.0, 10.0, 10.6]];
    assert_eq!(plate_cut("frame", &lines("sheet", &frame)).expect("room in the frame").moves, alone.moves);
    // The same frame 2 mm off the plate leaves no room for a 3 mm tool.
    let near = [[18.0, 18.0, 142.0, 18.0], [142.0, 18.0, 142.0, 102.0], [142.0, 102.0, 18.0, 102.0], [18.0, 102.0, 18.0, 18.6]];
    let why = plate_cut("near", &lines("sheet", &near)).expect_err("no room");
    assert!(why.contains("broken outline on layer 'sheet'"), "{why}");
    // A dimension of the plate, with its lines from the corners.
    let dimension = [[20.0, 19.0, 20.0, 8.0], [140.0, 19.0, 140.0, 8.0], [20.0, 10.0, 140.0, 10.0]];
    assert_eq!(plate_cut("dimension", &lines("notes", &dimension)).expect("a plate").moves, alone.moves);
}

#[test]
fn the_wall_of_the_cut_drawn_again_with_a_gap_is_no_wall() {
    let alone = plate_cut("own-alone", "").expect("a plate");
    let again = [[20.0, 20.0, 140.0, 20.0], [140.0, 20.0, 140.0, 100.0], [140.0, 100.0, 20.0, 100.0], [20.0, 100.0, 20.0, 20.4]];
    assert_eq!(plate_cut("own", &lines("copy", &again)).expect("a plate").moves, alone.moves);
    let window_alone = window_cut("rim-alone", "", Side::Inside).expect("a window");
    let rim = "0\nARC\n8\ncopy\n10\n80\n20\n60\n40\n14\n50\n2\n51\n0\n";
    assert_eq!(window_cut("rim", rim, Side::Inside).expect("a window").moves, window_alone.moves);
}

#[test]
fn the_window_stays_clear_of_a_broken_island_beside_a_do_not_touch_item() {
    for (name, dxf, all) in broken() {
        let (_, world, mut h) = sheet(&format!("guard-{name}"), &window(&dxf));
        guarded(&world, &mut h);
        let op = model::find_by_name(&world, "Cut").expect("op");
        let near = clearance(&model::toolpath_of(&world, &op).expect("toolpath").path, &all);
        assert!(near >= RADIUS - GRAZE, "{name}: the tool axis comes to {near:.3} mm of a line of the island");
    }
}

#[test]
fn a_saved_path_through_a_broken_island_reads_stale_and_a_saved_hole_beside_it_stays() {
    // Saved with their paths on the code of e46a2d84b7, before #10249. Never record them again.
    let world = saved("e46a2d8_broken_window");
    let op = model::find_by_name(&world, "Cut").expect("op");
    assert!(nearest(&model::toolpath_of(&world, &op).expect("the old cache").path, ISLAND) < 1.0, "the old path goes through the island");
    assert_eq!(operation::status_of(&world, &op), OpStatus::Stale);
    let why = posting::post_setup_unwritten(&world).expect_err("an old path never posts");
    assert!(why.contains("regenerate before posting"), "{why}");

    let world = saved("e46a2d8_broken_hole");
    let op = model::find_by_name(&world, "Cut").expect("op");
    assert_eq!(operation::status_of(&world, &op), OpStatus::Ok, "no outline is in the way of this hole");
}

/// The four sides of a box, each `gap / sqrt(2)` short of its two corners, so each corner is open by `gap`.
fn loose_box([x0, y0, x1, y1]: Line, gap: f64) -> Vec<Line> {
    let s = gap * std::f64::consts::FRAC_1_SQRT_2;
    vec![[x0 + s, y0, x1 - s, y0], [x1, y0 + s, x1, y1 - s], [x1 - s, y1, x0 + s, y1], [x0, y1 - s, x0, y0 + s]]
}

#[test]
fn an_outside_cut_beside_or_in_an_outline_with_open_corners_keeps_clear_or_refuses() {
    let sheet_of = |part: Line, all: &[Line]| {
        let [a, b, c, d] = part;
        let part = lines("part", &[[a, b, c, b], [c, b, c, d], [c, d, a, d], [a, d, a, b]]);
        plate(&[]).replace("0\nLWPOLYLINE\n8\ncut\n", "0\nLWPOLYLINE\n8\nfar\n").replace("\n10\n20\n20\n20\n10\n140\n20\n20\n10\n140\n20\n100\n10\n20\n20\n100\n", "\n10\n400\n20\n400\n10\n440\n20\n400\n10\n440\n20\n440\n10\n400\n20\n440\n")
            .replace("0\nENDSEC\n0\nEOF\n", &format!("{part}{}0\nENDSEC\n0\nEOF\n", lines("stays", all)))
    };
    let mut cut_rows = 0;
    for room in [1.0, 3.0, 4.5, 6.0, 9.0, 12.0] {
        for gap in [0.05, 2.0] {
            let rows = [
                ("in the window", [50.0 + room, 40.0 + room, 110.0, 90.0], loose_box([50.0, 40.0, 150.0, 120.0], gap)),
                ("beside the first part", [80.0 + room, 20.0, 140.0 + room, 90.0], loose_box([20.0, 20.0, 80.0, 90.0], gap)),
            ];
            for (place, part, all) in rows {
                for how in [Lead::Linear { length: 8.0 }, Lead::Arc { radius: 8.0 }, Lead::None] {
                    let tag = format!("{place}, room {room}, gap {gap}, {how:?}");
                    let made = cut(&format!("loose-{room}-{gap}"), &sheet_of(part, &all), |_| {
                        let mut params = contour(Side::Outside);
                        if let OpParams::Contour { lead, .. } = &mut params { *lead = how; }
                        (layers(&["part"]), params)
                    });
                    match made {
                        Ok(path) => {
                            let near = clearance(&path, &all);
                            assert!(near >= RADIUS - GRAZE, "{tag}: the tool axis comes to {near:.3} mm of the outline");
                            cut_rows += 1;
                        }
                        Err(why) => {
                            assert!(room < 2.0 * RADIUS + 0.1, "{tag}: there is room: {why}");
                            assert!(why.contains("broken outline on layer 'stays'"), "{tag}: {why}");
                        }
                    }
                }
            }
        }
    }
    assert!(cut_rows >= 48, "{cut_rows} rows are cut");
}

/// A clean island that is larger than the tool, and the second dive of the last pass in it.
#[test]
fn a_dive_that_starts_and_ends_in_a_large_clean_island_is_seen() {
    let island = [79.52, 62.72, 3.9];
    let run = |tag: &str, rings: &[(&str, [f64; 3])]| cut(tag, &plate(rings), |_| {
        let mut params = contour(Side::Auto);
        if let OpParams::Contour { entry, stepdown, tab_count, tab_width, tab_height, .. } = &mut params {
            (*entry, *stepdown, *tab_count, *tab_width, *tab_height) = (Entry3D::Ramp, 2.0, 3, 3.0, 1.0);
        }
        (layers(&["holes"]), params)
    }).expect("there is room");
    let window = ("holes", [80.0, 60.0, 16.2]);
    let alone = run("dive-alone", &[window]);
    assert!(nearest(&alone, island) < island[2] - RADIUS, "the case shows nothing");
    let near = nearest(&run("dive", &[window, ("stays", island)]), island);
    assert!(near >= island[2] + RADIUS - GRAZE, "the tool axis comes to {near:.3} mm of the centre of the island");
}
