//! The B angle of a tool that lies along Y, as the post writes it (#9840).
//! At A 90 and A -90 each B gives the same tool axis, so a path cannot say
//! which B the machine holds there: the letters read it back from rounding.
//! The joint solver of the post does say it. A table that turns without end
//! keeps the B that it held, and a chain with A outside goes to B 0 where the
//! travel of A has A 90. A swing to or from such a pose sweeps other space for
//! each B, so the steel laws read the swing at the posted B too, and not at
//! the stated one alone. B 180 and B -180 are one pose but two letters, and
//! the sweep turns between them: the posted reading takes the one that the
//! table holds.
//!
//! A table with an A about X and no other rotary has no B at all. Its turns
//! are read as an angle about X ([`crate::swing_pieces`], #9863).
//!
//! Not read here: a chain with A outside whose travel permits only A -90
//! B 180 (#9846).
//!
//! Provenance: RS-274 rotary letters and the singular pose of a two-rotary
//! chain (J. J. Craig, "Introduction to Robotics", ch. 2-4), through our own
//! joint solver; no vendor source consulted.

use flecs_ecs::prelude::World;

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::{Toolpath, angles_to_axis, axis_to_angles};
use crate::fixture::MeshedFixture;
use crate::fixture_struck::padded_hits;
use crate::fixture_table_head::{machine_path_of, same_move, standing_hits};
use crate::machine::{self, Machine, tilt_chain};
use crate::operation;
use crate::schema::Operation;
use crate::tools::ToolGeom;
use crate::verify::{Warning, Workholding};

/// An A this close to 90 is the pole, degrees: the solver's own limit, half
/// the step of an angle in a program.
const POLE: f64 = 5e-4;
/// Two B angles closer than this are one, degrees: the step of an angle.
const SAME_B: f64 = 1e-3;

/// `path` with the B that machine `m` posts at each pose along Y, and at each
/// pose where the letters say B 180 for a table at B -180 or the reverse. None
/// when each of them is the stated B already, and for a path with no pose
/// along Y. A pose that the solver refuses keeps its letters: the post refuses
/// it by name.
fn posted(m: &Machine, path: &Toolpath) -> Option<Toolpath> {
    let at_pole = |a: f64| (a.abs() - 90.0).abs() < POLE;
    if !path.moves.iter().any(|mv| mv.axis.is_some_and(|axis| at_pole(axis_to_angles(axis)[0]))) {
        return None;
    }
    let mut track = tilt_chain::JointTrack::new(m);
    if !track.has_pair() {
        return None; // one rotary: `swing_pieces` reads its turns
    }
    let mut out = path.clone();
    let mut changed = false;
    // The B that the sweep reads, and the joint of the table there.
    let (mut held, mut joint) = (0.0, 0.0);
    for mv in &mut out.moves {
        let Some(Ok(step)) = track.step(mv).or_else(|| track.step_upright(mv)) else { continue };
        held = in_half_turn(held + step.joints[1] - joint);
        joint = step.joints[1];
        let Some([a, b, _]) = mv.axis.map(axis_to_angles) else { continue };
        let off = (held - b).abs();
        let other_sign = (off - 360.0).abs() <= SAME_B;
        if (at_pole(a) || other_sign) && off > SAME_B {
            mv.axis = angles_to_axis([a, held, 0.0]).or(mv.axis);
            changed = true;
        }
    }
    changed.then_some(out)
}

/// `b` as the sweep can read it, -180 to 180 degrees. A turn that ends on 180
/// or on -180 keeps its sign.
fn in_half_turn(b: f64) -> f64 {
    if b.abs() <= 180.0 + SAME_B { b.clamp(-180.0, 180.0) } else { b - 360.0 * (b / 360.0).round() }
}

/// The steel laws of the post gate on `path`: the steel of `wh`, with the
/// steel that stands still read at the table angle where the table turns
/// under a tilting head (#9778). Where the post writes a different B at a
/// pose along Y, the path with that B is read too, and a strike on either one
/// counts. The same applies to a turn that a lone A table makes about X, and
/// to the other way round of a half turn of a lone B table that wraps (#9868).
///
/// The second list has those of the hits that only the other way round of the
/// table has (#9841): no strike on the posted way, and none on the steel that
/// rides the part, is known for the move.
///
/// # Errors
/// By name, when the pose of the machine cannot be read.
pub(crate) fn swept_hits(
    world: &World,
    op: &Operation,
    path: &Toolpath,
    tool: (&ToolGeom, &HolderStack),
    wh: &Workholding<'_>,
    (spindle, meshes, swell): (Option<(f64, f64)>, &[MeshedFixture], f64),
) -> Result<(Vec<Warning>, Vec<Warning>), String> {
    let m = machine::of_setup(world, op.setup.as_deref()).1;
    let at_posted_b = m.as_ref().and_then(|m| posted(m, path));
    let about_x = m.as_ref().and_then(|m| crate::swing_pieces::about_x(m, path));
    // #9868: a lone B table that wraps can take a half turn the other way round.
    let other_b = m.as_ref().and_then(|m| crate::fixture_lone_table::other_way_of(m, path));
    let readings = [
        Some((path, None, false)),
        at_posted_b.as_ref().map(|p| (p, None, false)),
        about_x.as_ref().map(|t| (&t.path, Some(t), false)),
        other_b.as_ref().map(|t| (&t.path, Some(t), true)),
    ];
    // Each hit, and if only the other way round has it.
    let mut hits: Vec<(Warning, bool)> = Vec::new();
    for (second, (path, pieces, other_way)) in readings.into_iter().flatten().enumerate() {
        // A piece of a turn reports the move of the path that it is from.
        let of_path = |w: Warning| match (pieces, w) {
            (None, w) => Some(w),
            (Some(t), Warning::FixtureHit { at, fixture_part }) => t.source(at).map(|at| Warning::FixtureHit { at, fixture_part }),
            _ => None,
        };
        // A table that turns under a tilting head carries the part away from the
        // steel that stands still: that steel is read on its own paths.
        let runs = if wh.fixed.is_empty() { None } else { machine_path_of(world, op, path)? };
        let in_part_frame = Workholding { fixed: if runs.is_some() { &[] } else { wh.fixed }, ..*wh };
        let struck = padded_hits(path, tool, &in_part_frame, spindle, meshes, (operation::GOUGE_TOL, swell));
        for w in struck.into_iter().filter_map(of_path) {
            let mut known = false;
            if second > 0 {
                // The posted program strikes on this move too.
                for (_, other) in hits.iter_mut().filter(|(h, _)| same_move(h, &w)) {
                    (*other, known) = (*other && other_way, true);
                }
            }
            if !known {
                hits.push((w, other_way));
            }
        }
        if let Some(runs) = &runs {
            for (w, other) in standing_hits(runs, tool, wh.fixed, spindle, meshes, swell) {
                let Some(w) = of_path(w) else { continue };
                if !hits.iter().any(|(h, _)| same_move(h, &w)) {
                    hits.push((w, other));
                }
            }
        }
    }
    let other_way = hits.iter().filter(|(_, other)| *other).map(|(w, _)| *w).collect();
    Ok((hits.into_iter().map(|(w, _)| w).collect(), other_way))
}

#[cfg(test)]
#[path = "fixture_pole_b_tests.rs"]
mod tests;
