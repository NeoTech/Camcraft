//! #2221 cursor and tool menu invariants. Provenance: our own NC fixtures.
use super::*;

#[test]
fn an_nc_hover_names_playback_and_keeps_the_document_intact() {
    let mut h = fixture(true, false);
    h.input_mut().hovered_files.push(egui::HoveredFile { path: Some("lathe.NC".into()), ..Default::default() });
    h.run_steps(3);
    let text = painted(&h);
    assert!(text.contains("Drop to open G-code"), "{text}");
    assert!(!text.contains("Drop to import model"));
    assert!(h.state().state.nc.setup.is_none());
}

#[test]
fn unchanged_frames_do_not_parse_or_bind_again() {
    let mut h = fixture(true, true);
    open(&mut h);
    let reads = |h: &H| h.state().state.nc.setup.as_ref().expect("NC setup").reads;
    assert_eq!(reads(&h), (1, 1));
    h.run_steps(5);
    assert_eq!(reads(&h), (1, 1));
    choices(&mut h);
    choose(&mut h, "Document · Shop mill");
    assert_eq!(reads(&h), (1, 2), "a tool change rebinds the parsed file");
    h.state_mut().state.nc.setup.as_mut().expect("setup").inputs.initial_mm = Some([0.0, 0.0, 4.0]);
    h.run_steps(4);
    assert_eq!(reads(&h), (2, 3), "a changed input rebuilds once");
}

#[test]
fn a_different_tool_never_inherits_the_previous_edge() {
    let mut h = fixture(true, false);
    open(&mut h);
    choices(&mut h);
    choose(&mut h, "Document · Shop mill");
    let setup = h.state_mut().state.nc.setup.as_mut().expect("setup");
    assert!(setup.opts.bore_edges.is_empty());
    setup.opts.bore_edges.insert(97, camcraft_app::nc_sim::BoreEdge { length_mm: 3.0, angle_deg: 15.0 });
    assert!(setup.edge_problem().is_some(), "a mill cannot take a boring edge");
    choices(&mut h);
    choose(&mut h, "Catalog · EM-0400-2FL");
    let setup = h.state().state.nc.setup.as_ref().expect("setup");
    assert!(setup.opts.bore_edges.is_empty());
    assert!(setup.edge_problem().is_none());
}

#[test]
fn a_new_library_keeps_the_catalog_tool_and_forgets_the_replaced_row() {
    let mut h = fixture(true, false);
    open(&mut h);
    choices(&mut h);
    choose(&mut h, "Catalog · EM-0400-2FL");
    let contents = wider_library();
    crate::nc::load_library(&mut h.state_mut().state, &contents).expect("add the library");
    h.run_steps(3);
    let setup = h.state().state.nc.setup.as_ref().expect("setup");
    assert!(setup.mapped.get(97).expect("catalog row").name.contains(MILL));
    choices(&mut h);
    choose(&mut h, "Library · Shop mill");
    assert!(h.state().state.nc.setup.as_ref().expect("setup").mapped.get(97).expect("library").name.contains("Library"));
    crate::nc::load_library(&mut h.state_mut().state, &contents).expect("replace the library");
    h.run_steps(3);
    assert!(h.state().state.nc.setup.as_ref().expect("setup").mapped.get(97).is_none());
    assert!(disabled(&h));
}

#[test]
fn replacing_a_library_does_not_silently_restore_the_document_station() {
    let mut h = fixture(true, false);
    let program = PASS.replace("T97", "T1");
    drop_program(&mut h, Input("override.nc".into(), Ok(program.into_bytes())));
    let text = wider_library();
    crate::nc::load_library(&mut h.state_mut().state, &text).expect("first library");
    h.run_steps(2);
    h.get_by_role_and_label(Role::ComboBox, "T1").click();
    h.run_steps(3);
    choose(&mut h, "Library · Shop mill");
    confirm(&mut h);
    assert!(!disabled(&h));
    crate::nc::load_library(&mut h.state_mut().state, &text).expect("replacement library");
    h.run_steps(3);
    assert!(disabled(&h));
    let setup = h.state().state.nc.setup.as_ref().expect("draft");
    assert_eq!(setup.stations[0].active, None);
    assert!(setup.problem.as_deref().is_some_and(|why| why.contains("T1")));
    h.get_by_role_and_label(Role::ComboBox, "T1").click();
    h.run_steps(3);
    choose(&mut h, "Document · Shop mill");
    assert!(!disabled(&h));
}

#[test]
fn clicking_a_row_uses_the_original_line_and_non_motion_blocks_never_acquire_a_path() {
    let mut h = fixture(true, false);
    document_pass(&mut h);
    let st = &mut h.state_mut().state;
    let document_paths = st.show_all_paths;
    panes::run_cmd(Cmd::Paths, st);
    assert!(crate::path_overlay::shown_move_kinds(st).is_empty());
    assert_eq!(document_paths, st.show_all_paths);
    panes::run_cmd(Cmd::Paths, st);
    assert!(!crate::path_overlay::shown_move_kinds(st).is_empty());
    let total = shell::cached_script(&mut h.state_mut().state).total;
    scrub(&mut h, total);
    h.get_by_label("G1 X10").click();
    h.run_steps(3);
    let st = &h.state().state;
    let sim = st.sim.expect("simulator");
    assert!(!sim.playing && sim.t > 0.0 && sim.t < total);
    assert_eq!(shell::gcode_segment(st), Some(([-10.0, 0.0, -6.0], [10.0, 0.0, -6.0])));
    h.get_by_label("M5").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.sim.expect("simulator").t, sim.t);
    assert_eq!(st.nc.play.as_ref().expect("original NC").view.line, 7);
    assert!(shell::gcode_segment(st).is_none());
    scrub(&mut h, total);
    assert_eq!(h.state().state.nc.play.as_ref().expect("NC").view.line, 6);
}

#[test]
fn the_mounted_machine_sits_on_the_nc_tool_even_with_no_document_operation() {
    use super::super::machine_view::{MILL, mount};
    use camcraft_app::machine::model_view::BodyKind;
    let mut h = fixture(true, false);
    mount(&h.state().state, MILL);
    document_pass(&mut h);
    scrub(&mut h, 0.0);
    let st = &mut h.state_mut().state;
    st.show_machine = true;
    let play = st.nc.play.as_ref().expect("NC");
    let frame = play.script.at(0.0);
    let mesh = play.scene.posed(frame).expect("NC mill body");
    let top = mesh.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    assert!(top > frame.pos.z);
    let bodies = crate::machine_view::placed(st);
    let spindle = bodies.iter().find(|p| p.kind == BodyKind::Spindle).expect("mounted spindle");
    assert!((spindle.min[2] - top).abs() < 1e-6, "nose {} vs tool top {top}", spindle.min[2]);
}

fn with_adjacent_pauses() -> H {
    let mut h = fixture(true, false);
    // This setup uses the built-in Fanuc post. P is in milliseconds.
    let text = PASS.replace("G1 X10", "G4 P2000\nG4 P1000\nG1 X10");
    drop_program(&mut h, Input("pause.nc".into(), Ok(text.into_bytes())));
    assert_eq!(h.state().state.nc.setup.as_ref().expect("draft").inputs.dialect, "fanuc");
    choices(&mut h);
    choose(&mut h, "Document · Shop mill");
    confirm(&mut h);
    start(&mut h);
    h
}

#[test]
fn a_stock_hold_blocks_timed_nc_jumps_including_dwells_but_leaves_notes_readable() {
    let mut h = with_adjacent_pauses();
    let st = &mut h.state_mut().state;
    let after = shell::cached_script(st).cum[1];
    crate::nc::jump_while_held(st, 1);
    let pinned = |st: &State| st.nc.play.as_ref().expect("NC viewer").pin;
    let at = st.sim.expect("transport").t;
    assert_eq!(pinned(st), Some((1, at)));
    st.sim.as_mut().expect("transport").playing = true;
    for line in [7, 8] {
        crate::nc::jump_while_held(st, line);
        let sim = st.sim.expect("transport");
        assert_eq!(sim.t, at);
        assert!(sim.playing);
        assert_eq!(pinned(st), Some((1, at)));
        assert!(st.status.contains(&format!("blocked the jump to line {line}")));
    }
    for (line, dest) in [(7, after - 1.0), (8, after)] {
        crate::nc::jump(st, line);
        let sim = st.sim.expect("transport");
        assert!(!sim.playing);
        assert!((sim.t - dest).abs() < 1e-10);
        assert_eq!(pinned(st), Some((line, sim.t)));
    }
}

#[test]
fn adjacent_pauses_have_their_own_lines_and_time_without_advancing_the_cut() {
    let mut h = with_adjacent_pauses();
    let sc = shell::cached_script(&mut h.state_mut().state);
    assert_eq!(sc.segs.len(), 4);
    assert_eq!(sc.segs[1].dwell, 3.0);
    let after = sc.cum[1];
    for (line, left) in [(6, 2.5), (7, 0.5)] {
        scrub(&mut h, after - left);
        let st = &h.state().state;
        let play = st.nc.play.as_ref().expect("NC viewer");
        assert_eq!(play.line(after - left), Some(line));
        assert_eq!(sc.at(after - left).pos, Point3::new(-10.0, 0.0, -6.0));
        assert!(play.readout(after - left).contains("Dwell"));
        assert!(shell::gcode_segment(st).is_none());
    }
    scrub(&mut h, after);
    assert_eq!(shell::gcode_segment(&h.state().state), Some(([-10.0, 0.0, -6.0], [10.0, 0.0, -6.0])));
    crate::nc::jump(&mut h.state_mut().state, 7);
    assert!((h.state().state.sim.expect("transport").t - (after - 1.0)).abs() < 1e-10);
}

#[test]
fn a_long_crlf_file_follows_the_cursor_without_drawing_the_whole_program() {
    let mut h = fixture(true, false);
    let text = format!("(first block)\r\n{}{}", "(shop comment)\r\n".repeat(999), PASS.replace('\n', "\r\n"));
    drop_program(&mut h, Input("long.ngc".into(), Ok(text.into_bytes())));
    choices(&mut h);
    choose(&mut h, "Document · Shop mill");
    confirm(&mut h);
    start(&mut h);
    let total = shell::cached_script(&mut h.state_mut().state).total;
    scrub(&mut h, total);
    let st = &h.state().state;
    let play = st.nc.play.as_ref().expect("NC");
    assert_eq!(play.view.line, 1_006);
    assert_eq!(&play.view.program[play.ranges[1_006].clone()], "G0 Z0");
    assert!(h.query_by_label("G0 Z0").is_some(), "the last rapid must scroll into view");
    assert!(h.query_by_label("(first block)").is_none(), "the early rows stay outside the table");
    crate::nc::jump(&mut h.state_mut().state, 1);
    h.run_steps(4);
    assert_eq!(h.state().state.nc.play.as_ref().expect("NC").view.line, 0);
    assert!(h.query_by_label("(first block)").is_some());
    assert!(h.query_by_label("G0 Z0").is_none());
}
