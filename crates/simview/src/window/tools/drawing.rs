//! The side view of a tool in its pop-up (#9456): the stack to scale, tip
//! down, with the end of the cutter, a name at each part, and the gauge line
//! where the whole length is known. A tool that states no flute length shows
//! its cutter with an open top: no part has a known height over the tip.
//! Provenance: our own drawing over egui's painter. The outlines are the
//! plain shapes of an end mill, a ball mill, a bull nose mill and a twist
//! drill, as a machining handbook draws them.

use egui::{Align2, Pos2, Rect, Role, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, WidgetInfo, pos2, vec2};

use super::super::weak;
use super::name;
use crate::viewer::{Band, End, Part, ToolRow};

/// The room of the drawing in points, the part of its width that has the
/// names of the parts, and the room at each edge.
pub(super) const SIZE: egui::Vec2 = vec2(190.0, 250.0);
const NAMES_W: f32 = 70.0;
const INSET: f32 = 10.0;
/// How far the gauge line goes past the widest part at each side.
const GAUGE_OUT: f32 = 12.0;
/// The height of a cutter with no stated length, in diameters, and the room
/// over it for the words that say so.
const OPEN_HEIGHT: f64 = 3.0;
const OPEN_WORDS: f32 = 18.0;
/// The steps of a quarter of a circle.
const ARC: u32 = 12;

/// The outline of a cutter of radius `r` and height `top`: from its left
/// shoulder down, about its end, and up to its right shoulder. Each point is
/// its distance from the axis and its height over the tip, in mm.
fn cutter(end: End, r: f64, top: f64) -> Vec<[f64; 2]> {
    let arc = |centre: [f64; 2], radius: f64, from: f64| {
        (0..=ARC).map(move |i| {
            let angle = (from + 90.0 * f64::from(i) / f64::from(ARC)).to_radians();
            [centre[0] + radius * angle.cos(), centre[1] + radius * angle.sin()]
        })
    };
    let mut points = vec![[-r, top]];
    match end {
        End::Flat => points.extend([[-r, 0.0], [r, 0.0]]),
        // Half a circle about the point that is one radius over the tip.
        End::Ball => points.extend(arc([0.0, r], r, 180.0).chain(arc([0.0, r], r, 270.0))),
        End::Bull(corner) => {
            let corner = corner.min(r);
            points.extend(arc([corner - r, corner], corner, 180.0).chain(arc([r - corner, corner], corner, 270.0)));
        }
        End::Drill(_) => {
            let cone = end_height(end, r).min(top);
            points.extend([[-r, cone], [0.0, 0.0], [r, cone]]);
        }
    }
    points.push([r, top]);
    points.dedup();
    points
}

/// The least height of a cutter with `end`: under it the end has no room.
fn least(end: End, r: f64) -> f64 {
    match end {
        End::Ball => r,
        End::Bull(corner) => corner.min(r),
        End::Flat | End::Drill(_) => 0.0,
    }
}

/// The height over the tip where the round or the point of `end` stops.
fn end_height(end: End, r: f64) -> f64 {
    match end {
        End::Drill(point) => r / (0.5 * point).to_radians().tan(),
        _ => least(end, r),
    }
}

/// How far a line that marks the flutes goes up over the width of the cutter.
fn rise(r: f64) -> f64 {
    1.6 * r
}

/// The lines that mark the flutes: each goes up from the left side to the
/// right side, over the end of the cutter and not over `top`.
fn flutes(end: End, r: f64, top: f64) -> Vec<[[f64; 2]; 2]> {
    let low = end_height(end, r) + 0.2 * r;
    (0..).map(|i| low + rise(r) * f64::from(i)).take_while(|h| h + rise(r) <= top).map(|h| [[-r, h], [r, h + rise(r)]]).collect()
}

/// The name of a part in the drawing.
fn part_name(part: Part) -> &'static str {
    match part {
        Part::Cutter => "flutes",
        Part::Shank => "shank",
        Part::Holder => "holder",
    }
}

pub(super) fn show(ui: &mut Ui, row: &ToolRow) {
    let (rect, response) = ui.allocate_exact_size(SIZE, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("Side view of tool T{}: {}", row.number, name(row))));
    let visuals = ui.visuals().clone();
    let painter = ui.painter_at(rect);
    let (ink, dim, fill) = (visuals.text_color(), weak(&visuals), visuals.extreme_bg_color);
    let line = Stroke::new(1.5, ink);
    let small = TextStyle::Small.resolve(ui.style());
    // With no stated flute length: the cutter alone, a few diameters high.
    let open = row.stack.is_empty();
    let lone = [Band { part: Part::Cutter, from: 0.0, to: OPEN_HEIGHT * row.diameter, diameter: row.diameter }];
    let bands: &[Band] = if open { &lone } else { &row.stack };
    let height = bands.iter().map(|band| band.to).fold(row.length.unwrap_or(0.0), f64::max);
    let width = bands.iter().map(|band| band.diameter).fold(0.0, f64::max);
    if !(height > 0.0 && width > 0.0) {
        return;
    }
    let top = rect.top() + INSET + if open { OPEN_WORDS } else { 0.0 };
    let across = Rect::from_min_max(pos2(rect.left() + INSET, top), pos2(rect.right() - INSET - NAMES_W, rect.bottom() - INSET));
    let room = across.shrink2(vec2(GAUGE_OUT, 0.0));
    let scale = (f64::from(room.width()) / width).min(f64::from(room.height()) / height);
    let (axis, base) = (room.center().x, room.bottom());
    let at = |[x, h]: [f64; 2]| pos2(axis + (x * scale) as f32, base - (h * scale) as f32);
    for band in bands {
        let r = 0.5 * band.diameter;
        if band.part != Part::Cutter {
            painter.rect(Rect::from_two_pos(at([-r, band.from]), at([r, band.to])), 0.0, fill, line, StrokeKind::Middle);
            continue;
        }
        let points: Vec<Pos2> = cutter(row.end, r, band.to.max(least(row.end, r))).into_iter().map(at).collect();
        if open {
            // No line closes the top, and a broken line says that the cutter goes on.
            painter.add(Shape::convex_polygon(points.clone(), fill, Stroke::NONE));
            let (left, right) = (at([-r, band.to]), at([r, band.to]));
            let step = (right.x - left.x) / 4.0;
            let broken = (0..=4u8).map(|i| pos2(left.x + f32::from(i) * step, left.y + if i % 2 == 1 { -4.0 } else { 0.0 })).collect();
            painter.add(Shape::line(points, line));
            painter.add(Shape::line(broken, Stroke::new(1.0, dim)));
            painter.text(pos2(axis, left.y - 6.0), Align2::CENTER_BOTTOM, "length not stated", small.clone(), dim);
        } else {
            painter.add(Shape::convex_polygon(points, fill, line));
        }
        // Not where they are so close that they are one grey area.
        if rise(r) * scale >= 4.0 {
            for ends in flutes(row.end, r, band.to) {
                painter.line_segment(ends.map(at), Stroke::new(1.0, dim));
            }
        }
    }
    if open {
        return;
    }
    // The names at the right, from the top down: the gauge line, then each
    // part at its middle. A name is not higher than the row under the name over it.
    let mut names: Vec<(f32, &str)> = Vec::new();
    if let Some(length) = row.length {
        let y = at([0.0, length]).y;
        painter.extend(Shape::dashed_line(&[pos2(across.left(), y), pos2(across.right(), y)], Stroke::new(1.0, ink), 4.0, 3.0));
        names.push((y, "gauge line"));
    }
    for part in [Part::Holder, Part::Shank, Part::Cutter] {
        let of_part = || bands.iter().filter(move |band| band.part == part);
        let low = of_part().map(|band| band.from).fold(f64::INFINITY, f64::min);
        let high = of_part().map(|band| band.to).fold(f64::NEG_INFINITY, f64::max);
        if low < high {
            names.push((at([0.0, 0.5 * (low + high)]).y, part_name(part)));
        }
    }
    let row_h = ui.text_style_height(&TextStyle::Small);
    let mut least_y = rect.top() + 0.5 * row_h;
    for (y, name) in names {
        let y = y.max(least_y);
        painter.text(pos2(across.right() + 6.0, y), Align2::LEFT_CENTER, name, small.clone(), dim);
        least_y = y + row_h;
    }
}
