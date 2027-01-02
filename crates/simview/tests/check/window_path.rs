//! #9456: the path of the tool over the 3D picture, in a plain egui context:
//! the lines of the moves by their kind and by their place to the playhead,
//! under the tool, and what the view says of a long program. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/scene.rs and src/window/scene/path.rs.
//!
//! Provenance: our own tests over our own fixtures; the contrast of a line
//! as W3C WCAG 2.1 defines it for a graphic (success criterion 1.4.11).

use camcraft_sim::geometry::Point3;
use camcraft_simview::playback::Stage;
use camcraft_simview::viewer::load;
use camcraft_simview::window::{Window, look, path_pen};
use egui::epaint::ColorMode;
use egui::{Color32, Pos2, RawInput, Rect, Shape, Theme};

use super::playback::loaded;
use super::viewer::args;
use super::window_contrast::{over, ratio};
use super::window_layout::{starts, view};
use super::window_playback::{button, drawn, open, playback, words};
use super::{TOOLS, program, tmp};

/// The size of the window in `shapes`.
pub(super) const SIZE: egui::Vec2 = egui::vec2(1100.0, 750.0);

/// Draw one frame and give each shape that it painted, in the order of the painting.
pub(super) fn shapes(ctx: &egui::Context, window: &mut Window) -> Vec<Shape> {
    shapes_in(ctx, window, SIZE, Vec::new())
}

/// The same for a frame that gets `events`.
pub(super) fn shapes_with(ctx: &egui::Context, window: &mut Window, events: Vec<egui::Event>) -> Vec<Shape> {
    shapes_in(ctx, window, SIZE, events)
}

/// The same for a window of `size` points.
pub(super) fn shapes_in(ctx: &egui::Context, window: &mut Window, size: egui::Vec2, events: Vec<egui::Event>) -> Vec<Shape> {
    shapes_of(ctx, window, RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() })
}

/// The same for a frame that gets `input`.
pub(super) fn shapes_of(ctx: &egui::Context, window: &mut Window, input: RawInput) -> Vec<Shape> {
    fn flat(shape: Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(v) => v.into_iter().for_each(|s| flat(s, out)),
            s => out.push(s),
        }
    }
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let mut out = Vec::new();
    full.shapes.into_iter().for_each(|s| flat(s.shape, &mut out));
    out
}

/// A line of the path as a frame paints it: of a rapid or of a feed, at its
/// stage, as one dash or as a whole line, and where it is in the painting.
#[derive(Debug)]
pub(super) struct Line {
    pub rapid: bool,
    pub stage: Stage,
    pub dash: bool,
    pub points: Vec<Pos2>,
    pub index: usize,
}

/// The lower edge of the ribbon. The key of the ribbon has a sample of each
/// kind of line, in the pens of the path: the path itself is under this edge.
const UNDER_RIBBON: f32 = 108.0;

/// Each shape among `shapes` that is in the line of a move.
fn in_pens(shapes: &[Shape]) -> Vec<Line> {
    let kinds = [true, false].into_iter().flat_map(|rapid| [Stage::Done, Stage::Now, Stage::ToCome].map(|stage| (rapid, stage)));
    let pens: Vec<(bool, Stage, egui::Stroke)> = kinds.map(|(rapid, stage)| (rapid, stage, path_pen(rapid, stage))).collect();
    let of = |width: f32, colour: Color32| pens.iter().find(|(.., pen)| pen.width == width && pen.color == colour).map(|(rapid, stage, _)| (*rapid, *stage));
    let line = |(index, shape): (usize, &Shape)| match shape {
        Shape::Path(path) => match path.stroke.color {
            ColorMode::Solid(colour) => of(path.stroke.width, colour).map(|(rapid, stage)| Line { rapid, stage, dash: false, points: path.points.clone(), index }),
            ColorMode::UV(_) => None,
        },
        Shape::LineSegment { points, stroke } => of(stroke.width, stroke.color).map(|(rapid, stage)| Line { rapid, stage, dash: true, points: points.to_vec(), index }),
        _ => None,
    };
    shapes.iter().enumerate().filter_map(line).collect()
}

/// The lines of the path among `shapes`: each line and each dash in the view.
pub(super) fn lines(shapes: &[Shape]) -> Vec<Line> {
    in_pens(shapes).into_iter().filter(|line| line.points.iter().any(|at| at.y >= UNDER_RIBBON)).collect()
}

/// The samples of the key of the ribbon among `shapes`.
pub(super) fn key_lines(shapes: &[Shape]) -> Vec<Line> {
    in_pens(shapes).into_iter().filter(|line| line.points.iter().all(|at| at.y < UNDER_RIBBON)).collect()
}

/// The colour of the dark line or dash under `line`: with its points, painted
/// before it, and wider than it by 1.5 points or more, so that 0.75 points
/// or more of it show at each side of the line.
pub(super) fn dark_under(shapes: &[Shape], line: &Line) -> Option<Color32> {
    let width = path_pen(line.rapid, line.stage).width + 1.5;
    shapes[..line.index].iter().find_map(|shape| match shape {
        Shape::Path(path) if !line.dash && path.points == line.points && path.stroke.width >= width => match path.stroke.color {
            ColorMode::Solid(colour) => Some(colour),
            ColorMode::UV(_) => None,
        },
        Shape::LineSegment { points, stroke } if line.dash && points[..] == line.points[..] && stroke.width >= width => Some(stroke.color),
        _ => None,
    })
}

/// Where the point `p` of the work frame is in the view, from the eye of the picture that is shown.
pub(super) fn seen(ctx: &egui::Context, window: &Window, p: [f64; 3]) -> Pos2 {
    let (rect, picture) = (view(ctx), window.picture().expect("a picture"));
    // The picture is fitted in the view, its aspect kept.
    let size = egui::vec2(picture.w as f32, picture.h as f32);
    let shown = Rect::from_center_size(rect.center(), size * (rect.width() / size.x).min(rect.height() / size.y));
    let (x, y) = picture.camera.project(Point3::new(p[0], p[1], p[2]), f64::from(shown.width()), f64::from(shown.height())).expect("in front of the eye");
    shown.min + egui::vec2(x as f32, y as f32)
}

pub(super) fn near(a: Pos2, b: Pos2) -> bool {
    (a - b).length() < 0.01
}

#[test]
fn the_path_is_drawn_by_the_kind_of_each_move_and_by_its_place_to_the_playhead() {
    let (ctx, mut window) = open(loaded("path-pane.nc", ""));
    drawn(&ctx, &mut window, 0);
    assert!(words(&ctx, &mut window).contains("The tool and its path show through the stock."));
    // At the start each move after the first one is to come. The first one has no length: the tool starts at its end.
    let first = lines(&shapes(&ctx, &mut window));
    let has = |all: &[Line], rapid: bool, stage: Stage| all.iter().filter(|line| line.rapid == rapid && line.stage == stage).count();
    assert!(has(&first, true, Stage::ToCome) > 4 && has(&first, true, Stage::Now) == 0, "the rapids are dashed: {first:?}");
    assert_eq!((has(&first, false, Stage::ToCome), has(&first, false, Stage::Now), has(&first, false, Stage::Done), has(&first, true, Stage::Done)), (1, 0, 0, 0), "{first:?}");
    // A rapid is dashes, and a feed is a whole line: the plunge and the slot are one line of three points.
    assert!(first.iter().all(|line| line.dash == line.rapid), "{first:?}");
    let feeds = first.iter().find(|line| !line.rapid).expect("the feeds");
    let ends = [[-30.0, 0.0, 2.0], [-30.0, 0.0, -2.0], [30.0, 0.0, -2.0]].map(|p| seen(&ctx, &window, p));
    assert!(feeds.points.len() == 3 && feeds.points.iter().zip(ends).all(|(at, want)| near(*at, want)), "{:?} is not {ends:?}", feeds.points);
    // On the rapid down: its dashes are the line in hand, from Z10 to Z2.
    button(&ctx, &mut window, "Step forward");
    drawn(&ctx, &mut window, 1);
    let down = lines(&shapes(&ctx, &mut window));
    let dashes: Vec<&Line> = down.iter().filter(|line| line.stage == Stage::Now).collect();
    assert!(dashes.len() > 2 && dashes.iter().all(|line| line.rapid && line.dash), "{down:?}");
    let ends = [[-30.0, 0.0, 10.0], [-30.0, 0.0, 2.0]].map(|p| seen(&ctx, &window, p));
    let (from, to) = (dashes[0].points[0], dashes[dashes.len() - 1].points[1]);
    assert!(near(from, ends[0]) && (to - ends[0]).length() <= (ends[1] - ends[0]).length() + 0.01, "{from:?} {to:?} is not on {ends:?}");
    // On the slot: the slot is the line in hand, from X-30 to X30 at Z-2, and the plunge is done.
    for _ in 0..2 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 3);
    let on_slot = lines(&shapes(&ctx, &mut window));
    assert_eq!((has(&on_slot, false, Stage::Now), has(&on_slot, false, Stage::Done), has(&on_slot, false, Stage::ToCome)), (1, 1, 0), "{on_slot:?}");
    assert!(has(&on_slot, true, Stage::Done) > 2 && has(&on_slot, true, Stage::ToCome) > 2 && has(&on_slot, true, Stage::Now) == 0, "{on_slot:?}");
    let slot = on_slot.iter().find(|line| line.stage == Stage::Now).expect("the slot");
    let ends = [[-30.0, 0.0, -2.0], [30.0, 0.0, -2.0]].map(|p| seen(&ctx, &window, p));
    assert!(slot.points.len() == 2 && near(slot.points[0], ends[0]) && near(slot.points[1], ends[1]), "{:?} is not {ends:?}", slot.points);
    // A line to come is 1 point wide, a line that is done is 2, and the line in hand is 3. A feed is in
    // the green of CamCraft's toolpath, and a rapid is in its near white, as the key of the ribbon names them.
    for (rapid, colour) in [(false, Color32::from_rgb(51, 217, 89)), (true, Color32::from_rgb(242, 242, 242))] {
        assert_eq!([Stage::ToCome, Stage::Done, Stage::Now].map(|stage| path_pen(rapid, stage)), [1.0_f32, 2.0, 3.0].map(|width| egui::Stroke::new(width, colour)), "rapid: {rapid}");
    }
    // The moves to come are painted first, and the line in hand last, over each other line.
    let first_of = |stage: Stage| on_slot.iter().filter(|line| line.stage == stage).map(|line| line.index).min();
    let last_of = |stage: Stage| on_slot.iter().filter(|line| line.stage == stage).map(|line| line.index).max();
    assert!(last_of(Stage::ToCome) < first_of(Stage::Done) && last_of(Stage::Done) < first_of(Stage::Now), "{on_slot:?}");
    // At the end each move is done.
    for _ in 0..2 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 5);
    let done = lines(&shapes(&ctx, &mut window));
    assert!(!done.is_empty() && done.iter().all(|line| line.stage == Stage::Done), "{done:?}");
}

#[test]
fn the_path_is_over_the_picture_and_under_the_tool_and_in_the_view() {
    let (ctx, mut window) = open(loaded("path-order.nc", ""));
    drawn(&ctx, &mut window, 0);
    let all = shapes(&ctx, &mut window);
    let path = lines(&all);
    let image = all.iter().position(|s| s.texture_id() != egui::TextureId::default()).expect("the image");
    // The outline of the tool: a black line of 3 points under a white line.
    let ink = |shape: &Shape| match shape {
        Shape::Path(p) => match p.stroke.color {
            ColorMode::Solid(colour) => Some((p.stroke.width, colour)),
            ColorMode::UV(_) => None,
        },
        _ => None,
    };
    let tool = all.iter().position(|shape| ink(shape) == Some((3.0, Color32::BLACK))).expect("the tool");
    let (from, to) = (path.iter().map(|line| line.index).min().expect("a path"), path.iter().map(|line| line.index).max().expect("a path"));
    assert!(image < from && to < tool, "the image is shape {image}, the path is {from} to {to}, the tool starts at {tool}");
    // The first move of a program has no length, and it is the move in hand
    // here. It has no line: no line of the path has two points at one place.
    let still = |shape: &Shape| matches!(shape, Shape::Path(p) if p.points.windows(2).any(|pair| pair[0] == pair[1]));
    assert!(!all[image..tool].iter().any(still), "a line with no length is painted");
    // Each line and each dash has a dark one under it: wider, with the same
    // points, and painted after the picture and before it. A dash of a rapid
    // has a dark dash, so that a rapid is a dashed line on a light ground also.
    assert!(path.iter().any(|line| line.dash) && path.iter().any(|line| !line.dash), "{path:?}");
    for line in &path {
        let dark = dark_under(&all[image..], &Line { index: line.index - image, points: line.points.clone(), ..*line });
        assert!(dark.is_some_and(|colour| colour.r() == 0 && colour.g() == 0 && colour.b() == 0 && colour.a() > 0), "no dark line under {line:?}");
    }
    // No point of the path is out of the view.
    let rect = view(&ctx).expand(0.01);
    assert!(path.iter().all(|line| line.points.iter().all(|at| rect.contains(*at))), "{path:?}");
    // A rapid to a place far out of the view is cut at the edge of the view:
    // its dashes go on to the edge, to less than a dash and a gap from it, and
    // not over it.
    let (ctx, mut window) = open(loaded("path-far.nc", "G0 Z10.\nG0 X350.\n"));
    drawn(&ctx, &mut window, 0);
    let all = shapes(&ctx, &mut window);
    let (far, rect) = (lines(&all), view(&ctx));
    assert!(far.len() > 4 && far.iter().all(|line| line.points.iter().all(|at| rect.expand(0.01).contains(*at))), "{rect:?}: {far:?}");
    let to_edge = |at: &Pos2| [at.x - rect.left(), rect.right() - at.x, at.y - rect.top(), rect.bottom() - at.y].into_iter().fold(f32::INFINITY, f32::min);
    let nearest = far.iter().flat_map(|line| line.points.iter().map(to_edge)).fold(f32::INFINITY, f32::min);
    assert!(nearest < 10.01, "the path stops {nearest} points before an edge of {rect:?}");
}

#[test]
fn a_view_with_many_rapids_has_longer_dashes_and_not_more_of_them() {
    // 200 rapids to and fro over the part, each over 160 points long in the
    // view: with a dash and its gap of 10 points, more than 3200 dashes.
    let rapids = "G0 Z10.\n".to_owned() + &"G0 X-30.\nG0 X30.\n".repeat(100);
    let (ctx, mut window) = open(loaded("path-dashes.nc", &rapids));
    drawn(&ctx, &mut window, 0);
    let all = lines(&shapes(&ctx, &mut window));
    let dashes: Vec<&Line> = all.iter().filter(|line| line.dash).collect();
    let length: f32 = dashes.iter().map(|line| (line.points[1] - line.points[0]).length()).sum();
    assert!(length > 0.6 * 32000.0, "the rapids are {length} points of dashes");
    // The view paints 3000 dashes at the most, and one more where a corner of the path cuts a dash.
    assert!(dashes.len() > 2500 && dashes.len() <= 3000 + 205, "{} dashes", dashes.len());
}

#[test]
fn the_line_of_each_move_reads_on_the_line_under_it_on_each_ground_in_both_themes() {
    for theme in [Theme::Light, Theme::Dark] {
        let (ctx, mut window) = open(loaded("path-reads.nc", ""));
        look::install(&ctx);
        ctx.set_theme(theme);
        // The layout is at rest with the new letters before the first click.
        drawn(&ctx, &mut window, 0);
        // What a line of the path can be on: the ground of the view, the
        // lightest grey of the picture of the stock, and white.
        let grounds = [look::view_ground(&ctx.global_style().visuals), Color32::from_rgb(220, 220, 228), Color32::WHITE];
        let mut kinds = Vec::new();
        // At the start, on the rapid down and on the slot: a feed and a rapid at each stage.
        for (steps, at) in [(0, 0), (1, 1), (2, 3)] {
            for _ in 0..steps {
                button(&ctx, &mut window, "Step forward");
            }
            drawn(&ctx, &mut window, at);
            let all = shapes(&ctx, &mut window);
            for line in lines(&all) {
                let pen = path_pen(line.rapid, line.stage);
                let dark = dark_under(&all, &line).unwrap_or_else(|| panic!("{theme:?}: no wider line under {line:?}"));
                for ground in grounds {
                    // The dark line on the ground, and the line on the dark line.
                    let band = over(dark, ground);
                    let read = ratio(over(pen.color, band), band);
                    assert!(read >= 3.0, "{theme:?}: {:?} of a {} reads {read:.2}:1 on {ground:?}", line.stage, if line.rapid { "rapid" } else { "feed" });
                }
                if !kinds.contains(&(line.rapid, line.stage)) {
                    kinds.push((line.rapid, line.stage));
                }
            }
        }
        assert_eq!(kinds.len(), 6, "{theme:?}: a feed and a rapid at each stage: {kinds:?}");
    }
}

#[test]
fn a_path_of_more_chords_than_the_view_draws_says_which_moves_it_shows() {
    // 130 full circles at the end of the slot: 260 half circles of 24 chords each, and the 5 moves of the slot.
    // The 4 moves before them and 249 half circles are 5980 chords, and one more is over the 6000.
    let (ctx, mut window) = open(loaded("path-pane-long.nc", &"G2 I-4. J0. F600.\n".repeat(130)));
    drawn(&ctx, &mut window, 0);
    let note = playback(&window).path_at(0).note().expect("the path does not show each move");
    assert_eq!(note, "The path shows the moves 1 to 253 of 265, about the playhead.");
    // The view says it on its card of notes: in the view, at its right side.
    let (said, rect) = (starts(&ctx, &mut window, "The path shows the moves"), view(&ctx));
    assert!(rect.contains_rect(said) && said.left() > rect.center().x, "{said:?} {rect:?}");
    // With the path off, the view does not say it.
    button(&ctx, &mut window, "Toolpath");
    assert!(!words(&ctx, &mut window).contains("The path shows"));
    // The slot program has each of its moves in the path: no note.
    let (ctx, mut window) = open(loaded("path-pane-short.nc", ""));
    drawn(&ctx, &mut window, 0);
    assert!(!words(&ctx, &mut window).contains("The path shows"));
}

#[test]
fn a_feed_with_no_length_has_no_line() {
    // The first move of this program is a feed. A first move has no length: the tool starts at its end.
    let nc = program("").replace("G0 X-30. Y0. Z10.", "G1 X-30. Y0. Z10. F600.");
    let (ctx, mut window) = open(load(&args(&tmp("path-still.nc", &nc), TOOLS)).expect("the inputs are good"));
    drawn(&ctx, &mut window, 0);
    // The model has the move in hand: a run of a feed, with two points at one place.
    let path = playback(&window).path_at(0);
    let still = path.runs.iter().find(|run| run.stage == Stage::Now).expect("the move in hand");
    assert!(!still.rapid && still.points.len() == 2 && still.points[0] == still.points[1], "{still:?}");
    // The view has no line for it: each line is of a move to come, and no line has two points at one place.
    // A rapid with no length does not show this: a dashed line with no length has no dash.
    let painted = lines(&shapes(&ctx, &mut window));
    assert!(!painted.is_empty() && painted.iter().all(|line| line.stage == Stage::ToCome && line.points.windows(2).all(|pair| pair[0] != pair[1])), "{painted:?}");
}

#[test]
fn the_path_is_made_for_a_new_picture_and_not_for_each_frame() {
    let (ctx, mut window) = open(loaded("path-made.nc", ""));
    drawn(&ctx, &mut window, 0);
    let made = playback(&window).path_builds();
    assert!(made > 0 && !lines(&shapes(&ctx, &mut window)).is_empty(), "the path of the first picture");
    // The window is at rest: frames with no event, and a frame with the pointer over the view, make no path.
    let middle = view(&ctx).center();
    for events in [Vec::new(), Vec::new(), vec![egui::Event::PointerMoved(middle)], Vec::new()] {
        assert!(!lines(&shapes_with(&ctx, &mut window, events)).is_empty(), "each frame paints the path");
    }
    assert_eq!(playback(&window).path_builds(), made, "frames with no new picture");
    // The picture of the next move has a path of its own.
    button(&ctx, &mut window, "Step forward");
    drawn(&ctx, &mut window, 1);
    assert!(playback(&window).path_builds() > made);
}
