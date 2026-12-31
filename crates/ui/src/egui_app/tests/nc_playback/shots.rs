//! #2221 manual evidence, written only under CAMCRAFT_NC_SHOTS.
//! Provenance: CamCraft's shell test harness, spiral.rs and sim_turn_shots.rs.
//! The scene, stock, tool, transport and listing all use their production paths.

#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{ColorImage, TextureOptions, Vec2, accesskit::Role};
use egui_kittest::kittest::Queryable;

use crate::egui_app::tests::{Harness, ShellUi, frame, menu_acts};
use crate::egui_app::{shell, view_pass, world};
use crate::headless_gpu::{TestGpu, test_gpu};
use crate::trace::eye::StockEye;
use crate::viewport::View3D;

type Capture = Harness<'static, ShellUi>;

fn directory() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("CAMCRAFT_NC_SHOTS")?);
    assert!(dir.is_absolute(), "choose an absolute output directory for CAMCRAFT_NC_SHOTS");
    std::fs::create_dir_all(&dir).expect("capture directory");
    Some(dir)
}

fn shell_with(doc: ShellUi) -> Capture {
    Harness::builder().with_size(Vec2::new(1640.0, 1000.0)).build_ui_state(frame, doc)
}

/// Draw the real viewport into the texture that the shell's harness usually
/// fills with the ground colour. The caller settles the worker at the requested
/// time first. An empty picture or a different stock frame is a failed capture.
fn save(h: &mut Capture, gpu: &TestGpu, file: &Path, cut: bool) {
    h.run_steps(3);
    let sh = h.state_mut();
    let [w, height] = sh.viewport_points.map(|n| n.max(1.0).round() as u32);
    let (device, queue) = (&gpu.device, &gpu.queue);
    let mut view = View3D::new(device, shell::VIEW3D_FORMAT, w, height);
    let scene = world::collect(&sh.state);
    view_pass::sync_scene(&mut view, device, queue, &scene, &mut Default::default());
    let mut eye = cut.then(|| StockEye::new(device, shell::VIEW3D_FORMAT).expect("stock eye"));
    let start = Instant::now();
    loop {
        let mut enc = device.create_command_encoder(&Default::default());
        view_pass::encode(&mut sh.state, &mut view, &mut eye, device, queue, &mut enc, 1.0);
        queue.submit([enc.finish()]);
        let Some(se) = &eye else { break };
        let fv = sh.state.field_view.as_ref().expect("published field").as_ref().expect("stock");
        let on_gpu = se.holds_on_gpu(fv).expect("the eye must hold the requested field");
        if on_gpu || !se.cpu_pending() {
            break;
        }
        // A CPU march is asynchronous. The next encode consumes its picture.
        let remaining = Duration::from_secs(60).saturating_sub(start.elapsed());
        assert!(!remaining.is_zero() && se.wait_cpu_picture(remaining), "CPU stock picture timed out");
    }
    let (rgba, w, height) = view.snapshot_rgba(device, queue).expect("viewport readback");
    let bg = rgba.first_chunk::<4>().expect("viewport pixels");
    assert!(rgba.as_chunks::<4>().0.iter().filter(|p| *p != bg).count() > 200, "blank viewport");
    let img = ColorImage::from_rgba_unmultiplied([w as usize, height as usize], &rgba);
    sh.viewport_tex.as_mut().expect("viewport texture").set(img, TextureOptions::LINEAR);
    h.run_steps(2);
    h.render().expect("shell pixels").save(file).expect("write PNG");
    eprintln!("wrote {}", file.display());
}

// This first test also runs on the base revision. Its filename states what
// the menu actually contained. A current build cannot produce a before shot.
#[ignore = "manual #2221 File menu capture with CAMCRAFT_NC_SHOTS"]
#[test]
fn nc_file_menu_shot() {
    let Some(dir) = directory() else { return };
    let gpu = test_gpu("nc_file_menu_shot").expect("GPU setup").expect("adapter required");
    let mut h = shell_with(ShellUi::seeded());
    h.state_mut().state.show_all_paths = true;
    assert!(!shell::cached_script(&mut h.state_mut().state).is_empty(), "generated contour");
    h.run_steps(3);
    save(&mut h, &gpu, &dir.join("document.png"), false);
    h.get_by_role_and_label(Role::Button, "File menu").click();
    assert!(menu_acts::run_until(&mut h, |h| h.query_by_role_and_label(Role::Button, "Quit").is_some()));
    h.run_steps(4);
    let name = if h.query_by_role_and_label(Role::Button, "Open G-code…").is_some() {
        "file-menu-with-nc.png"
    } else {
        "file-menu-without-nc.png"
    };
    save(&mut h, &gpu, &dir.join(name), false);
}

// NC-only tests below. The section above has no dependency on the new UI.

/// A synthetic OD shoulder for an integration checkout with the #2226
/// reader. X in the file is a diameter. The starting point is a radius.
fn turn(dialect: &str) -> Capture {
    use camcraft_app::commands::{AddTool, LoadMachine, SetStock, SetWcsOrigin};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    use std::fmt::Write;
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let w = &st.world;
    let shape = StockShape::Cylinder { diameter: 24.0, height: 26.0 };
    st.history.execute(w, SetStock::new(w, shape, Location::default()).expect("bar"));
    let name = "TN-1600-0R8";
    let (_, insert) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == name).expect("turning insert");
    st.history.execute(w, AddTool::new(w, name, insert).expect("T1"));
    st.history.execute(w, SetWcsOrigin::new(w, Location::default()).expect("G54"));
    st.history.execute(w, LoadMachine::builtin(w, "Lathe").expect("machine"));
    let mode = match dialect {
        "fanuc-lathe" => "G99",
        "tormach-lathe" => "G7 G90 G95",
        _ => panic!("choose fanuc-lathe or tormach-lathe"),
    };
    let mut program = format!("G21 G18 {mode}\nT0101\nG97 S1000 M3\nG0 X26. Z27.\nG1 Z25. F0.1\nG1 X-1.6\nG0 Z27.\n");
    for diameter in [22, 20, 18, 16] {
        writeln!(program, "G0 X{diameter}.\nG1 Z13. F0.1\nG1 X26.\nG0 Z27.").expect("write fixture");
    }
    program.push_str("M5\nM30\n");
    let mut h = shell_with(sh);
    super::drop_program(&mut h, super::Input("shoulder.nc".into(), Ok(program.into_bytes())));
    let setup = h.state_mut().state.nc.setup.as_mut().expect("turning setup");
    assert!(setup.controls.iter().any(|(id, _)| *id == dialect), "turning needs the #2226 reader");
    setup.inputs.dialect = dialect.to_owned();
    setup.inputs.initial_mm = Some([14.0, 0.0, 28.0]);
    h.run_steps(3);
    let setup = h.state().state.nc.setup.as_ref().expect("turning setup");
    assert!(setup.problem.is_none(), "{:?}", setup.problem);
    assert!(setup.mapped.unmapped.is_empty(), "{:?}", setup.mapped.reasons);
    super::confirm(&mut h);
    h
}

/// Fractions of the native transport duration. The default mill frame is
/// on line 6, after the 4 mm end mill has crossed the centre of the stock.
fn fractions(turning: bool) -> Vec<f64> {
    let Ok(s) = std::env::var("CAMCRAFT_NC_TIMES") else {
        return vec![if turning { 0.89 } else { 0.73 }];
    };
    s.split(',')
        .map(|n| {
            let f = n.trim().parse::<f64>().expect("decimal NC time");
            assert!((0.0..=1.0).contains(&f), "use fractions in [0, 1]");
            f
        })
        .collect()
}

#[ignore = "manual #2221 playback capture with CAMCRAFT_NC_SHOTS"]
#[test]
fn nc_stock_shots() {
    use crate::viewport::Camera;
    let Some(dir) = directory() else { return };
    let gpu = test_gpu("nc_stock_shots").expect("GPU setup").expect("adapter required");
    let dialect = std::env::var("CAMCRAFT_NC_LATHE").ok();
    let tag = dialect.as_deref().unwrap_or("mill");
    let mut h = if let Some(control) = &dialect {
        turn(control)
    } else {
        let mut h = super::fixture(true, true);
        h.set_size(Vec2::new(1640.0, 1000.0));
        h.run_steps(3);
        super::open(&mut h);
        super::choices(&mut h);
        super::choose(&mut h, "Document · Shop mill");
        super::confirm(&mut h);
        h
    };
    let turning = dialect.is_some();
    h.state_mut().state.cam = if turning {
        Camera::frame([0.0, 0.0, 17.0], 18.0).with_frame(crate::view_frame::ViewFrame::Lathe).toward([0.43, 1.0, 0.47])
    } else {
        Camera::frame([1.8, 1.0, -3.5], 9.0).toward([0.54, -1.0, 0.92])
    };
    save(&mut h, &gpu, &dir.join(format!("{tag}-setup.png")), false);
    super::start(&mut h);
    let sc = shell::cached_script(&mut h.state_mut().state);
    assert!(sc.total.is_finite() && sc.total > 0.0);
    for (i, fraction) in fractions(turning).into_iter().enumerate() {
        super::scrub(&mut h, sc.total * fraction);
        super::settled(&mut h.state_mut().state);
        let play = h.state().state.nc.play.as_ref().expect("external program");
        assert!(play.view.open && play.turning == turning);
        let line = play.view.line + 1;
        assert_eq!(play.line(sc.total * fraction), Some(line));
        if !turning && std::env::var_os("CAMCRAFT_NC_TIMES").is_none() {
            assert_eq!(line, 6);
            super::assert_cut(&mut h.state_mut().state, true);
        }
        save(&mut h, &gpu, &dir.join(format!("{tag}-{i:03}-line-{line}.png")), true);
    }
    if !turning {
        crate::actions::toggle_deviate(&mut h.state_mut().state);
        assert!(super::settled(&mut h.state_mut().state).target.is_some());
        save(&mut h, &gpu, &dir.join("mill-deviate.png"), true);
    }
}
