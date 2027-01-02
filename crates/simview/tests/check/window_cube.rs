//! #9456: the view cube of the 3D view, in a plain egui context: a click on
//! each face, the arrow keys, the Enter key, a drag, the face under the
//! pointer, and where a face has its name. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/scene/cube.rs.
//!
//! Provenance: our own tests over our own fixtures.

use std::f64::consts::{FRAC_PI_2, PI};

use camcraft_simview::window::{Window, look};
use egui::{Color32, Event, Id, Key, PointerButton, Pos2, RawInput, Rect, Shape, Theme};

use super::playback::loaded;
use super::window_contrast::{holds, over, ratio, read};
use super::window_layout::view;
use super::window_path::shapes;
use super::window_playback::{button, drawn, frame, key, open};

fn cube(ctx: &egui::Context) -> Rect {
    ctx.read_response(Id::unique("sim-cube")).expect("the view cube").rect
}

/// The names that the faces of the cube have, in the order of the painting.
fn named(ctx: &egui::Context, window: &mut Window) -> Vec<String> {
    let painted = frame(ctx, window, Vec::new());
    let at = cube(ctx);
    painted.into_iter().filter(|(_, place)| at.contains_rect(*place)).map(|(text, _)| text).collect()
}

/// The azimuth and the elevation of the eye.
fn eye(window: &Window) -> (f64, f64) {
    let camera = window.camera().expect("a camera");
    (camera.azimuth, camera.elevation)
}

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
}

/// A click at `pos`.
fn click(ctx: &egui::Context, window: &mut Window, pos: Pos2) {
    for events in [vec![Event::PointerMoved(pos)], vec![pointer(pos, true)], vec![pointer(pos, false)], vec![Event::PointerGone], Vec::new()] {
        frame(ctx, window, events);
    }
}

/// A place in the corner of the cube's room, where no face is.
fn beside(ctx: &egui::Context) -> Pos2 {
    cube(ctx).left_top() + egui::vec2(3.0, 3.0)
}

#[test]
fn a_click_on_a_face_of_the_cube_looks_at_that_face() {
    let (ctx, mut window) = open(loaded("cube-click.nc", ""));
    let first = window.camera().expect("a camera");
    assert_eq!((first.azimuth, first.elevation), (-2.0, 0.65));
    // The eye of the start has the front, the top and the left side. The two that are turned most to it have their names.
    assert_eq!(named(&ctx, &mut window), ["Front", "Top"]);
    // The cube is in the upper right corner of the view.
    let (at, rect) = (cube(&ctx), view(&ctx));
    assert!(rect.contains_rect(at) && at.width() == at.height() && at.right() > rect.right() - 10.0 && at.top() < rect.top() + 10.0, "{at:?} {rect:?}");
    // A click on the top. The cube has the new eye in the frame of the click.
    let pos = frame(&ctx, &mut window, Vec::new()).into_iter().find(|(text, _)| text == "Top").expect("the top").1.center();
    frame(&ctx, &mut window, vec![Event::PointerMoved(pos)]);
    frame(&ctx, &mut window, vec![pointer(pos, true)]);
    let clicked: Vec<String> = frame(&ctx, &mut window, vec![pointer(pos, false)]).into_iter().filter(|(_, place)| at.contains_rect(*place)).map(|(text, _)| text).collect();
    assert_eq!(clicked, ["Top"], "the frame of the click");
    frame(&ctx, &mut window, vec![Event::PointerGone]);
    // From over the part, with X to the right: as near to straight down as the eye goes.
    let top = window.camera().expect("a camera");
    assert!(top.azimuth == -FRAC_PI_2 && top.elevation > 1.5 && top.elevation < FRAC_PI_2, "{top:?}");
    assert_eq!((top.target, top.distance), (first.target, first.distance), "the eye turns about the same point");
    assert_eq!(named(&ctx, &mut window), ["Top"]);
    // The fit of the ribbon gives the first eye again.
    button(&ctx, &mut window, "Fit view");
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(window.camera(), Some(first));
    button(&ctx, &mut window, "Front");
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(eye(&window), (-FRAC_PI_2, 0.0));
    assert_eq!(named(&ctx, &mut window), ["Front"]);
    // A click beside the faces turns nothing.
    let at = beside(&ctx);
    click(&ctx, &mut window, at);
    assert_eq!(eye(&window), (-FRAC_PI_2, 0.0));
}

#[test]
fn a_click_on_each_of_the_six_faces_gives_the_eye_of_that_face() {
    // Each face: the arrow keys that turn the eye of the start to where the face has its name, and the eye that looks at the face.
    let faces: [(&str, &[Key], (f64, f64)); 6] = [
        ("Front", &[], (-FRAC_PI_2, 0.0)),
        ("Right", &[Key::ArrowRight, Key::ArrowRight], (0.0, 0.0)),
        ("Back", &[Key::ArrowRight, Key::ArrowRight, Key::ArrowRight], (FRAC_PI_2, 0.0)),
        ("Left", &[Key::ArrowLeft], (PI, 0.0)),
        ("Top", &[], (-FRAC_PI_2, 1.55)),
        ("Bottom", &[Key::ArrowDown, Key::ArrowDown], (-FRAC_PI_2, -1.55)),
    ];
    for (name, arrows, want) in faces {
        let (ctx, mut window) = open(loaded(&format!("cube-face-{name}.nc"), ""));
        let at = beside(&ctx);
        click(&ctx, &mut window, at);
        for arrow in arrows {
            frame(&ctx, &mut window, key(*arrow));
            frame(&ctx, &mut window, Vec::new());
        }
        // The eye is not that of the face before the click: the click turns it.
        assert_ne!(eye(&window), want, "{name}: before the click");
        let painted = frame(&ctx, &mut window, Vec::new());
        let on_cube = |(text, place): &&(String, Rect)| text == name && cube(&ctx).contains_rect(*place);
        let pos = painted.iter().find(on_cube).unwrap_or_else(|| panic!("{name} has no name: {painted:?}")).1.center();
        click(&ctx, &mut window, pos);
        assert_eq!(eye(&window), want, "{name}: after the click");
        // The eye looks straight at the face: no other face has its name.
        assert_eq!(named(&ctx, &mut window), [name], "{name}");
    }
}

#[test]
fn the_arrow_keys_turn_the_eye_to_the_next_face_and_keep_the_focus() {
    let (ctx, mut window) = open(loaded("cube-keys.nc", ""));
    let id = Id::unique("sim-cube");
    let at = beside(&ctx);
    // A ring of 2 points about the cube that has the focus.
    let ring = |window: &mut Window| {
        let all = shapes(&ctx, window);
        let middle = cube(&ctx).center();
        all.iter().any(|shape| matches!(shape, Shape::Circle(circle) if circle.center == middle && circle.stroke.width == 2.0))
    };
    assert!(!ring(&mut window));
    click(&ctx, &mut window, at);
    assert_eq!((ctx.memory(|m| m.focused()), eye(&window)), (Some(id), (-2.0, 0.65)), "a click gives the focus");
    assert!(ring(&mut window), "the cube with the focus has a ring");
    // To the right and to the left by quarter turns, from where the eye is.
    // Up and down: level, and as far over and under the part as the eye goes.
    let turns = [
        (Key::ArrowRight, (-FRAC_PI_2, 0.65)),
        (Key::ArrowRight, (0.0, 0.65)),
        (Key::ArrowRight, (FRAC_PI_2, 0.65)),
        (Key::ArrowLeft, (0.0, 0.65)),
        (Key::ArrowLeft, (-FRAC_PI_2, 0.65)),
        (Key::ArrowLeft, (-PI, 0.65)),
        (Key::ArrowUp, (-PI, 1.55)),
        (Key::ArrowUp, (-PI, 1.55)),
        (Key::ArrowDown, (-PI, 0.0)),
        (Key::ArrowDown, (-PI, -1.55)),
        (Key::ArrowDown, (-PI, -1.55)),
        (Key::ArrowUp, (-PI, 0.0)),
    ];
    for (step, (arrow, want)) in turns.into_iter().enumerate() {
        frame(&ctx, &mut window, key(arrow));
        frame(&ctx, &mut window, Vec::new());
        assert_eq!(eye(&window), want, "step {step}: {arrow:?}");
        assert_eq!(ctx.memory(|m| m.focused()), Some(id), "step {step}: {arrow:?}");
    }
    // From the left side, level: that face only.
    assert_eq!(named(&ctx, &mut window), ["Left"]);
    frame(&ctx, &mut window, key(Key::Tab));
    frame(&ctx, &mut window, Vec::new());
    assert_ne!(ctx.memory(|m| m.focused()), Some(id), "the Tab key leaves the cube");
    assert!(!ring(&mut window), "the ring goes with the focus");
}

/// A drag on the cube, from its middle, by `by` points.
fn drag(ctx: &egui::Context, window: &mut Window, by: egui::Vec2) {
    let at = cube(ctx).center();
    for events in [vec![Event::PointerMoved(at)], vec![pointer(at, true)], vec![Event::PointerMoved(at + by)], vec![pointer(at + by, false)], vec![Event::PointerGone], Vec::new()] {
        frame(ctx, window, events);
    }
}

#[test]
fn the_enter_key_and_the_space_bar_look_at_the_nearest_face() {
    let (ctx, mut window) = open(loaded("cube-nearest.nc", ""));
    let at = beside(&ctx);
    click(&ctx, &mut window, at);
    // The eye of the start has the front turned most to it.
    frame(&ctx, &mut window, key(Key::Enter));
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(eye(&window), (-FRAC_PI_2, 0.0));
    assert_eq!(named(&ctx, &mut window), ["Front"]);
    // After a small drag the front is the nearest still: the key takes the eye back to it.
    drag(&ctx, &mut window, egui::vec2(30.0, 10.0));
    let (azimuth, elevation) = eye(&window);
    assert!((azimuth + FRAC_PI_2 + 0.3).abs() < 1e-9 && (elevation - 0.1).abs() < 1e-9, "{azimuth} {elevation}");
    frame(&ctx, &mut window, key(Key::Enter));
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(eye(&window), (-FRAC_PI_2, 0.0));
    // From high over the part the top is the nearest.
    drag(&ctx, &mut window, egui::vec2(20.0, 120.0));
    assert!((eye(&window).1 - 1.2).abs() < 1e-9, "{:?}", eye(&window));
    frame(&ctx, &mut window, key(Key::Space));
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(eye(&window), (-FRAC_PI_2, 1.55));
    assert_eq!(named(&ctx, &mut window), ["Top"]);
}

/// Whether a frame with `events` asks for the next frame at once, with a
/// host that draws no frame for the motion of the pointer alone.
fn asks(ctx: &egui::Context, window: &mut Window, events: Vec<Event>) -> bool {
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0));
    let input = RawInput { screen_rect: Some(screen), events, repaint_on_pointer_move: false, ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    full.viewport_output.values().any(|out| out.repaint_delay.is_zero())
}

#[test]
fn a_drag_on_the_cube_turns_the_eye_and_the_picture_under_it_does_not_turn_it_again() {
    let (ctx, mut window) = open(loaded("cube-drag.nc", ""));
    // With the look, as the window has it: egui then asks for no frame at
    // once for the text that the pointer shows on the cube.
    look::install(&ctx);
    drawn(&ctx, &mut window, 0);
    // The window is at rest: the pointer over the picture turns nothing, and no frame is asked for.
    let middle = view(&ctx).center();
    assert!(!asks(&ctx, &mut window, vec![Event::PointerMoved(middle)]), "the motion of the pointer alone");
    assert_eq!(eye(&window), (-2.0, 0.65));
    // From the middle of the cube to a place beside it, over the picture.
    let at = cube(&ctx).center();
    let to = at + egui::vec2(-60.0, 10.0);
    assert!(!cube(&ctx).contains(to) && view(&ctx).contains(to));
    for events in [vec![Event::PointerMoved(at)], vec![pointer(at, true)], Vec::new()] {
        frame(&ctx, &mut window, events);
    }
    // The picture was drawn before the cube turned the eye: the frame of the drag asks for the next one.
    assert!(asks(&ctx, &mut window, vec![Event::PointerMoved(to)]), "the drag turned the eye");
    for events in [vec![pointer(to, false)], vec![Event::PointerGone], Vec::new()] {
        frame(&ctx, &mut window, events);
    }
    // One hundredth of a radian for each point of the drag, one time: to the right and up.
    let (azimuth, elevation) = eye(&window);
    assert!((azimuth + 1.4).abs() < 1e-9 && (elevation - 0.75).abs() < 1e-9, "{azimuth} {elevation}");
    assert_eq!(ctx.memory(|m| m.focused()), Some(Id::unique("sim-cube")), "a drag gives the focus");
}

/// The fill of each face of the cube that a frame paints.
fn faces(ctx: &egui::Context, window: &mut Window) -> Vec<Color32> {
    let all = shapes(ctx, window);
    let at = cube(ctx);
    let face = |shape: &Shape| match shape {
        Shape::Path(p) if p.closed && p.points.len() == 4 && p.points.iter().all(|point| at.contains(*point)) => Some(p.fill),
        _ => None,
    };
    all.iter().filter_map(face).collect()
}

#[test]
fn the_face_under_the_pointer_is_marked() {
    let (ctx, mut window) = open(loaded("cube-hover.nc", ""));
    // Three faces, each with the same fill.
    let plain = faces(&ctx, &mut window);
    assert!(plain.len() == 3 && plain.iter().all(|fill| *fill == plain[0]), "{plain:?}");
    let front = frame(&ctx, &mut window, Vec::new()).into_iter().find(|(text, _)| text == "Front").expect("the front").1.center();
    frame(&ctx, &mut window, vec![Event::PointerMoved(front)]);
    frame(&ctx, &mut window, Vec::new());
    let hot = faces(&ctx, &mut window);
    assert_eq!(hot.iter().filter(|fill| **fill != plain[0]).count(), 1, "one face is marked: {hot:?}");
    assert_eq!(cursor(&ctx, &mut window), egui::CursorIcon::PointingHand);
    // Beside the faces no face is marked.
    let at = beside(&ctx);
    frame(&ctx, &mut window, vec![Event::PointerMoved(at)]);
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(faces(&ctx, &mut window), plain);
    assert_ne!(cursor(&ctx, &mut window), egui::CursorIcon::PointingHand);
}

/// The names that one frame paints on the cube, each with its place, and the corners of each face.
fn names_and_faces(ctx: &egui::Context, window: &mut Window) -> (Vec<(String, Rect)>, Vec<Vec<Pos2>>) {
    let all = shapes(ctx, window);
    let at = cube(ctx);
    let name = |shape: &Shape| match shape {
        Shape::Text(text) => Some((text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()))).filter(|(_, place)| at.contains_rect(*place)),
        _ => None,
    };
    let face = |shape: &Shape| match shape {
        Shape::Path(p) if p.closed && p.points.len() == 4 && p.points.iter().all(|point| at.contains(*point)) => Some(p.points.clone()),
        _ => None,
    };
    (all.iter().filter_map(name).collect(), all.iter().filter_map(face).collect())
}

#[test]
fn a_face_has_its_name_only_where_the_name_is_on_the_face_in_full() {
    let (ctx, mut window) = open(loaded("cube-names.nc", ""));
    // The names of one frame. Each is on a face in full: a part of a name
    // beside its face is on the ground of the cube, where its ink does not read.
    let on_faces = |window: &mut Window, step: usize| {
        let (names, faces) = names_and_faces(&ctx, window);
        for (name, place) in &names {
            let inner = place.shrink(0.01);
            let corners = [inner.left_top(), inner.right_top(), inner.right_bottom(), inner.left_bottom()];
            assert!(faces.iter().any(|face| corners.iter().all(|corner| holds(face, *corner))), "step {step}: {name:?} at {place:?} is not on a face of {faces:?}");
        }
        names.into_iter().map(|(name, _)| name).collect::<Vec<String>>()
    };
    // From a little over the front the top is turned to the eye by less than 0.45: its name has room on it, and it has no name.
    button(&ctx, &mut window, "Front");
    drag(&ctx, &mut window, egui::vec2(0.0, 40.0));
    assert!((eye(&window).1 - 0.4).abs() < 1e-9 && on_faces(&mut window, 0) == ["Front"], "{:?}", eye(&window));
    // From the front, level, to the right side: a tenth of a radian a step.
    button(&ctx, &mut window, "Front");
    frame(&ctx, &mut window, Vec::new());
    let (mut narrow, mut seen) = (0, Vec::new());
    for step in 0..16 {
        let names = on_faces(&mut window, step);
        // How far the front is turned to the eye: the cosine of the angle. A face can have its name from 0.45.
        let (azimuth, elevation) = eye(&window);
        if -(elevation.cos() * azimuth.sin()) > 0.45 && !names.iter().any(|name| name == "Front") {
            narrow += 1;
        }
        seen.extend(names);
        drag(&ctx, &mut window, egui::vec2(-10.0, 0.0));
    }
    // At one step or more the front is too narrow for its name. The turn did show the names of the two faces.
    assert!(narrow > 0 && seen.iter().any(|name| name == "Front") && seen.iter().any(|name| name == "Right"), "too narrow at {narrow} steps; the names: {seen:?}");
    // One full turn about the part from the eye of the start, which has the top also.
    button(&ctx, &mut window, "Fit view");
    frame(&ctx, &mut window, Vec::new());
    let mut seen = Vec::new();
    for step in 0..32 {
        seen.extend(on_faces(&mut window, 100 + step));
        drag(&ctx, &mut window, egui::vec2(-20.0, 0.0));
    }
    for name in ["Front", "Right", "Back", "Left", "Top"] {
        assert!(seen.iter().any(|shown| shown == name), "{name} had no name in the turn: {seen:?}");
    }
}

#[test]
fn the_name_on_a_marked_face_and_the_ring_of_the_focus_read_in_both_themes() {
    for theme in [Theme::Light, Theme::Dark] {
        let t = if theme == Theme::Dark { solidcraft_theme::Tokens::dark() } else { solidcraft_theme::Tokens::light() };
        let (ctx, mut window) = open(loaded("cube-reads.nc", ""));
        look::install(&ctx);
        ctx.set_theme(theme);
        drawn(&ctx, &mut window, 0);
        // The focus on the cube, and the pointer on its front.
        let at = beside(&ctx);
        click(&ctx, &mut window, at);
        let front = frame(&ctx, &mut window, Vec::new()).into_iter().find(|(text, _)| text == "Front").expect("the front").1.center();
        frame(&ctx, &mut window, vec![Event::PointerMoved(front)]);
        let all = shapes(&ctx, &mut window);
        // The name of the marked face is on the fill of a marked face: 4.5:1 as each text.
        let texts = read(&all, ctx.global_style().visuals.panel_fill);
        let name = texts.iter().find(|p| p.text == "Front" && cube(&ctx).contains(p.at)).expect("the name of the front");
        assert_eq!(name.ground, t.navigator_hover, "{theme:?}: the front is marked");
        assert!(ratio(name.ink, name.ground) >= 4.5, "{theme:?}: the name reads {:.2}:1", ratio(name.ink, name.ground));
        // The ring of the focus is on the disc of the cube, which is on the ground of the view.
        // WCAG 2.1, success criterion 1.4.11: 3:1 for the mark of the focus.
        let middle = cube(&ctx).center();
        let ring = all.iter().find_map(|shape| match shape {
            Shape::Circle(circle) if circle.center == middle && circle.stroke.width == 2.0 => Some(circle.stroke.color),
            _ => None,
        });
        let (ring, disc) = (ring.expect("the ring of the focus"), over(t.overlay, look::view_ground(&ctx.global_style().visuals)));
        assert!(ratio(ring, disc) >= 3.0, "{theme:?}: the ring reads {:.2}:1 on {disc:?}", ratio(ring, disc));
    }
}

/// The pointer that one frame asks for.
fn cursor(ctx: &egui::Context, window: &mut Window) -> egui::CursorIcon {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))), ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    full.platform_output.cursor_icon
}
