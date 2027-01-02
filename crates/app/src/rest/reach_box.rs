//! An outer bound of what an operation can cut, for one that the columns cannot follow (#9377): a tilted tool, a cutter with a head that is
//! wider than its neck, or more moves than are read one by one.
//!
//! - It is the box round the moves with the tool and its holder round them, and all that is over that box. A cutter takes nothing
//!   under its tip, so what is under the box stands.
//! - An upright tool has one box for each traverse at rapid, and one for each run of moves between them (#10160). Each move is whole in one
//!   box, so the boxes have all that the tool can reach. Between two holes only what is over the traverse is in a box.
//! - It is laid out as strips of an upright flat tool: so the sweep that cuts the other operations takes it off the part too.
//! - It can only be too large. Thus it is good for a proof that a part still goes from one place to another, and for nothing else.
//! - There is none for a jet, a torch, a wire or an electrode, which cut past their tip, for a lathe tool, and for a cut that turns the part: `rest::cut_reading` lists what has one.
//!
//! Provenance: our own design; the outline of the tool is the one that the fixture laws read (`sim_tool_body`).

use std::hash::Hasher;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::ahead::Ahead;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

/// Round the box, mm: over the step of the columns, so no part of a column at its edge is left.
const MARGIN: f64 = 1.0;
/// The widest strip, and the most of them. The ends of a strip are round and go past the box by half its width.
const STRIP: f64 = 20.0;
const MOST_STRIPS: f64 = 16.0;
/// The most boxes of one operation at all its places. With more there is one box for each place.
const MOST_BOXES: usize = 1024;

/// `a` with the moves of an upright flat tool that take away all that it can cut, once for each box. `places`: at how many the caller puts
/// them. None where that is not known. The caller has read that the kind of the cut permits it ([`super::cut_reading`]).
pub(super) fn bound(world: &World, a: &Ahead, places: usize) -> Option<Vec<Ahead>> {
    let e = crate::model::find_by_name(world, &a.name)?;
    let outline = crate::sim_tool_body::for_operation(world, &a.name).ok().flatten()?;
    let most = MOST_BOXES / places.max(1);
    let all = e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| boxes(&t.path.moves, (outline.max_radius(), outline.top()), most)).flatten()?;
    let in_the_box = |(lo, hi): (Point3, Point3)| {
        let (moves, radius) = strips(lo, hi);
        let mut h = std::hash::DefaultHasher::new();
        h.write(b"reach-box-9377");
        [lo, hi].iter().flat_map(|p| [p.x, p.y, p.z]).for_each(|v| h.write_u64(v.to_bits()));
        Ahead { cut: true, path: h.finish(), moves, radius, lift: 0.0, ball: false, cone: None, drill: false, flat_bottom: true, corner: None, tip: None, ..a.clone() }
    };
    Some(all.into_iter().map(in_the_box).collect())
}

/// The boxes round `moves`, `most` at most: else the one box round all of them. A tool that leans has the one box too, and so has a path
/// with a gap: how the tool goes from one move to the next is not known there.
fn boxes(moves: &[Move], (radius, length): (f64, f64), most: usize) -> Option<Vec<(Point3, Point3)>> {
    let all = reach(moves, radius, length)?;
    let upright = moves.iter().all(|m| m.axis.is_none_or(|a| a == [0.0, 0.0, 1.0]));
    let traverse = |m: &Move| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y);
    let gap = moves.windows(2).any(|m| m[0].to != m[1].from);
    let runs = || moves.chunk_by(|a, b| !traverse(a) && !traverse(b));
    if !upright || gap || runs().count() > most {
        return Some(vec![all]);
    }
    runs().map(|run| reach(run, radius, length)).collect()
}

/// The box round the tool of that radius and length on each of `moves`. The tool goes from its tip along the axis, and not past the tip.
fn reach(moves: &[Move], radius: f64, length: f64) -> Option<(Point3, Point3)> {
    let first = moves.first()?.axis;
    // A tool that swings can point further along an axis between two moves than in each of them.
    let swings = moves.iter().any(|m| m.axis != first);
    let axis = first.unwrap_or([0.0, 0.0, 1.0]);
    let along = |i: usize| if swings { (length, length) } else { ((-axis[i]).max(0.0) * length, axis[i].max(0.0) * length) };
    // On a disc square to the axis, the farthest point along a direction.
    let side = |i: usize| if swings { radius } else { radius * (1.0 - axis[i] * axis[i]).max(0.0).sqrt() };
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for m in moves {
        if m.rotary.is_some() {
            return None;
        }
        let round = m.arc.map_or(0.0, |arc| 2.0 * arc.radius_sweep(m.from, m.to).0.abs());
        for p in [m.from, m.to] {
            for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                let ((back, front), out) = (along(i), side(i) + round + MARGIN);
                if !(v + back + front + out).is_finite() {
                    return None;
                }
                (lo[i], hi[i]) = (lo[i].min(v - back - out), hi[i].max(v + front + out));
            }
        }
    }
    Some((Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2])))
}

/// The moves at the floor of the box that go over all of it, and the radius of their tool.
fn strips(lo: Point3, hi: Point3) -> (Vec<Move>, f64) {
    let along_x = hi.x - lo.x >= hi.y - lo.y;
    let ((from, to), (side, wide)) = if along_x { ((lo.x, hi.x), (lo.y, hi.y - lo.y)) } else { ((lo.y, hi.y), (lo.x, hi.x - lo.x)) };
    let count = (wide / STRIP).ceil().clamp(1.0, MOST_STRIPS);
    let half = 0.5 * wide / count;
    let at = |along: f64, across: f64| if along_x { Point3::new(along, across, lo.z) } else { Point3::new(across, along, lo.z) };
    let mut moves = Vec::new();
    let mut last: Option<Point3> = None;
    for k in 0..count as u32 {
        let y = side + half * (2.0 * f64::from(k) + 1.0);
        let (a, b) = if k % 2 == 0 { (at(from, y), at(to, y)) } else { (at(to, y), at(from, y)) };
        moves.extend(last.map(|p| Move::new(MoveKind::Feed, p, a, Some(1.0))));
        moves.push(Move::new(MoveKind::Feed, a, b, Some(1.0)));
        last = Some(b);
    }
    (moves, half)
}

#[cfg(test)]
#[path = "reach_box_tests.rs"]
mod tests;
