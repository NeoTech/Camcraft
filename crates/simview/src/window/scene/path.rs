//! The path of the tool over the 3D picture (#9456): a feed as a line and a
//! rapid as a dashed line, each with a dark line under it so that it reads
//! on any ground. A move to come is thin, a move that is done is wider, and
//! the move at the playhead is the widest. The colours name a kind of
//! move. Neither means good or bad.
//! Provenance: our own painting over egui's painter. The two colours are
//! those of CamCraft's toolpath on a dark ground. The cut of a line at the
//! edge of the view is the Liang-Barsky parametric clip (textbook).

use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui, vec2};

use crate::playback::{Camera, Path, Picture, Playback, Stage};

/// The colours of a feed and of a rapid.
const FEED: Color32 = Color32::from_rgb(51, 217, 89);
const RAPID: Color32 = Color32::from_rgb(242, 242, 242);
/// A dash of a rapid and the gap after it, in points, and the most dashes of
/// one picture: a path with more has longer dashes.
const DASH: f32 = 6.0;
const GAP: f32 = 4.0;
const DASHES: f32 = 3000.0;

/// The line of a move: its colour says the kind of the move, and its width
/// says where the move is to the playhead.
#[must_use]
pub fn pen(rapid: bool, stage: Stage) -> Stroke {
    let colour = if rapid { RAPID } else { FEED };
    match stage {
        Stage::ToCome => Stroke::new(1.0, colour),
        Stage::Done => Stroke::new(2.0, colour),
        Stage::Now => Stroke::new(3.0, colour),
    }
}

/// The dark line under the line of a move: wider than the line, and dark
/// enough for each of the two colours on a white ground also.
fn under(stage: Stage) -> Stroke {
    match stage {
        Stage::ToCome => Stroke::new(2.5, Color32::from_black_alpha(170)),
        Stage::Done => Stroke::new(4.0, Color32::from_black_alpha(170)),
        Stage::Now => Stroke::new(5.5, Color32::from_black_alpha(200)),
    }
}

/// `line` in `stroke`: whole for a feed, and in dashes for a rapid.
fn stroked(out: &mut Vec<Shape>, line: &[Pos2], rapid: bool, stroke: Stroke, scale: f32) {
    if rapid {
        out.extend(Shape::dashed_line(line, stroke, DASH * scale, GAP * scale));
    } else {
        out.push(Shape::line(line.to_vec(), stroke));
    }
}

/// A sample of the line of a move that is done, across the middle of `rect`:
/// the key of the ribbon shows one of a feed and one of a rapid.
pub(in crate::window) fn sample(painter: &egui::Painter, rect: Rect, rapid: bool) {
    let line = [rect.left_center(), rect.right_center()];
    let mut out = Vec::new();
    for stroke in [under(Stage::Done), pen(rapid, Stage::Done)] {
        stroked(&mut out, &line, rapid, stroke, 1.0);
    }
    painter.extend(out);
}

/// The path as it was drawn for one picture in one place. A frame that
/// changes neither draws these shapes again.
pub(super) struct Drawn {
    key: (usize, Camera, Rect, Rect),
    shapes: Vec<Shape>,
    note: Option<String>,
}

/// The part of the line from `a` to `b` that is in `rect`.
fn clipped(rect: Rect, a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    for (p, q) in [(-d.x, a.x - rect.left()), (d.x, rect.right() - a.x), (-d.y, a.y - rect.top()), (d.y, rect.bottom() - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    // An end that is in the view is the end itself, so that the next line starts on it.
    (t0 <= t1).then(|| [if t0 > 0.0 { a + d * t0 } else { a }, if t1 < 1.0 { a + d * t1 } else { b }])
}

/// The lines of `path` in `rect`, from the eye `camera` of a picture that is
/// shown in `shown`: the moves to come first, the move at the playhead last.
fn shapes(rect: Rect, shown: Rect, camera: &Camera, path: &Path) -> Vec<Shape> {
    let (w, h) = (f64::from(shown.width()), f64::from(shown.height()));
    let place = |(x, y): (f64, f64)| shown.min + vec2(x as f32, y as f32);
    // Each run as the lines of it that are in the view.
    let seen = |points: &[camcraft_sim::geometry::Point3]| {
        let mut lines: Vec<Vec<Pos2>> = Vec::new();
        for pair in points.windows(2) {
            let [p, q] = pair else { continue };
            let Some([a, b]) = camera.project_line([*p, *q], w, h) else { continue };
            let Some([a, b]) = clipped(rect, place(a), place(b)) else { continue };
            if a == b {
                // A move with no length in the view has no line.
                continue;
            }
            match lines.last_mut() {
                Some(line) if line.last() == Some(&a) => line.push(b),
                _ => lines.push(vec![a, b]),
            }
        }
        lines
    };
    let runs: Vec<(bool, Stage, Vec<Vec<Pos2>>)> = path.runs.iter().map(|run| (run.rapid, run.stage, seen(&run.points))).collect();
    let length = |line: &Vec<Pos2>| line.windows(2).map(|pair| pair.first().zip(pair.last()).map_or(0.0, |(a, b)| (*b - *a).length())).sum::<f32>();
    let dashed: f32 = runs.iter().filter(|(rapid, ..)| *rapid).flat_map(|(.., lines)| lines.iter().map(length)).sum();
    let scale = (dashed / ((DASH + GAP) * DASHES)).max(1.0);
    let mut out = Vec::new();
    for stage in [Stage::ToCome, Stage::Done, Stage::Now] {
        // The dark lines of a stage first: no dark line is over a line of its stage.
        for dark in [true, false] {
            for (rapid, _, lines) in runs.iter().filter(|(_, at, _)| *at == stage) {
                let stroke = if dark { under(stage) } else { pen(*rapid, stage) };
                for line in lines {
                    stroked(&mut out, line, *rapid, stroke, scale);
                }
            }
        }
    }
    out
}

/// Paint the path over `picture`, which is shown in `shown` in the view
/// `rect`: from the picture's own eye and at its playhead, as the tool is.
/// Gives what to say of a path that does not show each move of the program.
pub(super) fn show(ui: &Ui, rect: Rect, shown: Rect, playback: &Playback, picture: &Picture, drawn: &mut Option<Drawn>) -> Option<String> {
    let key = (picture.at, picture.camera, rect, shown);
    if drawn.as_ref().is_none_or(|last| last.key != key) {
        let path = playback.path_at(picture.at);
        *drawn = Some(Drawn { key, shapes: shapes(rect, shown, &picture.camera, &path), note: path.note() });
    }
    let drawn = drawn.as_ref()?;
    ui.painter_at(rect).extend(drawn.shapes.iter().cloned());
    drawn.note.clone()
}
