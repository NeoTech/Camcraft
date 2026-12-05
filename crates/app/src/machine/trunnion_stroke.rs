//! The AC trunnion's posted motion (#1969): what a table-table AC
//! trunnion whose control has no RTCP must reach for one operation,
//! read off the post's own solution of the path - never off the tool
//! axis's canonical `[A, B, 0]` letters, which name a B this machine
//! does not have, nor off the tool tip alone, which the pivot swing
//! moves away from the machine's X, Y and Z.
//!
//! The laws:
//! - **Who.** A machine whose control states `rtcp: false` and whose
//!   work-turning rotaries nest as one chain (C riding on A,
//!   `kinematics::turning_chain`). Every other machine keeps the canonical
//!   letters and the tip's travel, word for word (a controller-RTCP
//!   head, a 4th axis, 3 axes).
//! - **Which sections.** A simultaneous section that the non-RTCP AC
//!   trunnion pass posts: the post's own predicate
//!   (`fixture_turning::chain_posting`: `rtcp: false`, a simultaneous
//!   section, a script that declares `trunnionInverseKinematics`), solved
//!   as the pass solves it, from where the section before it left the
//!   machine. A simultaneous section whose post does not run the pass is
//!   refused by name: its script writes its own rotary words. An indexed
//!   (3+2) section is judged on the pose its script indexes to when the
//!   script declares `trunnionIndexedAngles` (`trunnion_index`, #5312);
//!   with any other script it keeps the canonical judgment: that script
//!   decides its letters, and nothing says which.
//! - **The rotaries.** A section the solver cannot run (an A outside its
//!   travel at every turn of C, an axis the cradle cannot reach) is
//!   refused with the solver's reason and the path move it stops at.
//!   Otherwise the pose is the solved A and C, judged by the solver
//!   against their travels; the canonical letters are not judged.
//! - **Off the world origin.** The pass solves the record's world X, Y
//!   and Z, so a simultaneous section whose work offset is not at the
//!   world origin cannot be matched to the posted motion: it is refused
//!   by name (`fixture::off_origin`), never judged as reachable.
//! - **The slides.** The pass posts the solved X, Y and Z (the machine's
//!   less the work datum, as the pass's own travel check reads them), so
//!   each solved pose is judged against the X, Y and Z travel, with the
//!   setup's trunnion mount (#5007) where it states one; a mount that
//!   does not resolve is refused by name.
//! - **Speeds.** The pass fits each simultaneous move's inverse-time
//!   feed to the stated axis speeds (`AxisSpeedLimits`, G93), so the
//!   posted motion never asks an axis for more; the gate keeps the
//!   linear feed ceiling it had and adds no rotary speed refusal.
//!
//! Provenance: rigid motion about fixed lines; our own `.mch` grammar
//! and post (`post::trunnion_ik`). Our own design otherwise.

use super::{say, Judged, Machine, MachineCheck};
use crate::cl::Toolpath;
use crate::fixture_chain::{chain_of, ChainRead, Posting};

/// Judge `path` of the operation `op` (named `name`) on an AC trunnion
/// with no RTCP. Returns what was judged here, so that
/// [`MachineCheck::check_path_with`] leaves it out; nothing on any other
/// machine.
#[allow(clippy::too_many_arguments)] // the op's place and inputs, as `lathe_stroke::judge` takes them
pub(crate) fn judge(
    out: &mut MachineCheck,
    world: &flecs_ecs::prelude::World,
    name: &str,
    entity: &flecs_ecs::prelude::Entity,
    op: &crate::schema::Operation,
    path: &Toolpath,
    machine: &Machine,
    wcs: [f64; 3],
) -> Judged {
    if machine.controller_rtcp != Some(false) {
        return Judged::default();
    }
    let ChainRead::Chain(mut cm) = chain_of(machine) else { return Judged::default() };
    let posting = match crate::fixture_turning::chain_posting(world, Some(entity), op, path, machine, &cm) {
        Ok(posting) => posting,
        Err(why) => {
            say(out, format!("{name}: {why}"));
            return Judged { travel: false, pose: true };
        }
    };
    // An indexed (3+2) section's letters are the script's own: one script
    // solves A and C itself, another writes the canonical letters (review
    // of #5219). A script that declares `trunnionIndexedAngles` indexes by
    // the shared rule, and its section is judged on that pose
    // (`trunnion_index`, #5312); any other keeps the canonical judgment.
    if !matches!(posting, Posting::Simultaneous { .. }) {
        return super::trunnion_index::judge(out, world, name, entity, op, path, machine, &mut cm, wcs).unwrap_or_default();
    }
    // The setup's mount (#5007) as the pass reads it: the posted X, Y and Z
    // are the machine's less the work datum, so the slides are judged on
    // that datum. A mount that does not resolve is refused by name.
    if let Some(why) = crate::fixture_turning::mount_refusal(world, op.setup.as_deref()) {
        say(out, format!("{name}: {why}"));
        return Judged { travel: false, pose: true };
    }
    if let Ok(Some(m)) = crate::setup_trunnion::effective(world, op.setup.as_deref()) {
        cm.cfg.a_pivot = m.a_pivot;
        cm.cfg.wcs_offset = m.wcs_offset;
        cm.cfg.work_datum = m.work_datum;
    }
    // The pass solves the record's world X, Y and Z; with the work offset
    // anywhere but the world origin the solve here cannot be matched to
    // what it posts, so the section is refused by name, never judged.
    if let Some(why) = crate::fixture::off_origin(posting, wcs) {
        say(out, format!("{name}: {why}"));
        return Judged { travel: false, pose: true };
    }
    let solved = match cm.solve(path, wcs, posting) {
        Ok(solved) => solved,
        Err(r) => {
            let at = r.at.map_or(String::new(), |i| format!("move {i}: "));
            say(out, format!("{name}: {at}the trunnion cannot run it: {}", r.why));
            return Judged { travel: false, pose: true };
        }
    };
    slides(out, name, machine, &solved);
    Judged { travel: true, pose: true }
}

/// Each solved pose against the X, Y and Z travel, as the pass reads it
/// (`kinematics::linear_breaches`, the pass's own test); each axis is
/// named once.
fn slides(out: &mut MachineCheck, name: &str, machine: &Machine, solved: &[(usize, camcraft_post::kinematics::SolvedMove)]) {
    let poses = solved.first().map(|(i, s)| (*i, &s.from)).into_iter().chain(solved.iter().map(|(i, s)| (*i, &s.to)));
    let mut said = [false; 3];
    for (i, pose) in poses {
        for b in camcraft_post::kinematics::linear_breaches(machine, pose) {
            if std::mem::replace(&mut said[b.axis], true) {
                continue;
            }
            say(
                out,
                format!(
                    "{name}: move {i}: the solved pose (X {:.4} Y {:.4} Z {:.4} A {:.4} C {:.4}) {b}",
                    pose.xyz[0], pose.xyz[1], pose.xyz[2], pose.a_deg, pose.c_deg
                ),
            );
        }
    }
}
