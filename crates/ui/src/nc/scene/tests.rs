//! #2221 frame counters for an NC program with no document operation.
//! Provenance: CamCraft's NC parser, CL renderer and turning body axes.
//! Gate map: covers ui::nc::scene, ui::path_overlay, ui::egui_app::world.

use camcraft_app::commands::{SetStock, SetWcsOrigin, color_vision::color_vision_set};
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::nc_sim::playback;
use camcraft_app::schema::{ColorVision, Location};
use camcraft_app::stock::StockShape;

use super::*;
use crate::viewport::TOOL_INSERT_CLASS;

fn counts<T>(f: impl FnOnce() -> T) -> (T, [u32; 3]) {
    let (out, costs) = crate::frame_cost::record(f);
    let names = ["nc/scene", "nc/scene.paths", "nc/scene.pose"];
    (out, names.map(|n| costs.iter().find(|c| c.name == n).map_or(0, |c| c.count)))
}

#[test]
fn a_catalog_station_draws_once_then_only_the_changed_input_rebuilds() {
    let mut state = State::new();
    let shape = StockShape::Box { dx: 12.0, dy: 10.0, dz: 4.0 };
    let bottom = Location { pos: Point3::new(0.0, 0.0, -8.0), rot: IDENTITY_Q };
    let origin = Location { pos: Point3::ZERO, rot: IDENTITY_Q };
    state.history.execute(&state.world, SetStock::new(&state.world, shape, bottom).expect("stock"));
    state.history.execute(&state.world, SetWcsOrigin::new(&state.world, origin).expect("G54"));
    let code = "G21 G17 G90 G94 G54\nT97 M6\nS8000 M3\nG0 X-10 Y0 Z0\nG1 Z-6 F600\nG1 X10\nG0 Z0\nM5\nM30\n";
    let mut setup = Setup::new(&state, "slot.nc".into(), code.into());
    setup.inputs.dialect = "rs274".into();
    setup.refresh(&state);
    let mill = setup.choices.iter().position(|row| row.label == "Catalog · EM-0400-2FL").expect("catalog");
    setup.selected.insert(97, mill);
    setup.remap(&state);
    setup.opts.initial_position_known = true;
    let program = setup.program.as_ref().expect("program");
    let run = playback::run(&state.world, program, &setup.opts, 4096.0).expect("playback");
    let start = run.script.at(0.0);
    let ((scene, lines, tris), builds) = counts(|| {
        let scene = Scene::new(&state, &setup, &run);
        let lines = scene.overlay(&state).lines.flat();
        let tris = scene.posed(start).expect("catalog tool");
        (scene, lines, tris)
    });
    assert_eq!(builds, [1, 1, 1]);
    assert_eq!(scene.tools.len(), 1);
    assert!(scene.kinds(&state).contains(&MoveKind::Feed));
    assert!(scene.kinds(&state).contains(&MoveKind::Rapid));
    assert!(!tris.is_empty());
    let (_, materials) = scene.posed_part(start).expect("painted tool");
    assert_eq!(materials.len(), tris.len() * 3);
    assert!(materials.contains(&TOOL_INSERT_CLASS));
    assert!(materials.contains(&crate::viewport::TOOL_HOLDER_CLASS));
    assert!(lines.iter().any(|v| v[..3] == [10.0, 0.0, -6.0]));

    let redraw = |state: &State, at| counts(|| (scene.overlay(state).lines.flat(), scene.posed(at).expect("tool")));
    let (same, builds) = redraw(&state, start);
    assert_eq!(builds, [0, 0, 0]);
    assert_eq!(same, (lines, tris.clone()));

    color_vision_set(&mut state.session_prefs, ColorVision::Tritan);
    assert_eq!(redraw(&state, start).1, [0, 1, 0]);
    let end = run.script.at(run.script.total);
    let ((_, moved), builds) = redraw(&state, end);
    assert_eq!(builds, [0, 0, 1]);
    assert_ne!(moved, tris);
    assert_eq!(redraw(&state, end).1, [0, 0, 0]);
}

#[test]
fn current_paths_follow_the_counterbore_pilot_then_the_mill_and_keep_the_live_block() {
    use crate::path_overlay::{shown_move_kinds, toolpath_overlay};
    let mut state = State::new();
    let shape = StockShape::Box { dx: 32.0, dy: 24.0, dz: 12.0 };
    let bottom = Location { pos: Point3::new(0.0, 0.0, -12.0), rot: IDENTITY_Q };
    state.history.execute(&state.world, SetStock::new(&state.world, shape, bottom).expect("stock"));
    state.history.execute(&state.world, SetWcsOrigin::new(&state.world, Location::default()).expect("G54"));
    let code = "G21 G17 G90 G94 G54\nT97 M6\nS2000 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-4 R2 F200\nG80\nM5\n\
                T98 M6\nS8000 M3\nG0 X-8 Y8 Z3\nG1 Z-1 F600\nG1 X8\nG0 Z5\nM5\nM30\n";
    let mut setup = Setup::new(&state, "two.nc".into(), code.into());
    setup.inputs.dialect = "rs274".into();
    setup.refresh(&state);
    for (number, name) in [(97, "Catalog · EM-1000-4FL"), (98, "Catalog · EM-0400-2FL")] {
        let index = setup.choices.iter().position(|row| row.label == name).expect("catalog");
        setup.selected.insert(number, index);
    }
    setup.remap(&state);
    let tool = &mut setup.opts.library[0].tool;
    tool.kind = ToolKind::Counterbore;
    tool.tip_diameter = 6.0;
    tool.width = 3.0;
    setup.opts.initial_position_known = true;
    let program = setup.program.as_ref().expect("program");
    let run = playback::run(&state.world, program, &setup.opts, 4096.0).expect("playback");
    assert_eq!(run.path_indices, [0, 0, 1]);
    let starts = camcraft_app::sim::OpStarts::of(&run.script);
    let middle = (starts.as_slice()[1].1 + starts.as_slice()[2].1) * 0.5;
    let total = run.script.total;
    crate::nc::publish(&mut state, setup, Ok(run));
    let draw = |state: &State| counts(|| (toolpath_overlay(state).lines.flat(), shown_move_kinds(state)));
    let ((all, kinds), builds) = draw(&state);
    assert_eq!(builds, [0, 1, 0]);
    assert_eq!(kinds, KEY_ORDER);
    state.inspect.paths = Paths::Current;
    let ((first, kinds), builds) = draw(&state);
    assert_eq!(kinds, [MoveKind::Plunge, MoveKind::Rapid]);
    assert!(!first.is_empty() && first.len() < all.len());
    assert_eq!(builds, [0, 1, 0]);
    state.sim.as_mut().expect("play").t = middle;
    assert_eq!(draw(&state), ((first, kinds), [0, 0, 0]));
    state.sim.as_mut().expect("play").t = total;
    let ((last, kinds), builds) = draw(&state);
    assert_eq!(kinds, [MoveKind::Feed, MoveKind::Rapid]);
    assert!(last.iter().any(|v| v[..3] == [8.0, 8.0, -1.0]));
    assert_eq!(builds, [0, 1, 0]);
    assert_eq!(draw(&state).1, [0, 0, 0]);
    let segment = state.nc.play.as_ref().expect("NC").segment(total).expect("live block");
    state.inspect.paths = Paths::Hidden;
    assert_eq!(draw(&state), ((Vec::new(), Vec::new()), [0, 0, 0]));
    assert_eq!(state.nc.play.as_ref().expect("NC").segment(total), Some(segment));
    state.inspect.paths = Paths::Current;
    state.nc.play.as_mut().expect("NC").scene.visible = false;
    assert_eq!(draw(&state), ((Vec::new(), Vec::new()), [0, 0, 0]));
    state.nc.play.as_mut().expect("NC").scene.visible = true;
    assert_eq!(draw(&state), ((last, kinds), [0, 0, 0]));
    state.inspect.paths = Paths::Normal;
    assert_eq!(draw(&state).0.0, all);
}

#[test]
fn the_same_station_and_tip_in_a_reversed_section_repose_the_turning_body() {
    let face = Triangle::new(Point3::ZERO, Point3::new(2.0, 0.0, 0.0), Point3::new(0.0, 0.0, 3.0));
    let mut scene = Scene {
        visible: true,
        insert_bodies: Some(true),
        paths: Vec::new(),
        kinds: [false; 3],
        drawing: Mutex::default(),
        tools: BTreeMap::from([(97, Mesh::Lathe { tris: Arc::from([face]), classes: Arc::from([TOOL_INSERT_CLASS; 3]) })]),
        operations: vec![
            Mount { station: 97, path: 0, sign: [1.0; 3], shift: [0.0; 3] },
            Mount { station: 97, path: 1, sign: [-1.0, 1.0, -1.0], shift: [-0.8, 0.0, -0.8] },
            Mount { station: 98, path: 2, sign: [1.0; 3], shift: [0.0; 3] },
        ],
        noses: BTreeMap::from([(97, nose_circle(0.8))]),
        last: Mutex::default(),
    };
    let mut frame = camcraft_app::sim::Script::default().at(0.0);
    frame.pos = Point3::new(10.0, 4.0, 7.0);
    frame.op = Some(0);
    let front = scene.posed(frame).expect("front")[0];
    assert_eq!(&*scene.posed_part(frame).expect("insert shading").1, &[TOOL_INSERT_CLASS; 3]);
    assert_eq!(front.a, frame.pos);
    assert_eq!(front.b, Point3::new(12.0, 4.0, 7.0));
    assert_eq!(front.c, Point3::new(10.0, 4.0, 10.0));
    frame.op = Some(1);
    let (back, builds) = counts(|| scene.posed(frame).expect("back")[0]);
    assert_eq!(builds, [0, 0, 1]);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(back.a.x, 9.2) && close(back.a.z, 6.2));
    assert!(close(back.b.x, 7.2) && close(back.b.z, 6.2));
    assert!(close(back.c.x, 9.2) && close(back.c.z, 3.2));
    let mut count = 0;
    scene.nose(frame, |p, _| {
        count += 1;
        assert!(close((p[0] - back.a.x).hypot(p[2] - back.a.z), 0.8));
    });
    assert!(count > 3);
    assert_eq!(counts(|| scene.posed(frame)).1, [0, 0, 0]);
    let profile = camcraft_app::stock_sim::LatheProfile::BoreEdge { radius: 0.8, length: 3.0, angle: 0.0 };
    scene.noses.insert(97, edge_outline(profile).expect("rounded segment"));
    scene.insert_bodies = Some(false);
    assert!(scene.posed(frame).is_none(), "hide the bar even when its pose is cached");
    let mut pts = Vec::new();
    scene.nose(frame, |p, _| pts.push(p));
    assert!(pts.iter().any(|p| close(p[0], 9.2 + 3.8) && close(p[2], 6.2)), "edge follows reversed X");
    assert!(pts.iter().any(|p| close(p[0], 9.2 - 0.8) && close(p[2], 6.2)), "nose still visible");
    scene.insert_bodies = Some(true);
    assert_eq!(scene.posed(frame).expect("show holder")[0], back);
    frame.op = Some(2);
    assert!(scene.posed(frame).is_none(), "no body must never reuse the preceding insert");
}
