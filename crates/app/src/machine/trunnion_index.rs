//! An indexed (3+2) section on an AC trunnion with no RTCP (#5312): when
//! its post script declares `trunnionIndexedAngles = true` (mach4), the
//! script indexes A and C by one rule (`kinematics::indexed_angles`), so
//! the section is judged on that pose - never on the stream's canonical
//! `[A, B, 0]` letters, which name a B this machine does not have.
//!
//! The laws:
//! - **Which sections.** A tilted section (a move whose tool axis is off
//!   Z) that is not simultaneous, on a machine `trunnion_stroke` judges,
//!   whose setup's post script declares the rule. An upright section, and
//!   any section of a script that does not declare it, keeps the canonical
//!   judgment.
//! - **The pose.** The rule takes the pose the program last indexed to:
//!   the script indexes every section, upright or tilted, so that is the
//!   pose of the section before it in program order, under the same script
//!   (none at the program's start, or after a section posted by another
//!   script). A tilted section in a pattern folder, or one after such a
//!   section, is posted from a pose its copies leave: it is refused by
//!   name, not judged. C is posted in `[0, 360)` as the script's
//!   `rolloverMode` option says (`auto`: the machine's C `rollover`).
//! - **The rotaries.** No A and C inside their travel give the tool axis:
//!   refused by name (the script refuses the section too).
//! - **The slides.** Each point of the section (arcs as chords) at the
//!   indexed pose, with the setup's trunnion mount (#5007), against the
//!   X, Y and Z travel (`kinematics::linear_breaches`), each axis named
//!   once. A mount that does not resolve is refused by name.
//!
//! Provenance: rigid motion about fixed lines; our own `.mch` grammar and
//! post (`assets/posts/mach4.cps`). Our own design otherwise.

use camcraft_post::kinematics::{forward_machine, indexed_angles, linear_breaches, PartPose};
use flecs_ecs::prelude::{Entity, World};

use super::{say, Judged, Machine, MachineCheck};
use crate::cl::Toolpath;
use crate::fixture_chain::ChainMachine;
use crate::model;

/// The chord tolerance of an arc read at the indexed pose (mm).
const CHORD_MM: f64 = 0.01;

/// The stream's A, B and C of a section: the canonical letters of its
/// first tilted move (`None`: upright). `Err` for a section that commands
/// a rotary angle directly (a C-axis live tool), which this does not read.
fn letters(path: &Toolpath) -> Result<Option<[f64; 3]>, ()> {
    if path.moves.iter().any(|m| m.rotary.is_some()) {
        return Err(());
    }
    Ok(path.moves.iter().filter_map(|m| m.axis).find(|a| !crate::cl::is_vertical(a)).map(crate::cl::axis_to_angles))
}

/// The script text a setup posts with, and whether it declares the rule.
fn script(world: &World, setup: Option<&str>) -> Result<(String, bool), String> {
    let (name, text) = crate::posting::script_of(&crate::setup_mount::post_of(world, setup))?;
    let declares = crate::post::dialect::posts_indexed_angles(&text)
        .map_err(|e| format!("post script {name} does not load: {e}"))?;
    Ok((text, declares))
}

/// Whether C is posted in `[0, 360)`: the script's `rolloverMode` option,
/// else the machine's C `rollover`.
fn rollover(world: &World, setup: Option<&str>, text: &str, machine_rollover: bool) -> bool {
    let post = crate::setup_mount::post_of(world, setup);
    let opts = crate::posting::program_options_for_script(world, text, Some(&post), setup, None).unwrap_or_default();
    match opts.get("rolloverMode").and_then(serde_json::Value::as_str) {
        Some("rollover_360") => true,
        Some("unwrapped") => false,
        _ => machine_rollover,
    }
}

/// Judge the tilted, not simultaneous section `path` of `op` when its
/// script declares the rule. `None` when it does not (the caller keeps
/// the canonical judgment).
#[allow(clippy::too_many_arguments)] // the op's place and inputs, as `trunnion_stroke::judge` takes them
pub(super) fn judge(
    out: &mut MachineCheck,
    world: &World,
    name: &str,
    entity: &Entity,
    op: &crate::schema::Operation,
    path: &Toolpath,
    machine: &Machine,
    cm: &mut ChainMachine,
    wcs: [f64; 3],
) -> Option<Judged> {
    let Ok(Some(abc)) = letters(path) else { return None };
    let refused = |out: &mut MachineCheck, why: String| {
        say(out, format!("{name}: {why}"));
        Some(Judged { travel: false, pose: true })
    };
    let (text, declares) = match script(world, op.setup.as_deref()) {
        Ok(s) => s,
        Err(why) => return refused(out, format!("the indexed pose is not judged: {why}")),
    };
    if !declares {
        return None;
    }
    let modal = match modal_before(world, entity, &text, cm) {
        Ok(modal) => modal,
        Err(why) => return refused(out, why),
    };
    // The setup's mount (#5007): the script writes each block from it.
    match crate::setup_trunnion::effective(world, op.setup.as_deref()) {
        Ok(Some(m)) => {
            cm.cfg.a_pivot = m.a_pivot;
            cm.cfg.wcs_offset = m.wcs_offset;
            cm.cfg.work_datum = m.work_datum;
        }
        Ok(None) => {}
        Err(why) => return refused(out, format!("the indexed pose is not judged: {why}")),
    }
    let roll = rollover(world, op.setup.as_deref(), &text, cm.cfg.c.rollover);
    let Some((a, c)) = indexed_angles(&cm.cfg, roll, Some(abc), modal) else {
        return refused(
            out,
            format!(
                "the trunnion cannot index to this tool axis (letters A {:.3} B {:.3}): no A and C inside their travel give it, so the post refuses the section",
                abc[0], abc[1]
            ),
        );
    };
    let axis = crate::cl::angles_to_axis(abc)?;
    slides(out, name, machine, &cm.cfg, path, wcs, axis, (a, c));
    Some(Judged { travel: true, pose: true })
}

/// The pose the program last indexed to before `entity`: the rule over
/// each section before it, in program order, under the same script.
fn modal_before(world: &World, entity: &Entity, text: &str, cm: &ChainMachine) -> Result<Option<(f64, f64)>, String> {
    let Ok(ops) = crate::posting::program_ops(world) else { return Ok(None) };
    let Some(at) = ops.iter().position(|(_, e)| e == entity) else { return Ok(None) };
    let copied = crate::posting::pattern_copied_members(world, &ops);
    let mut modal = None;
    for (i, (op_name, e)) in ops[..=at].iter().enumerate() {
        let Some(o) = model::operation_of(world, e) else { continue };
        let Some(p) = model::toolpath_of(world, e).map(|t| t.path) else { continue };
        if p.moves.is_empty() {
            continue;
        }
        let same = crate::posting::script_of(&crate::setup_mount::post_of(world, o.setup.as_deref())).is_ok_and(|(_, t)| t == text);
        if !same {
            modal = None;
            continue;
        }
        if copied.contains(op_name) {
            return Err(if i == at {
                "the indexed pose is not judged: the section is posted as a pattern's copies, each from the pose the copy before it leaves".to_owned()
            } else {
                format!("the indexed pose is not judged: it is indexed from the pose that the copies of {op_name} (a pattern) leave")
            });
        }
        if i == at {
            break;
        }
        let Ok(abc) = letters(&p) else {
            modal = None;
            continue;
        };
        let roll = rollover(world, o.setup.as_deref(), text, cm.cfg.c.rollover);
        if let Some(pose) = indexed_angles(&cm.cfg, roll, abc, modal) {
            modal = Some(pose);
        }
    }
    Ok(modal)
}

/// Each point of `path` at the indexed pose against the X, Y and Z travel.
#[allow(clippy::too_many_arguments)] // the pose and its inputs
fn slides(
    out: &mut MachineCheck,
    name: &str,
    machine: &Machine,
    cfg: &camcraft_post::kinematics::AcTrunnionConfig,
    path: &Toolpath,
    wcs: [f64; 3],
    axis: [f64; 3],
    (a, c): (f64, f64),
) {
    let mut said = [false; 3];
    for (i, m) in path.moves.iter().enumerate() {
        let points = m.segments3(CHORD_MM);
        for p in points.first().map(|(p, _)| *p).into_iter().chain(points.iter().map(|(_, q)| *q)) {
            let tip = [p.x - wcs[0], p.y - wcs[1], p.z - wcs[2]];
            let Ok((pose, _)) = forward_machine(cfg, PartPose { tip, axis }, a, c) else { continue };
            for b in linear_breaches(machine, &pose) {
                if std::mem::replace(&mut said[b.axis], true) {
                    continue;
                }
                say(
                    out,
                    format!(
                        "{name}: move {i}: the indexed pose (X {:.4} Y {:.4} Z {:.4} A {a:.4} C {c:.4}) {b}",
                        pose.xyz[0], pose.xyz[1], pose.xyz[2]
                    ),
                );
            }
        }
    }
}
