//! #2221: open a read-only program through the shell and follow its material and source lines.
//! Provenance: our own NC fixture and the CamCraft #2218 stock and tool contracts.
//! Gate map: covers ui::nc, ui::egui_app::file_drop, ui::actions, ui::egui_app::gcode_view.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use camcraft_app::commands::{AddTool, ImportModel, SetStock, SetWcsOrigin};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{Cmd, CommandKind, Harness, ShellUi, State, Vec2, frame, menu_acts, panes, shell_harness, structural};
use crate::actions::{ensure_field_view, toggle_deviate};
use crate::egui_app::{issues_card, shell};

mod boring;
mod cursor;
mod job;
mod shots;

type H = Harness<'static, ShellUi>;
const MILL: &str = "EM-0400-2FL";
const CONFIRM: &str = "I checked the initial tool position";
const START: &str = "Start playback";

// At the initial position (work zero) the tip is 4 mm above the stock.
// The rapid and descent finish outside it. Only line 6 cuts the part.
// It removes 2 mm of stock and crosses 1 mm into the optional target.
const PASS: &str = "G21 G17 G90 G94 G54\nT97 M6\nS8000 M3\nG0 X-10 Y0 Z0\nG1 Z-6 F600\nG1 X10\nG0 Z0\nM5\nM30\n";

fn fixture(stock: bool, target: bool) -> H {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let origin = Location { pos: Point3::ZERO, rot: IDENTITY_Q };
    if stock {
        let shape = StockShape::Box { dx: 12.0, dy: 10.0, dz: 4.0 };
        let bottom = Location { pos: Point3::new(0.0, 0.0, -8.0), rot: IDENTITY_Q };
        st.history.execute(&st.world, SetStock::new(&st.world, shape, bottom).expect("box stock"));
    }
    if target {
        let part = cube(Point3::new(-6.0, -5.0, -8.0), Point3::new(6.0, 5.0, -5.0));
        st.history.execute(&st.world, ImportModel::from_mesh("Part", part));
    }
    let (_, mill) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).expect("4 mm cutter");
    st.history.execute(&st.world, AddTool::new(&st.world, "Shop mill", mill).expect("T1"));
    st.history.execute(&st.world, SetWcsOrigin::new(&st.world, origin).expect("G54 origin"));
    Harness::builder().with_size(Vec2::new(1366.0, 900.0)).build_ui_state(frame, sh)
}

#[derive(Debug)]
struct Input(PathBuf, Result<Vec<u8>, String>);

impl egui::DroppedFile for Input {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        if self.0.is_absolute() { std::fs::read(&self.0).map_err(|e| e.to_string()) } else { self.1.clone() }
    }
}

fn drop_program(h: &mut H, file: Input) {
    h.input_mut().dropped_files.push(Arc::new(file));
    h.run_steps(4);
}

fn open(h: &mut H) {
    drop_program(h, Input("slot.nc".into(), Ok(PASS.as_bytes().to_vec())));
    assert!(h.state().state.nc.setup.is_some(), "{}", h.state().state.status);
}

fn disabled(h: &H) -> bool {
    h.get_by_role_and_label(Role::Button, START).accesskit_node().is_disabled()
}

fn confirm(h: &mut H) {
    h.get_by_role_and_label(Role::CheckBox, CONFIRM).click();
    h.run_steps(3);
}

fn choices(h: &mut H) {
    h.get_by_role_and_label(Role::ComboBox, "T97").click();
    h.run_steps(3);
}

fn choose(h: &mut H, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(15);
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn start(h: &mut H) {
    assert!(!disabled(h));
    h.get_by_role_and_label(Role::Button, START).click();
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    assert!(st.nc.setup.is_none() && st.nc.play.is_some(), "{}", st.status);
    st.sim.as_mut().expect("the native transport opens").playing = false;
}

fn document_pass(h: &mut H) {
    open(h);
    choices(h);
    choose(h, "Document · Shop mill");
    confirm(h);
    start(h);
}

fn painted(h: &H) -> String {
    structural::painted(h).into_iter().map(|(s, _)| s).collect::<Vec<_>>().join("\n")
}

// A different shop used the same name for a 6 mm cutter. The field test
// below distinguishes that selection from the document's 4 mm cutter.
fn wider_library() -> String {
    let mut other = State::new();
    let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("6 mm cutter");
    other.history.execute(&other.world, AddTool::new(&other.world, "Shop mill", tool).expect("library tool"));
    camcraft_app::tool_library::export_tool_library(&other.world).expect("library")
}

#[test]
fn file_menu_offers_nc_and_a_failed_read_names_the_file() {
    let mut h = fixture(true, false);
    assert_eq!(panes::id_of(Cmd::OpenNc), "file.open_nc");
    h.get_by_role_and_label(Role::Button, "File menu").click();
    assert!(menu_acts::run_until(&mut h, |h| {
        h.query_by_role_and_label(Role::Button, "Open G-code…").is_some_and(|n| !n.accesskit_node().is_disabled())
    }));
    // Never invoke the native OS chooser from a headless harness.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let before = h.state().state.history.revision();
    drop_program(&mut h, Input("unreadable.tap".into(), Err("read error 2221".into())));
    let st = &h.state().state;
    let why = format!("{} {}", st.status, st.issues_view.reasons.text());
    assert!(why.contains("unreadable.tap") && why.contains("read error 2221"), "{why}");
    assert!(st.nc.setup.is_none() && st.nc.play.is_none());
    assert_eq!(st.history.revision(), before);
}

#[test]
fn a_native_file_is_read_once_and_playback_keeps_the_original_text() {
    use std::io::Write;

    let mut h = fixture(true, false);
    let path = std::env::temp_dir().join(format!("camcraft-slot-2221-{}.NC", std::process::id()));
    let mut file = std::fs::File::create_new(&path).expect("new NC file");
    file.write_all(PASS.as_bytes()).expect("fixture");
    drop(file);
    drop_program(&mut h, Input(path.clone(), Err("no browser data".into())));
    std::fs::remove_file(&path).expect("release the file when the dialog opens");
    let setup = h.state().state.nc.setup.as_ref().expect("native setup");
    assert_eq!(setup.inputs.dialect, "fanuc", "active built-in post");
    choices(&mut h);
    choose(&mut h, "Document · Shop mill");
    confirm(&mut h);
    assert!(!disabled(&h));
    h.state_mut().state.nc.setup.as_mut().expect("setup").inputs.initial_mm = Some([0.0, 0.0, 1.0]);
    h.run_steps(3);
    assert!(disabled(&h), "a different starting point needs its own confirmation");
    confirm(&mut h);
    start(&mut h);
    let view = &h.state().state.nc.play.as_ref().expect("program").view;
    assert_eq!(view.program, PASS);
    assert_eq!(view.path.file_name(), path.file_name());
}

#[test]
fn a_missing_stock_is_named_and_blocks_playback_even_with_a_tool() {
    let mut h = fixture(false, false);
    open(&mut h);
    choices(&mut h);
    choose(&mut h, "Document · Shop mill");
    confirm(&mut h);
    assert!(painted(&h).contains("No stock"));
    assert!(disabled(&h));
    assert!(h.state().state.field_play.is_none() && h.state().state.sim.is_none());
}

#[test]
fn unknown_number_needs_a_binding_and_a_checked_start_without_editing_the_project() {
    let mut h = fixture(true, true);
    let document = |h: &H| camcraft_app::project::save_text(&h.state().state.world).expect("project");
    let before = document(&h);
    let rev = h.state().state.history.revision();
    open(&mut h);
    let text = painted(&h);
    for label in ["Open G-code", "Control", "Setup", "Stock", "Target", "Fixtures", "Work offset"] {
        assert!(text.contains(label), "missing {label} in {text}");
    }
    assert!(disabled(&h));
    confirm(&mut h);
    assert!(disabled(&h), "checking the start cannot bind T97");
    confirm(&mut h);
    crate::nc::load_library(&mut h.state_mut().state, &wider_library()).expect("local .camtools");
    h.run_steps(3);
    choices(&mut h);
    // Identical labels in different sources must remain distinct.
    for label in ["Document · Shop mill", "Library · Shop mill", "Catalog · EM-0400-2FL"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    choose(&mut h, "Library · Shop mill");
    assert!(disabled(&h), "binding T97 cannot confirm the initial position");
    confirm(&mut h);
    start(&mut h);
    let st = &h.state().state;
    let play = st.nc.play.as_ref().expect("external source");
    assert_eq!(play.view.program, PASS);
    assert!(play.view.open && !play.judged);
    assert_eq!(st.history.revision(), rev);
    assert_eq!(document(&h), before);
    let total = shell::cached_script(&mut h.state_mut().state).total;
    scrub(&mut h, total);
    let view = settled(&mut h.state_mut().state);
    let field = view.stock.field().expect("cut field");
    assert!(field.distance(Point3::new(0.0, 2.5, -5.0)) > 0.0, "the wider library tool cut this band");
    assert!(field.distance(Point3::new(0.0, 3.5, -5.0)) < 0.0, "outside both tools");
}

// The harness paints a placeholder in the viewport. Make the exact request
// that view_pass::encode makes and wait for this playhead, not an older frame.
fn settled(st: &mut State) -> &camcraft_app::stock_view::FieldView {
    let since = Instant::now();
    loop {
        ensure_field_view(st);
        if let Some(Err(reason)) = &st.field_view {
            panic!("NC field refused: {reason}");
        }
        if !st.field_play.as_ref().expect("native worker").needs_poll() {
            return st.field_view.as_ref().expect("published").as_deref().expect("field");
        }
        assert!(since.elapsed() < Duration::from_secs(120), "NC field did not settle");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn assert_cut(st: &mut State, cut: bool) {
    let fv = settled(st);
    let field = fv.stock.field().expect("signed distance field");
    let middle = Point3::new(0.0, 0.0, -5.0);
    assert!(fv.target.is_none(), "unjudged playback must not colour deviation");
    assert!(field.mesh_distance(middle) < 0.0);
    if cut {
        assert!(field.distance(middle) > 0.0, "the cutter removed the middle");
    } else {
        assert!(field.distance(middle) < 0.0, "the middle is solid before the cut");
    }
    assert!(field.distance(Point3::new(0.0, 2.5, -5.0)) < 0.0, "the 4 mm cutter cannot reach this band");
}

fn scrub(h: &mut H, t: f64) {
    let sim = h.state_mut().state.sim.as_mut().expect("transport");
    sim.t = t;
    sim.playing = false;
    h.run_steps(3);
}

#[test]
fn native_worker_scrubs_back_to_uncut_stock_and_a_finding_seeks_the_same_world_segment() {
    let mut h = fixture(true, true);
    document_pass(&mut h);
    let sc = shell::cached_script(&mut h.state_mut().state);
    assert!(sc.total > 0.0);
    scrub(&mut h, sc.total);
    assert_cut(&mut h.state_mut().state, true);
    scrub(&mut h, 0.0);
    assert_cut(&mut h.state_mut().state, false);

    use issues_card::rows::Fix;
    let rows = issues_card::rows::collect(&h.state().state);
    let row = rows.into_iter().find(|r| matches!(r.fix, Fix::NcLine(6))).expect("line 6 gouges the target");
    issues_card::apply(&mut h.state_mut().state, row.fix);
    h.run_steps(3);
    let st = &h.state().state;
    let sim = st.sim.as_ref().expect("transport");
    assert!(!sim.playing && sim.t > 0.0 && sim.t < sc.total);
    assert_eq!(st.nc.play.as_ref().expect("program").view.line, 5, "one-based finding, zero-based cursor");
    assert_eq!(shell::gcode_segment(st), Some(([-10.0, 0.0, -6.0], [10.0, 0.0, -6.0])));
    // Leaving the pinned line by scrubbing must update the viewer again.
    scrub(&mut h, sc.total);
    assert_eq!(h.state().state.nc.play.as_ref().expect("program").view.line, 6);
    let st = &mut h.state_mut().state;
    toggle_deviate(st);
    assert!(st.nc.play.as_ref().expect("NC result").judged);
    assert!(settled(st).target.is_some(), "Deviate sent the part to the worker");
    assert!(st.program_sim.is_none(), "no document verdict for the external file");
    let visible = |s: &State| crate::egui_app::world::collect(s).parts.len();
    let stock = visible(st);
    st.nc.play.as_mut().expect("external playback").show_models = true;
    assert_eq!(visible(st), stock + 1, "the finished part must not hide a gouge by default");
    st.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.nc.play.is_none() && st.sim.is_none(), "an edit invalidates the result");
    assert!(st.field_play.is_none() && st.field_view.is_none());
}

#[test]
fn catalog_only_playback_without_a_part_stays_unjudged_and_cannot_follow_a_tab_switch() {
    let mut h = fixture(true, false);
    let before = h.state().state.history.revision();
    open(&mut h);
    assert!(painted(&h).contains("No target"));
    choices(&mut h);
    choose(&mut h, "Catalog · EM-0400-2FL");
    confirm(&mut h);
    start(&mut h);
    let st = &mut h.state_mut().state;
    toggle_deviate(st);
    assert!(!st.nc.play.as_ref().expect("NC result").judged);
    let notes = issues_card::rows::collect(st).into_iter().map(|r| r.cause).collect::<Vec<_>>().join("\n");
    let why = format!("{} {notes}", st.status).to_lowercase();
    assert!(why.contains("no target") || why.contains("not judged"), "{why}");
    assert_eq!(st.history.revision(), before);
    let id = st.document_id();
    st.new_document();
    assert_ne!(st.document_id(), id);
    assert!(st.nc.play.is_none() && st.field_play.is_none() && st.field_view.is_none());
    assert!(st.sim.is_none() && shell::gcode_segment(st).is_none());
    assert!(st.activate_document(id));
    crate::nc::validate(st);
    assert_eq!(st.nc.play.as_ref().expect("playback belongs to the original tab").view.program, PASS);
    assert!(st.sim.is_some());
}

fn external_setup_over_document() -> (H, Vec<String>) {
    let mut h = shell_harness();
    let original = shell::cached_script(&mut h.state_mut().state);
    assert!(!original.is_empty());
    // The seeded document has a numbered end mill and a generated contour.
    let text = "G21 G17 G90 G94 G54\nT1 M6\nS8000 M3\nG0 X-10 Y0 Z40\nG1 X10 F600\nM5\nM30\n";
    drop_program(&mut h, Input("external.gcode".into(), Ok(text.as_bytes().to_vec())));
    h.state_mut().state.nc.setup.as_mut().expect("setup").inputs.initial_mm = Some([-10.0, 0.0, 45.0]);
    h.run_steps(2);
    confirm(&mut h);
    (h, original.ops.clone())
}

fn external_over_document() -> (H, Vec<String>) {
    let (mut h, original) = external_setup_over_document();
    start(&mut h);
    let live = shell::cached_script(&mut h.state_mut().state);
    assert_ne!(live.ops, original);
    (h, original)
}

#[test]
fn simulate_from_here_returns_to_the_named_project_operation() {
    let (mut h, original) = external_over_document();
    let st = &mut h.state_mut().state;
    crate::egui_app::tree_menu::play_from(st, &original[0]);
    assert!(st.nc.play.is_none() && st.sim.is_some());
    assert_eq!(shell::cached_script(st).ops, original);
}

#[test]
fn stopping_the_external_program_restores_document_playback() {
    let (mut h, original) = external_over_document();
    h.state_mut().state.op_ui.name.clone_from(&original[0]);
    assert!(!crate::interact_heights::operation_shown(&h.state().state));
    assert!(!crate::path_overlay::shown_move_kinds(&h.state().state).is_empty());
    h.get_by_label("Stop").click();
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    assert!(st.nc.play.is_none() && st.sim.is_none());
    assert!(crate::interact_heights::operation_shown(st));
    panes::run_cmd(Cmd::Simulate, st);
    assert!(st.sim.is_some());
    assert_eq!(shell::cached_script(st).ops, original);
}
