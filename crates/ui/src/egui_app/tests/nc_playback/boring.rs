//! #2221. Provenance: a synthetic bar and Q3 cutter. The last rapid deliberately enters solid stock.
//! Gate map: covers ui::nc::setup, ui::egui_app::nc_setup, app::nc_sim::bore_edge and camcraft_sim::play_head.
use super::*;
use camcraft_app::commands::LoadMachine;
use camcraft_app::nc_sim::{NcFindingKind, playback};

// Gate map: covers ui::egui_app::panes::run, ui::egui_app::panes::gates,
// ui::egui_app::viewport_bar, ui::egui_app::display_menu and ui::state_visibility.
#[test]
fn restoring_paths_uses_the_same_switch_on_an_imported_mill() {
    use crate::egui_app::display_menu::playback as menu;
    let mut h = fixture(true, true);
    document_pass(&mut h);
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::CheckBox, "One move").is_none());
    assert!(menu::pick(&mut h.state_mut().state, menu::MOVE_PATH).is_none());
    h.state_mut().state.hidden_paths.push("Keep the document eyes".into());
    check_switches(&mut h.state_mut().state);
    check_display_row(&mut h);
}

// Gate map: covers ui::egui_app::display_menu.
fn check_display_row(h: &mut H) {
    use crate::egui_app::display_menu::TOOLPATHS;
    use egui::accesskit::Toggled;
    let prior = (h.state().state.show_all_paths, h.state().state.hidden_paths.clone());
    super::super::open_view_menu(h);
    for (expected, shown) in [(Toggled::False, true), (Toggled::True, false)] {
        let row = h.get_by_label(TOOLPATHS);
        assert_eq!(row.accesskit_node().toggled(), Some(expected));
        row.click();
        h.run_steps(3);
        let st = &h.state().state;
        assert_eq!(st.nc.play.as_ref().unwrap().scene.visible, shown);
        assert_eq!((st.show_all_paths, &st.hidden_paths), (prior.0, &prior.1));
    }
}

fn check_switches(st: &mut State) {
    use crate::egui_app::{display_menu::playback as menu, viewport_bar as bar};
    let prior = (st.show_all_paths, st.hidden_paths.clone(), st.sim.as_ref().unwrap().t, st.inspect.map.open);
    let check = |st: &State, expected| {
        assert_eq!(panes::toggled(Cmd::Paths, st), expected);
        assert_eq!(bar::is_active(st, bar::Nav::Paths), expected);
        assert_eq!(!st.nc.play.as_ref().unwrap().scene.kinds(st).is_empty(), expected);
        assert_eq!(
            (st.show_all_paths, &st.hidden_paths, st.sim.as_ref().unwrap().t, st.inspect.map.open),
            (prior.0, &prior.1, prior.2, prior.3)
        );
    };
    menu::pick(st, menu::HIDE_PATH);
    check(st, false);
    panes::run_cmd(Cmd::Paths, st);
    check(st, true);
    bar::act(st, bar::Nav::Paths);
    check(st, false);
    menu::pick(st, menu::HIDE_PATH);
    bar::act(st, bar::Nav::Paths);
    check(st, true);
    menu::pick(st, menu::CURRENT_PATH);
    assert!(!bar::is_active(st, bar::Nav::Paths));
    panes::run_cmd(Cmd::Paths, st);
    assert_eq!(st.inspect.paths, crate::play_inspect::Paths::Normal);
    check(st, true);
    panes::run_cmd(Cmd::Paths, st);
    check(st, false);
}

// Gate map: covers ui::egui_app::gcode_view::external, ui::egui_app::display_menu::playback.
fn check_one_move(h: &mut H) {
    use crate::egui_app::{display_menu::playback as menu, viewport_bar as bar};
    use crate::play_inspect::Paths;
    use egui::accesskit::Toggled;
    let before = &h.state().state;
    let snapshot = (before.history.revision(), before.doc_version, before.sim);
    let check = |h: &H, mode: Paths| {
        let st = &h.state().state;
        assert_eq!(st.inspect.paths, mode);
        assert!(st.inspect.map.open && st.inspect.map.full);
        assert_eq!((st.history.revision(), st.doc_version, st.sim), snapshot);
        for (label, on) in [("Paths", true), ("Current only", mode == Paths::Current), ("One move", mode == Paths::Move)] {
            let node = h.get_by_role_and_label(Role::CheckBox, label);
            assert_eq!(node.accesskit_node().toggled(), Some(if on { Toggled::True } else { Toggled::False }), "{label}");
        }
    };
    assert!(h.query_by_role_and_label(Role::CheckBox, "One move").is_none());
    menu::pick(&mut h.state_mut().state, menu::MOVE_PATH);
    h.run_steps(3);
    check(h, Paths::Move);
    for (label, mode) in
        [("Current only", Paths::Current), ("One move", Paths::Move), ("One move", Paths::Normal), ("One move", Paths::Move)]
    {
        h.get_by_role_and_label(Role::CheckBox, label).click();
        h.run_steps(3);
        check(h, mode);
    }
    bar::act(&mut h.state_mut().state, bar::Nav::Paths);
    h.run_steps(3);
    check(h, Paths::Normal);
    h.get_by_role_and_label(Role::CheckBox, "Paths").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::CheckBox, "One move").is_none());
}

#[test]
fn a_q3_edge_is_available_only_with_a_turning_reader_and_cuts_up_to_the_live_insert() {
    exercise_bore(false);
}

#[test]
fn a_fitted_lathe_body_can_be_restored_from_the_listing_without_changing_the_cut() {
    exercise_bore(true);
}

fn exercise_bore(fitted: bool) {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let stock = StockShape::Cylinder { diameter: 24.0, height: 26.0 };
    st.history.execute(&st.world, SetStock::new(&st.world, stock, Location::default()).expect("bar"));
    let (_, bar) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BR-1000").expect("R0.4 bar");
    st.history.execute(&st.world, AddTool::new(&st.world, "ID", bar).expect("T1"));
    st.history.execute(&st.world, SetWcsOrigin::new(&st.world, Location::default()).expect("G54"));
    st.history.execute(&st.world, LoadMachine::builtin(&st.world, "Lathe").expect("lathe"));
    if fitted {
        // The same displaced test holder and tool frame used by the tool editor.
        use camcraft_app::commands::SetToolBody;
        use camcraft_app::lathe_holder::LathePlacement;
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/lathe_holder_offset.step");
        let place = LathePlacement { radial: [0.0, 1.0, 0.0], along: [1.0, 0.0, 0.0], tip: [5.0, 10.0, 3.0] };
        st.history.execute(&st.world, SetToolBody::lathe_from_file(&st.world, "ID", &file, place).expect("fit a holder"));
    }
    let program =
        b"G21 G18 G99\nT0101\nG97 S1000 M3\nG0 X9. Z28.\nG1 Z6. F0.1\nG0 Z28.\nG0 X12.8\nG1 Z6. F0.1\nG0 X18.\nM5\nM30\n";
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 1000.0)).build_ui_state(frame, sh);
    drop_program(&mut h, Input("bore.nc".into(), Ok(program.to_vec())));
    let draft = h.state_mut().state.nc.setup.as_mut().expect("setup");
    if !playback::controls().any(|(name, _)| name == "fanuc-lathe") {
        assert!(draft.inputs.dialect.is_empty(), "a lathe without its reader must not suggest a mill");
        assert!(draft.opts.bore_edges.is_empty());
        assert!(!draft.ready());
        return;
    }
    draft.inputs.dialect = "fanuc-lathe".into();
    draft.inputs.initial_mm = Some([14.0, 0.0, 28.0]);
    h.run_steps(4);
    confirm(&mut h);
    assert!(!disabled(&h), "{}", painted(&h));
    h.get_by_role_and_label(Role::CheckBox, "T1 · Straight boring edge").click();
    h.run_steps(3);
    assert!(disabled(&h), "no cutting length may be assumed");
    let draft = h.state_mut().state.nc.setup.as_mut().expect("setup");
    let edge = draft.opts.bore_edges.get_mut(&1).expect("T1 edge");
    edge.length_mm = 3.0;
    edge.angle_deg = 15.0;
    h.run_steps(3);
    start(&mut h);
    h.get_by_role_and_label(Role::Button, "Path map").click();
    h.run_steps(4);
    assert!(h.state().state.inspect.map.open);
    h.get_by_role_and_label(Role::CheckBox, "Full travel").click();
    h.run_steps(3);
    assert!(h.state().state.inspect.map.full);
    check_map_layers(&mut h);
    check_one_move(&mut h);
    check_switches(&mut h.state_mut().state);
    h.get_by_role_and_label(Role::Button, "Close map").click();
    h.run_steps(3);
    assert!(!h.state().state.inspect.map.open);
    for expected in [false, true, false] {
        assert_eq!(h.state().state.nc.play.as_ref().expect("playback").scene.visible, expected);
        h.get_by_role_and_label(Role::CheckBox, "Paths").click();
        h.run_steps(3);
    }
    {
        use crate::egui_app::display_menu::playback as menu;
        use crate::play_inspect::{Paths, Tool};
        let st = &mut h.state_mut().state;
        menu::pick(st, menu::HIDE_PATH);
        menu::pick(st, menu::HIDDEN);
        assert!(!st.nc.play.as_ref().unwrap().scene.visible);
        h.run_steps(3);
        h.get_by_role_and_label(Role::CheckBox, "Paths").click();
        h.run_steps(3);
        assert_eq!(h.state().state.inspect.paths, Paths::Normal);
        if fitted {
            h.get_by_role_and_label(Role::CheckBox, "Tool body").click();
            h.run_steps(3);
            assert_eq!(h.state().state.inspect.tool, Tool::Complete);
            assert_eq!(h.state().state.nc.play.as_ref().unwrap().scene.insert_bodies, Some(true));
            h.get_by_role_and_label(Role::CheckBox, "Tool body").click();
            h.run_steps(3);
            let st = &mut h.state_mut().state;
            assert_eq!(st.nc.play.as_ref().unwrap().scene.insert_bodies, Some(false));
            menu::pick(st, menu::CLEAR_HOLDER);
            assert_eq!(st.nc.play.as_ref().unwrap().scene.insert_bodies, Some(true));
            assert_eq!(st.inspect.tool, Tool::ClearHolder);
        } else {
            assert_eq!(h.state().state.nc.play.as_ref().unwrap().scene.insert_bodies, None);
            assert!(h.query_by_role_and_label(Role::CheckBox, "Tool body").is_none());
        }
        let st = &mut h.state_mut().state;
        menu::pick(st, menu::RESET);
        assert_eq!(st.inspect.tool, Tool::Complete);
        assert!(!st.nc.play.as_ref().unwrap().scene.visible);
        menu::pick(st, menu::CURRENT_PATH);
        assert!(st.nc.play.as_ref().unwrap().scene.visible);
        assert_eq!(st.inspect.paths, Paths::Current);
        h.run_steps(3);
        for expected in [Paths::Normal, Paths::Current] {
            h.get_by_role_and_label(Role::CheckBox, "Current only").click();
            h.run_steps(3);
            assert_eq!(h.state().state.inspect.paths, expected);
            assert!(h.state().state.nc.play.as_ref().unwrap().scene.visible);
        }
    }
    check_active_guide(&mut h.state_mut().state);
    let play = h.state().state.nc.play.as_ref().expect("playback");
    assert!(play.report.notes.iter().any(|s| s.contains("3 mm boring edge at 15°")));
    assert!(play.report.findings.iter().any(|f| f.line == 9 && f.kind == NcFindingKind::RapidInStock));
    let script = play.script.clone();
    let k = script.segs.iter().position(|s| s.from.x == 6.4 && s.from.z == 28.0 && s.to.z == 6.0).expect("second cut");
    let t = |f: f64| script.cum[k - 1] + f * (script.cum[k] - script.cum[k - 1]);
    for (fraction, air) in [(0.25, false), (0.75, true), (0.25, false), (1.0, true)] {
        scrub(&mut h, t(fraction));
        let v = settled(&mut h.state_mut().state);
        let at = |r, z| v.stock.distance(Point3::new(r, 0.0, z));
        assert_eq!(at(5.0, 15.0) > 0.0, air, "gap at {fraction}");
        assert!(at(5.0, 4.0) < 0.0 && at(8.0, 15.0) < 0.0, "floor and bore wall");
    }
}

// Gate map: covers ui::egui_app::motion_panel and ui::play_inspect::map.
fn check_map_layers(h: &mut H) {
    use egui::accesskit::Toggled;
    assert!(h.query_by_label("Holder and fixture clearance unverified").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Next flag").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Previous flag").is_some());
    let playback = h.state().state.nc.play.as_ref().unwrap();
    let enter = playback.flags.timed.iter().find(|mark| mark.line == 9).expect("rapid flagged");
    assert_eq!(enter.risk, crate::nc::flags::Risk::Contact);
    let at = enter.time;
    let before = h.state().state.sim;
    let total = playback.script.total;
    {
        let st = &mut h.state_mut().state;
        // Exercise the clock independently of worker scheduling.
        let worker = st.field_play.take();
        let sim = st.sim.as_mut().unwrap();
        sim.t = at.next_down();
        sim.playing = true;
        st.nc.play.as_mut().unwrap().flags.pause = true;
        crate::play_precalc::advance_playhead(st, 1., total);
        assert_eq!(st.sim.unwrap().t, at);
        assert!(!st.sim.unwrap().playing);
        let p = st.nc.play.as_mut().unwrap();
        assert_eq!(p.line(at), Some(9));
        p.flags.pause = false;
        p.pin = None;
        st.sim = before;
        st.field_play = worker;
    }
    for enabled in [true, false] {
        h.get_by_role_and_label(Role::CheckBox, "Pause at flags").click();
        h.run_steps(3);
        assert_eq!(h.state().state.nc.play.as_ref().unwrap().flags.pause, enabled);
    }
    let before = &h.state().state;
    let snapshot = (before.sim, before.history.revision(), before.doc_version, before.inspect.paths);
    let visible = before.nc.play.as_ref().unwrap().scene.visible;
    for label in ["Feeds", "Rapids", "Points"] {
        for wanted in [Toggled::False, Toggled::True] {
            h.get_by_role_and_label(Role::CheckBox, label).click();
            h.run_steps(3);
            let node = h.get_by_role_and_label(Role::CheckBox, label);
            assert_eq!(node.accesskit_node().toggled(), Some(wanted), "{label}");
            let st = &h.state().state;
            assert_eq!((st.sim, st.history.revision(), st.doc_version, st.inspect.paths), snapshot);
            assert_eq!(st.nc.play.as_ref().unwrap().scene.visible, visible);
        }
    }
}

// Gate map: covers ui::play_inspect::active, ui::nc, ui::nc::scene,
// ui::egui_app::shell::simulation and ui::path_overlay.
fn check_active_guide(st: &mut State) {
    use crate::egui_app::display_menu::playback as menu;
    use crate::path_overlay::{shown_move_kinds, toolpath_overlay};
    crate::nc::jump(st, 4);
    assert!(shell::gcode_segment(st).is_some());
    menu::pick(st, menu::MOVE_PATH);
    for (n, rapid) in [(4, true), (8, false), (6, true)] {
        crate::nc::jump(st, n);
        let t = st.sim.unwrap().t;
        let play = st.nc.play.as_ref().unwrap();
        assert_eq!(play.line(t), Some(n));
        let (a, b) = play.segment(t).unwrap();
        let pts = toolpath_overlay(st).lines.flat();
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0][..3], a.map(|x| x as f32));
        assert_eq!(pts[1][..3], b.map(|x| x as f32));
        assert!(pts.iter().all(|v| crate::viewport::is_dashed(v) == rapid));
        assert_eq!(shown_move_kinds(st).len(), 1);
        assert!(shell::gcode_segment(st).is_none(), "no solid cursor over the isolated line");
    }
    let prior = st.sim;
    crate::nc::jump(st, 10);
    assert_eq!(prior, st.sim);
    assert!(toolpath_overlay(st).lines.is_empty() && shown_move_kinds(st).is_empty());
    crate::nc::jump(st, 6);
    assert!(!toolpath_overlay(st).lines.is_empty());
    menu::pick(st, menu::CURRENT_PATH);
    assert!(shell::gcode_segment(st).is_some());
}
