//! #2587: the machine in the 3D pane of the window, in a plain egui
//! context: drawn in the picture at the playhead, turned off and on, fitted, and
//! named when it cannot be drawn. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/scene.rs.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::check::args::{parse, Parsed};
use camcraft_simview::viewer::load;
use camcraft_simview::playback::{Side, Steel};
use camcraft_simview::window::Window;

use super::playback::loaded;
use super::window_playback::{button, drawn, frame, open, playback, words};
use super::{at, program, tmp, tree_mch, STOCK, TOOLS};

/// How many pixels of the picture show the spindle side, the work side and
/// the holder, and how many of all have the stock behind them.
fn steel(window: &Window) -> [usize; 4] {
    let all: Vec<Steel> = window.picture().and_then(|p| p.machine.as_ref()).into_iter().flatten().flatten().copied().collect();
    let of = |side| all.iter().filter(|s| s.side == side).count();
    [of(Side::Head), of(Side::Work), of(Side::Tool), all.iter().filter(|s| s.before_stock).count()]
}

/// Press "Fit machine" or "Fit view" and wait for the full picture from the
/// new eye: until then the pane shows the picture of the old one.
fn fit(ctx: &egui::Context, window: &mut Window, label: &str) {
    button(ctx, window, label);
    for _ in 0..3000 {
        frame(ctx, window, Vec::new());
        if window.picture().is_some_and(|p| Some(p.camera) == window.camera() && p.w > 400) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no picture after {label}");
}

/// Frames until a settled picture with (or without) the machine is shown.
fn settled(ctx: &egui::Context, window: &mut Window, machine: bool) {
    for _ in 0..3000 {
        frame(ctx, window, Vec::new());
        if window.picture().is_some_and(|p| p.machine.is_some() == machine && p.w > 400) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no picture with machine = {machine}");
}

#[test]
fn the_machine_is_in_the_picture_and_moves_with_the_playhead() {
    let (ctx, mut window) = open(loaded("machine-pane.nc", ""));
    drawn(&ctx, &mut window, 0);
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Machine vmc-tree.mch: its generated model at the playhead."), "{painted}");
    assert!(painted.contains("The machine model check judges it, not the picture."), "{painted}");
    // Fitted to the stock, the spindle 70 mm over the tip is out of the frame.
    let [_, work, tool, _] = steel(&window);
    assert!(work > 0 && tool > 0, "the table and the holder are drawn: {:?}", steel(&window));
    fit(&ctx, &mut window, "Fit machine");
    let [head, work, tool, _] = steel(&window);
    assert!(head > 0 && work > 0 && tool > 0, "each side is drawn: {:?}", steel(&window));
    let first = window.picture().expect("a picture").machine.clone();
    // The fourth move is the slot along X: past it, the spindle stands 60 mm over.
    for _ in 0..4 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 4);
    assert_ne!(first, window.picture().expect("a picture").machine, "the spindle moved with the playhead");
}

#[test]
fn the_machine_can_be_turned_off_and_on() {
    let (ctx, mut window) = open(loaded("machine-off.nc", ""));
    let (_, with) = drawn(&ctx, &mut window, 0);
    assert!(steel(&window)[1] > 0);
    button(&ctx, &mut window, "Machine");
    settled(&ctx, &mut window, false);
    assert_eq!(steel(&window), [0; 4], "turned off");
    let (_, without) = drawn(&ctx, &mut window, 0);
    assert_eq!(with, without, "the picture of the stock is the same with and without the machine");
    button(&ctx, &mut window, "Machine");
    settled(&ctx, &mut window, true);
    assert!(steel(&window)[1] > 0, "on again");
}

#[test]
fn the_view_can_be_fitted_to_the_machine_and_back_to_the_stock() {
    let (ctx, mut window) = open(loaded("machine-fit.nc", ""));
    drawn(&ctx, &mut window, 0);
    let near = window.camera().expect("an eye");
    fit(&ctx, &mut window, "Fit machine");
    let far = window.camera().expect("an eye");
    assert!(far.distance > 3.0 * near.distance, "{near:?} {far:?}");
    // All of the machine is in the frame.
    let p = window.picture().expect("a picture");
    assert_eq!(p.camera, far);
    let faces = playback(&window).machine_at(0, 0.0).expect("poses");
    let (w, h) = (f64::from(p.w), f64::from(p.h));
    for c in faces.iter().flat_map(|f| f.corners) {
        let (x, y) = far.project(c, w, h).expect("in front of the eye");
        assert!((0.0..=w).contains(&x) && (0.0..=h).contains(&y), "{c:?} is at {x}, {y} of {w} x {h}");
    }
    fit(&ctx, &mut window, "Fit view");
    assert_eq!(window.camera(), Some(near), "the stock again");
}

#[test]
fn a_machine_with_no_work_position_is_named_and_not_drawn() {
    let (nc, post, mch) = (tmp("machine-no-wcs.nc", &program("")), at("assets/posts/fanuc.cps"), tree_mch());
    let raw: Vec<String> = [nc.as_str(), "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    drawn(&ctx, &mut window, 0);
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("The machine is not drawn: the machine position of the stock's work offset is not given (--wcs)"), "{painted}");
    assert!(!frame(&ctx, &mut window, Vec::new()).iter().any(|(t, _)| t == "Machine" || t == "Fit machine"), "no switch for a machine that is not drawn");
    assert_eq!(steel(&window), [0; 4]);
}

/// Whether the button `label` is off, as a screen reader is told.
fn off(ctx: &egui::Context, window: &mut Window, label: &str) -> bool {
    ctx.enable_accesskit();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 750.0));
    let mut full = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| window.draw(ui));
    full.textures_delta.clear();
    let update = full.platform_output.accesskit_update.expect("the tree for a screen reader");
    let (_, node) = update.nodes.iter().find(|(_, n)| n.label() == Some(label)).unwrap_or_else(|| panic!("no {label:?}"));
    node.is_disabled()
}

#[test]
fn each_step_poses_the_machine_one_time() {
    let (ctx, mut window) = open(loaded("machine-poses.nc", ""));
    drawn(&ctx, &mut window, 0);
    let first = playback(&window).machine_poses();
    // While the stock is being cut, the playhead and the picture are at two places.
    for at in 1..=4 {
        button(&ctx, &mut window, "Step forward");
        drawn(&ctx, &mut window, at);
        assert_eq!(playback(&window).machine_poses() - first, at as u32, "after step {at}");
    }
}

#[test]
fn a_tool_with_no_stated_length_has_no_machine_to_fit() {
    let (nc, post, mch) = (tmp("machine-no-length.nc", &program("")), at("assets/posts/fanuc.cps"), tree_mch());
    let raw: Vec<String> = [nc.as_str(), "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", "T1=10", "--wcs", "G54=0,0,50"].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    drawn(&ctx, &mut window, 0);
    let eye = window.camera();
    button(&ctx, &mut window, "Fit machine");
    assert_eq!(window.camera(), eye, "the view stays");
    assert!(off(&ctx, &mut window, "Fit machine") && !off(&ctx, &mut window, "Fit view"));
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("The machine does not pose here: the whole length of this tool is not stated"), "{painted}");
}
