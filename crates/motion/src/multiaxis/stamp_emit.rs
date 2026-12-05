//! The stamp's emission (split out of `stamp.rs` at the AGENTS
//! 400-line seam, so a second pose law posts through the same laws):
//! every station's ball centre written back as the tip its pose puts
//! the stream at, a move that never leans kept as its exact intent, a
//! lean that arrives from air swung at a standstill before the cut.
//!
//! Provenance: moved verbatim from `stamp.rs`; our own design notes.

use crate::cl::{is_vertical, MoveKind, PathBuilder, Toolpath};
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::retip::tip_of;
use super::stamp::Station;

/// Post the stations of `path` (`st`, grouped by their base move) under
/// the `poses` they hold, each as the kind `kinds` gives it, through
/// the air points `vias`. `r` is the ball radius the stations are
/// centres of.
pub(super) fn emit(
    path: &Toolpath,
    st: &[Station],
    poses: &[Option<[f64; 3]>],
    kinds: &[MoveKind],
    vias: &[Option<[Point3; 2]>],
    r: f64,
) -> Result<Toolpath, GenError> {
    let mut b = PathBuilder::new(path.start().unwrap_or(Point3::ZERO));
    let mut k = 0usize;
    // #3414: the pose the last pushed move carried, and whether the
    // machine is in air (after a rapid, or before any move). A lean
    // that arrives from air swings at a standstill first; a lean that
    // arrives while cutting keeps the modal law.
    let mut held_pose: Option<[f64; 3]> = None;
    let mut in_air = true;
    for (i, mv) in path.moves.iter().enumerate() {
        let k0 = k;
        while k < st.len() && st[k].mv == i {
            k += 1;
        }
        let group = &poses[k0..k];
        let upright = group.iter().all(|p| p.is_none_or(|a| is_vertical(&a)))
            && kinds[k0..k].iter().zip(&st[k0..k]).all(|(kd, s)| *kd == s.kind)
            && vias[k0..k].iter().all(Option::is_none);
        match (mv.arc, upright, group.last()) {
            // A move that never leans keeps its exact intent: its
            // upright tips are the plan's own, bit for bit - except
            // the standstill swing below when the rotaries must
            // return to upright out of air first.
            (Some(a), true, Some(pose)) => {
                b.set_axis(*pose);
                // #3414, the upright arms: a return to upright out of
                // air swings at a standstill too. A preceding rapid
                // can hand this move a leaned held_pose, and the
                // rotaries must not turn back to upright while the
                // descent reaches the part. The zero-travel rapid
                // below posts the new pose at the tip the machine
                // already holds; the ball only rises through the swing
                // (the old axis's Z stays non-negative), so nothing
                // new is swept. An opening upright move
                // (held_pose == None) states the upright home as its
                // own (#3300) and swings nothing; a pose that already
                // matches drops in the builder, byte for byte as
                // before.
                if in_air && mv.kind != MoveKind::Rapid && held_pose.is_some_and(|h| Some(h) != *pose) {
                    let here = b.at();
                    b.push(MoveKind::Rapid, here, None);
                }
                b.push_arc_in(mv.kind, mv.to, mv.feed, a.center, a.ccw, a.plane);
                held_pose = *pose;
                in_air = mv.kind == MoveKind::Rapid;
            }
            (None, true, Some(pose)) => {
                b.set_axis(*pose);
                // #3414: the same standstill swing before the upright
                // descent - see the arc arm above.
                if in_air && mv.kind != MoveKind::Rapid && held_pose.is_some_and(|h| Some(h) != *pose) {
                    let here = b.at();
                    b.push(MoveKind::Rapid, here, None);
                }
                b.push(mv.kind, mv.to, mv.feed);
                held_pose = *pose;
                in_air = mv.kind == MoveKind::Rapid;
            }
            _ => {
                for (((s, pose), kind), via) in st[k0..k].iter().zip(group).zip(&kinds[k0..k]).zip(&vias[k0..k]) {
                    b.set_axis(*pose);
                    // #3414: a lean never rides the move that reaches
                    // the part: out of air, the rotaries swing at a
                    // standstill, at the tip the machine already
                    // holds, as a zero-travel rapid whose pose is the
                    // only change - then the cut descends under the
                    // pose already held. The builder keeps a
                    // zero-travel move whose pose changed, and the
                    // post solves it as a pure rotary reorientation.
                    // When the pose already matches, the swing drops
                    // and nothing changes. A lean while already
                    // cutting keeps the modal law below.
                    if in_air && *kind != MoveKind::Rapid && *pose != held_pose {
                        let here = b.at();
                        b.push(MoveKind::Rapid, here, None);
                    }
                    for v in via.iter().flatten() {
                        b.push(MoveKind::Rapid, tip_of(*v, *pose, r), None);
                    }
                    let feed = if *kind == MoveKind::Rapid { None } else { s.feed };
                    b.push(*kind, tip_of(s.to, *pose, r), feed);
                    held_pose = *pose;
                    in_air = *kind == MoveKind::Rapid;
                }
            }
        }
    }
    let stamped = b.finish();
    if !stamped.all_finite() {
        return Err(GenError::Invalid("a 5-axis stamp left the finite horizon".into()));
    }
    Ok(stamped)
}
