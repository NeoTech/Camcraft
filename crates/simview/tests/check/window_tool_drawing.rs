//! #9456: the side view of a tool in its pop-up, in a plain egui context: the
//! stack to scale, the end of the cutter, the gauge line and the names of the
//! parts. Run with `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/tools/drawing.rs.
//!
//! Provenance: our own tests over our own fixtures; the outlines are the
//! plain shapes of an end mill, a ball mill, a bull nose mill and a twist
//! drill, and the height of a drill point is `r / tan(angle / 2)`.

use camcraft_simview::check::args::{Parsed, parse};
use camcraft_simview::viewer::{Model, load};
use egui::{Color32, Pos2, Rect, Shape};

use super::job::{Job, job, nc, tool};
use super::window_path::shapes;
use super::window_playback::frame;
use super::window_tool_popup::{open_tool, settle};
use super::window_tools::{listed, mapped};

/// What the drawing painted.
struct Drawn {
    /// The outline of the cutter that is filled: its corners.
    cutter: Vec<Pos2>,
    /// The shank and the holder, from the tip up.
    parts: Vec<Rect>,
    all: Vec<Shape>,
    texts: Vec<(String, Rect)>,
}

/// Open the pop-up of T`n` of `model` and read its drawing.
fn drawn(model: Model, n: u32) -> Drawn {
    let (ctx, mut window) = listed(model);
    open_tool(&ctx, &mut window, n);
    settle(&ctx, &mut window);
    let all = shapes(&ctx, &mut window);
    let fill = ctx.global_style().visuals.extreme_bg_color;
    let cutters: Vec<Vec<Pos2>> = all
        .iter()
        .filter_map(|s| match s {
            Shape::Path(p) if p.closed && p.fill == fill => Some(p.points.clone()),
            _ => None,
        })
        .collect();
    let [cutter] = &cutters[..] else { panic!("one cutter: {cutters:?}") };
    let mut parts: Vec<Rect> = all
        .iter()
        .filter_map(|s| match s {
            // Its line is on its edge, as that of the cutter: equal diameters look equal.
            Shape::Rect(r) if r.fill == fill && r.stroke.width == 1.5 && r.stroke_kind == egui::StrokeKind::Middle => Some(r.rect),
            _ => None,
        })
        .collect();
    parts.sort_by(|a, b| b.bottom().total_cmp(&a.bottom()));
    let painted = frame(&ctx, &mut window, Vec::new());
    let head = painted.iter().position(|(t, _)| *t == format!("Tool T{n}")).expect("the pop-up");
    Drawn { cutter: cutter.clone(), parts, all, texts: painted[head..].to_vec() }
}

fn bounds(points: &[Pos2]) -> Rect {
    Rect::from_points(points)
}

impl Drawn {
    fn text(&self, text: &str) -> Option<Rect> {
        self.texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r)
    }

    /// The heights in the picture of the dashes of the gauge line.
    fn dashes(&self) -> Vec<f32> {
        self.all
            .iter()
            .filter_map(|s| match s {
                Shape::LineSegment { points, stroke } if stroke.width == 1.0 && points[0].y == points[1].y && (points[1].x - points[0].x - 4.0).abs() < 0.1 => Some(points[0].y),
                _ => None,
            })
            .collect()
    }
}

impl Drawn {
    /// The left end of the first dash of the gauge line and the right end of the last one.
    fn dash_ends(&self) -> (f32, f32) {
        let line = self.dashes()[0];
        let ends = self.all.iter().filter_map(|s| match s {
            Shape::LineSegment { points, .. } if points[0].y == line && points[1].y == line => Some((points[0].x, points[1].x)),
            _ => None,
        });
        ends.fold((f32::MAX, f32::MIN), |(l, r), (a, b)| (l.min(a), r.max(b)))
    }

    /// The lines that mark the flutes: each goes up over the whole width of the cutter.
    fn flutes(&self) -> Vec<[Pos2; 2]> {
        let cutter = bounds(&self.cutter);
        let across = |p: &[Pos2; 2]| (p[0].x - cutter.left()).abs() < 0.1 && (p[1].x - cutter.right()).abs() < 0.1 && p[1].y < p[0].y;
        self.all.iter().filter_map(|s| if let Shape::LineSegment { points, .. } = s { Some(*points) } else { None }).filter(across).collect()
    }
}

#[test]
fn lines_mark_the_flutes_over_the_end_and_in_the_cutter_only() {
    for (name, tools, end) in [("draw-flutes.nc", "T1=10:flute=30:shank=10x20:holder=40x50:center-cut", 0.0), ("draw-flutes-ball.nc", "T1=10:ball:flute=30", 5.0)] {
        let d = drawn(mapped(name, tools, ""), 1);
        let (cutter, lines) = (bounds(&d.cutter), d.flutes());
        let mm = cutter.width() / 10.0;
        assert!(lines.len() >= 2, "{tools}: {lines:?}");
        for [low, high] in &lines {
            assert!(high.y >= cutter.top() && low.y < cutter.bottom() - end * mm, "{tools}: {low:?} {high:?} {cutter:?}");
        }
    }
    let d = of_job(0.0, r#""kind":"drill","tip_angle_deg":118,"#);
    let (cutter, lines) = (bounds(&d.cutter), d.flutes());
    let cone = 5.0 / 59.0_f32.to_radians().tan() * cutter.width() / 10.0;
    assert!(!lines.is_empty() && lines.iter().all(|[low, _]| low.y < cutter.bottom() - cone), "{lines:?} {cutter:?}");
    // A cutter so thin that the lines would be one grey area has none.
    let d = drawn(mapped("draw-flutes-thin.nc", "T1=0.5:flute=40:holder=40x50:center-cut", ""), 1);
    assert!(d.flutes().is_empty(), "{:?}", d.flutes());
}

/// The points per mm of `rect`, which is `wide` by `high` mm.
fn scale(rect: Rect, wide: f32, high: f32) -> f32 {
    let (x, y) = (rect.width() / wide, rect.height() / high);
    assert!((x - y).abs() < 0.01, "one scale for both ways: {x} and {y} for {rect:?}");
    x
}

#[test]
fn the_stack_is_to_scale_with_the_holder_over_the_shank_over_the_cutter() {
    let d = drawn(mapped("draw-scale.nc", "T1=10:flute=20:holder=40x50:center-cut,T3=8:flute=15:shank=6x10:holder=40x50", ""), 3);
    let cutter = bounds(&d.cutter);
    let [shank, holder] = d.parts[..] else { panic!("{:?}", d.parts) };
    let s = scale(cutter, 8.0, 15.0);
    assert!((scale(shank, 6.0, 10.0) - s).abs() < 0.01 && (scale(holder, 40.0, 50.0) - s).abs() < 0.01);
    assert!((holder.bottom() - shank.top()).abs() < 0.1 && (shank.bottom() - cutter.top()).abs() < 0.1, "{holder:?} {shank:?} {cutter:?}");
    assert!((cutter.center().x - shank.center().x).abs() < 0.1 && (cutter.center().x - holder.center().x).abs() < 0.1);
    // As large as its room: 76 points wide here, and not higher than the drawing.
    assert!((holder.width() - 76.0).abs() < 0.5 && cutter.bottom() - holder.top() <= 230.5, "{holder:?} {cutter:?}");
    // The gauge line is at the top of the holder.
    let dashes = d.dashes();
    assert!(dashes.len() > 5 && dashes.iter().all(|y| (y - holder.top()).abs() < 0.5), "{dashes:?} {holder:?}");
    let ends = d.dash_ends();
    assert!(ends.0 < holder.left() - 10.0 && ends.1 > holder.right() + 6.0, "it goes past the holder: {ends:?} {holder:?}");
    // Each name is at the right of the drawing, at the middle of its part.
    for (name, at) in [("flutes", cutter.center().y), ("shank", shank.center().y), ("holder", holder.center().y), ("gauge line", holder.top())] {
        let word = d.text(name).unwrap_or_else(|| panic!("{name}: {:?}", d.texts));
        assert!(word.left() > holder.right() && (word.center().y - at).abs() < 2.0, "{name}: {word:?} {at}");
    }
    assert!(d.text("length not stated").is_none());
}

#[test]
fn a_tall_tool_is_as_high_as_its_room() {
    let d = drawn(mapped("draw-tall.nc", "T1=10:flute=100:holder=12x200:center-cut", ""), 1);
    let (cutter, holder) = (bounds(&d.cutter), d.parts[0]);
    scale(holder, 12.0, 200.0);
    scale(cutter, 10.0, 100.0);
    assert!((cutter.bottom() - holder.top() - 230.0).abs() < 1.0, "{cutter:?} {holder:?}");
}

#[test]
fn the_names_of_short_parts_do_not_lie_on_each_other() {
    let d = drawn(mapped("draw-names.nc", "T1=10:flute=1:shank=10x1:holder=40x100:center-cut", ""), 1);
    let words = ["gauge line", "holder", "shank", "flutes"].map(|n| d.text(n).unwrap_or_else(|| panic!("{n}: {:?}", d.texts)));
    for pair in words.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.1, "from the top down, apart: {words:?}");
    }
}

#[test]
fn a_tool_with_no_holder_has_no_gauge_line() {
    let d = drawn(mapped("draw-no-holder.nc", "T1=10:flute=20:center-cut", ""), 1);
    assert!(d.parts.is_empty() && d.dashes().is_empty(), "{:?}", d.parts);
    assert!(d.text("flutes").is_some());
    for name in ["gauge line", "holder", "shank", "length not stated"] {
        assert!(d.text(name).is_none(), "{name}: {:?}", d.texts);
    }
}

#[test]
fn a_tool_with_no_flute_length_is_a_cutter_with_an_open_top() {
    for tools in ["T1=10", "T1=10:holder=40x50"] {
        let d = drawn(mapped("draw-open.nc", tools, ""), 1);
        let cutter = bounds(&d.cutter);
        // The cutter alone, three diameters high.
        scale(cutter, 10.0, 30.0);
        assert!(d.parts.is_empty() && d.dashes().is_empty(), "{tools}");
        let said = d.text("length not stated").expect("the words");
        assert!(said.bottom() <= cutter.top(), "{said:?} {cutter:?}");
        for name in ["flutes", "gauge line", "holder"] {
            assert!(d.text(name).is_none(), "{tools}: {name}");
        }
        // No line closes the top: the outline is open, and a broken line is over it.
        let lines: Vec<(bool, Color32, &Vec<Pos2>)> = d
            .all
            .iter()
            .filter_map(|s| match s {
                Shape::Path(p) if !p.closed && bounds(&p.points).x_range() == cutter.x_range() => Some((p.stroke.width == 1.5, p.fill, &p.points)),
                _ => None,
            })
            .collect();
        let [(true, _, outline), (false, _, broken)] = &lines[..] else { panic!("{tools}: {lines:?}") };
        assert!(outline.first().is_some_and(|p| p.y == cutter.top()) && outline.last().is_some_and(|p| p.y == cutter.top()), "{outline:?}");
        assert!(broken.iter().any(|p| p.y < cutter.top() - 1.0) && bounds(broken).bottom() == cutter.top(), "{broken:?}");
        let closed = d.all.iter().any(|s| matches!(s, Shape::Path(p) if p.closed && p.points == d.cutter && p.stroke.width > 0.0));
        assert!(!closed, "{tools}");
    }
}

/// Each corner of the cutter in mm: from the axis, and over the tip.
fn in_mm(d: &Drawn, wide: f32) -> Vec<[f32; 2]> {
    let around = bounds(&d.cutter);
    let s = around.width() / wide;
    d.cutter.iter().map(|p| [(p.x - around.center().x) / s, (around.bottom() - p.y) / s]).collect()
}

/// The width in mm of the flat of the outline at the tip.
fn flat_at_tip(points: &[[f32; 2]]) -> f32 {
    let low: Vec<f32> = points.iter().filter(|p| p[1].abs() < 0.01).map(|p| p[0]).collect();
    low.iter().copied().fold(f32::MIN, f32::max) - low.iter().copied().fold(f32::MAX, f32::min)
}

/// The outline goes from the left shoulder to the right shoulder, never back.
fn left_to_right(points: &[[f32; 2]]) {
    assert!(points.windows(2).all(|w| w[1][0] >= w[0][0] - 0.01), "{points:?}");
}

#[test]
fn a_flat_end_is_flat_and_a_ball_end_is_half_a_circle() {
    let flat = in_mm(&drawn(mapped("draw-flat.nc", "T1=10:flute=20:holder=40x50:center-cut", ""), 1), 10.0);
    left_to_right(&flat);
    assert!((flat_at_tip(&flat) - 10.0).abs() < 0.01 && flat.len() == 4, "{flat:?}");
    let ball = in_mm(&drawn(mapped("draw-ball.nc", "T1=10:ball:flute=20:holder=40x50", ""), 1), 10.0);
    left_to_right(&ball);
    assert!(flat_at_tip(&ball) < 0.01 && ball.len() > 12, "{ball:?}");
    for [x, h] in ball.iter().copied().filter(|p| p[1] < 5.0) {
        assert!((x.hypot(h - 5.0) - 5.0).abs() < 0.01, "{x} {h}");
    }
}

#[test]
fn a_ball_with_a_flute_shorter_than_its_radius_still_has_its_round_end() {
    let d = drawn(mapped("draw-stub.nc", "T1=10:ball:flute=2", ""), 1);
    scale(bounds(&d.cutter), 10.0, 5.0);
    // The shoulders are where the half circle ends: no side goes back up.
    let points = in_mm(&d, 10.0);
    for shoulder in [points[0], points[points.len() - 1]] {
        assert!((shoulder[1] - 5.0).abs() < 0.01, "{points:?}");
    }
}

/// The drawing of T1 of a sim job: `corner` and `more` state its end.
fn of_job(corner: f64, more: &str) -> Drawn {
    let holder = r#""holder":{"segments":[{"height_mm":30,"dia_lower_mm":20,"dia_upper_mm":20},{"height_mm":20,"dia_lower_mm":40,"dia_upper_mm":40}]}"#;
    let t1 = tool("1", 10.0, corner, &format!(r#",{more}"stickout_mm":20,{holder}"#));
    let dir = Job { tools: vec![t1], solids: vec![], ..job() }.write();
    let file = nc("G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 X0. Y0.\nG0 Z10.\nM30\n");
    let raw: Vec<String> = [file.as_str(), "--job", &dir, "--dialect", "fanuc"].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    drawn(load(&a).expect("the inputs are good"), 1)
}

#[test]
fn a_bull_nose_has_its_corner_and_each_holder_segment_of_a_job_is_drawn() {
    let d = of_job(2.0, "");
    assert!(d.text("10 mm bull, corner 2").is_some(), "{:?}", d.texts);
    let points = in_mm(&d, 10.0);
    left_to_right(&points);
    assert!((flat_at_tip(&points) - 6.0).abs() < 0.01, "{points:?}");
    for [x, h] in points.iter().copied().filter(|p| p[1] < 2.0) {
        assert!(((x.abs() - 3.0).hypot(h - 2.0) - 2.0).abs() < 0.01, "{x} {h}");
    }
    let [low, high] = d.parts[..] else { panic!("{:?}", d.parts) };
    let s = scale(low, 20.0, 30.0);
    assert!((scale(high, 40.0, 20.0) - s).abs() < 0.01 && (high.bottom() - low.top()).abs() < 0.1, "{low:?} {high:?}");
    // One name for the holder, at the middle of its two segments.
    assert_eq!(d.texts.iter().filter(|(t, _)| t == "holder").count(), 1);
    let middle = 0.5 * (high.top() + low.bottom());
    assert!((d.text("holder").expect("the name").center().y - middle).abs() < 2.0);
}

#[test]
fn a_drill_has_the_cone_of_its_point() {
    let d = of_job(0.0, r#""kind":"drill","tip_angle_deg":118,"#);
    for said in ["10 mm drill, 118 degrees", "point of 118 degrees"] {
        assert!(d.text(said).is_some(), "{said:?}: {:?}", d.texts);
    }
    let points = in_mm(&d, 10.0);
    let cone = 5.0 / 59.0_f32.to_radians().tan();
    let [[_, top], [left, from], [tip, at], [right, to], [_, end]] = points[..] else { panic!("{points:?}") };
    assert!((left + 5.0).abs() < 0.01 && tip.abs() < 0.01 && at.abs() < 0.01 && (right - 5.0).abs() < 0.01, "{points:?}");
    assert!((from - cone).abs() < 0.01 && (to - cone).abs() < 0.01 && (top - 20.0).abs() < 0.01 && (end - 20.0).abs() < 0.01, "{points:?}");
}
