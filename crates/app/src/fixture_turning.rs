//! The turning chain of an operation (#1973): the AC trunnion's lines and
//! the track the post runs the path along, read from the document for the
//! fixture laws (`fixture_struck`) and the index-swing clauses
//! (`posting_swing_chain`). Moved out of `fixture` to keep that module
//! under 400 lines (third review of #5105).
//!
//! Provenance: rigid motion about fixed lines; our own `.mch` grammar and
//! post (`post::trunnion_ik`). Our own design otherwise.

use flecs_ecs::prelude::{Entity, World};

use crate::{machine, model};

/// The turning chain an operation's `path` rides (#1973): Some when the
/// op turns the work (a multi-axis or rotary kind, a 3+2 `Tilt`, a cross
/// drill - `operation::turns_work`) on a machine whose two work-turning
/// rotaries nest (an A cradle carrying a C platter, `fixture_chain`),
/// with the track the post runs the path along ([`chain_posting`]). The
/// fixed steel is then judged where the trunnion puts the tool. None
/// keeps the one-line law of [`crate::fixture::rotary_axis_of`]; so does a chain the
/// machine file cannot state (the index-swing clauses name it).
/// `op_entity` is the op itself, so that its place in program order is
/// its own, never that of an equal op (third review of #5105).
///
/// # Errors
/// A track that this reading cannot match to the post, by name: a
/// simultaneous section whose work offset is not at the world origin
/// ([`off_origin`]), a simultaneous section posted as pattern copies or
/// one that starts after them, or an op that is not in the program and
/// equals another one. Its fixed steel is then not judged, never read as
/// clear.
pub fn turning_chain_of(
    world: &World,
    op_entity: &Entity,
    op: &crate::schema::Operation,
    path: &crate::cl::Toolpath,
) -> Result<Option<camcraft_sim::verify::TurningChain>, String> {
    turning_chain_at(world, Some(op_entity), op, path)
}

/// [`turning_chain_of`] with the op's entity when the caller has it; with
/// none, the op is found in program order by value, and an op that equals
/// another one is refused (which one it is cannot be told).
///
/// # Errors
/// As [`turning_chain_of`].
pub fn turning_chain_at(
    world: &World,
    op_entity: Option<&Entity>,
    op: &crate::schema::Operation,
    path: &crate::cl::Toolpath,
) -> Result<Option<camcraft_sim::verify::TurningChain>, String> {
    if !crate::operation::turns_work(&op.params) {
        return Ok(None);
    }
    let Some(m) = machine::of_setup(world, op.setup.as_deref()).1 else { return Ok(None) };
    let crate::fixture_chain::ChainRead::Chain(cm) = crate::fixture_chain::chain_of(&m) else { return Ok(None) };
    if let Some(why) = mount_refusal(world, op.setup.as_deref()) {
        return Err(why);
    }
    let (_, wcs) = crate::posting::wcs_context(world, op.setup.as_deref());
    let posting = chain_posting(world, op_entity, op, path, &m, &cm)?;
    if let Some(why) = off_origin(posting, wcs) {
        return Err(why);
    }
    // Solved as the pass solves it, with the setup's mount (the lines
    // do not move with it).
    Ok(Some(chain_turning(&mounted(world, &cm, op.setup.as_deref()), path, wcs, posting)))
}

/// Why the track is not judged under the setup's trunnion mount (#5007,
/// `setup_trunnion::effective`), or None. A stated pivot and work datum
/// move the whole trunnion and the posted X Y Z, never the work against
/// the A and C lines: the solver picks its branch by the angles alone, so
/// the track and the lines stay as they are. A mount that does not
/// resolve is not judged, by name; so is a part offset from the C centre,
/// which the lines do not read (the app states it zero until #1970).
pub(crate) fn mount_refusal(world: &World, declared: Option<&str>) -> Option<String> {
    match crate::setup_trunnion::effective(world, declared) {
        Err(why) => Some(format!("the trunnion track is not judged: {why}")),
        Ok(Some(m)) if m.wcs_offset != [0.0; 3] => Some(
            "the trunnion track is not judged: the setup states a part offset from the C centre, which the track does not read"
                .to_string(),
        ),
        Ok(_) => None,
    }
}

/// Why a simultaneous section on the chain is not judged when its work
/// offset is not at the world origin (third review of #5105): the
/// non-RTCP AC trunnion pass solves the record's world X, Y and Z, with
/// the part origin at the C centre, and the track solves the program's
/// (world less the origin); the two agree only at the world origin.
#[must_use]
pub fn off_origin(posting: crate::fixture_chain::Posting, wcs: [f64; 3]) -> Option<String> {
    let simultaneous = matches!(posting, crate::fixture_chain::Posting::Simultaneous { .. });
    (simultaneous && wcs != [0.0; 3]).then(|| {
        format!(
            "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion with its work offset at ({:.3}, {:.3}, {:.3}), not at the world origin - the trunnion pass solves world coordinates, so the track cannot be matched to the posted motion",
            wcs[0], wcs[1], wcs[2]
        )
    })
}

/// Whether the post runs `op` through the non-RTCP AC trunnion pass: a
/// simultaneous section (`posting_section_mode::classify`) on a machine
/// whose control states no RTCP.
fn simultaneous(m: &crate::machine::Machine, op: &crate::schema::Operation, path: &crate::cl::Toolpath) -> bool {
    m.controller_rtcp == Some(false)
        && crate::posting::section_mode_of(&op.params, path).is_some_and(crate::post::SectionMode::is_simultaneous)
}

/// How the post runs `op` on the chain `cm` (#1973, review of #5105). A
/// simultaneous section through the non-RTCP pass starts where the
/// section before it in program order left the machine, as the pass
/// carries it: the pose a simultaneous section ended at (solved from
/// its own entry in turn), or the last tip of a section the pass left
/// alone with the tool upright. After a section that ends tilted the
/// pass refuses the next one, and so does this, by name; the program's
/// start has no entry: none. `cm` is the file's chain: each section is
/// solved with its own setup's mount, and the entry is given for the
/// op's ([`mounted`]).
pub(crate) fn chain_posting(
    world: &World,
    op_entity: Option<&Entity>,
    op: &crate::schema::Operation,
    path: &crate::cl::Toolpath,
    m: &crate::machine::Machine,
    cm: &crate::fixture_chain::ChainMachine,
) -> Result<crate::fixture_chain::Posting, String> {
    use crate::fixture_chain::Posting;
    if !simultaneous(m, op, path) {
        return Ok(Posting::Indexed);
    }
    // The post's own predicate (review of #5219): the pass runs only for a
    // script that declares it; any other script writes the section's
    // rotary words itself, which the track does not follow.
    if !pass_declared(world, op.setup.as_deref())? {
        return Err(NO_PASS.to_string());
    }
    let Ok(ops) = crate::posting::program_ops(world) else { return Ok(Posting::Simultaneous { entry: None }) };
    let read = |e: &Entity| model::operation_of(world, e).zip(model::toolpath_of(world, e).map(|t| t.path));
    // The op's own place: by its entity; with none, by value, refused when
    // equal ops make it unknown (third review of #5105).
    let at = match op_entity {
        Some(me) => ops.iter().position(|(_, e)| e == me),
        None => {
            let mut same = ops.iter().enumerate().filter(|(_, (_, e))| read(e).is_some_and(|(o, p)| &o == op && &p == path));
            match (same.next(), same.next()) {
                (Some(_), Some(_)) => {
                    return Err("the trunnion track is not judged: two equal operations, so which section this is cannot be told".to_string())
                }
                (first, _) => first.map(|(i, _)| i),
            }
        }
    };
    let Some(at) = at else {
        return Ok(Posting::Simultaneous { entry: None });
    };
    // A pattern folder posts its members again at each copy (fourth review
    // of #5105): a copy starts where the copy before it left the machine,
    // and the section after the folder where the last copy did. The track
    // follows one section from its own entry, so a simultaneous section
    // posted as copies, or one whose entry is carried from such a section,
    // is not judged, by name.
    let copied = crate::posting::pattern_copied_members(world, &ops);
    if copied.contains(&ops[at].0) {
        return Err(COPIED.to_string());
    }
    // Where the section before left the machine, as the pass carries it
    // (`post::trunnion_ik`, review of #5219): a solved pose in absolute
    // machine coordinates (its X, Y and Z with its setup's work datum
    // added), which each section reads less its own datum.
    let mut carry: Option<Carry> = None;
    // Whether `carry` was carried from a section posted as copies.
    let mut from_copies = false;
    // Whether the section before ended tilted and the pass left it alone.
    let mut tilted = false;
    for (name, e) in &ops[..at] {
        let Some((o, p)) = read(e) else { continue };
        let Some(last) = p.moves.last() else { continue };
        let (_, at_wcs) = crate::posting::wcs_context(world, o.setup.as_deref());
        let carried = simultaneous(m, &o, &p) && pass_declared(world, o.setup.as_deref()).unwrap_or(false);
        let upright = last.axis.is_none_or(|a| a == [0.0, 0.0, 1.0]);
        carry = if carried {
            // Solved as the pass solves it: with that section's own mount.
            let theirs = mounted(world, cm, o.setup.as_deref());
            let entry = carry.map(|c| c.entry(&theirs.cfg));
            theirs.track(&p, at_wcs, Posting::Simultaneous { entry }).ok().and_then(|t| t.end).map(|end| Carry::Solved {
                abs: [0, 1, 2].map(|k| end.xyz[k] + theirs.cfg.work_datum[k]),
                a: end.a_deg,
                c: end.c_deg,
            })
        } else if upright {
            // The pass starts from the stream's last tip, in world
            // coordinates (third review of #5105); a section judged on the
            // track has its work offset at the world origin ([`off_origin`]).
            Some(Carry::Upright([last.to.x, last.to.y, last.to.z]))
        } else {
            None
        };
        tilted = !carried && !upright;
        from_copies = carry.is_some() && (copied.contains(name) || (carried && from_copies));
    }
    if from_copies {
        return Err(AFTER_COPIES.to_string());
    }
    if tilted {
        return Err(AFTER_TILT.to_string());
    }
    let here = mounted(world, cm, op.setup.as_deref());
    Ok(Posting::Simultaneous { entry: carry.map(|c| c.entry(&here.cfg)) })
}

/// Where a section left the machine, as the non-RTCP pass carries it to
/// the next one (`post::trunnion_ik`'s `Start`).
#[derive(Clone, Copy)]
enum Carry {
    /// The last pose the pass solved: X, Y and Z with that section's work
    /// datum added (a datum change between sections keeps the pose), and
    /// the A and C.
    Solved { abs: [f64; 3], a: f64, c: f64 },
    /// The last tip of a section the pass left alone with the tool upright.
    Upright([f64; 3]),
}

impl Carry {
    /// The entry of a section solved with `cfg`: the pose less its work datum.
    fn entry(self, cfg: &camcraft_post::kinematics::AcTrunnionConfig) -> crate::fixture_chain::Entry {
        use crate::fixture_chain::Entry;
        match self {
            Carry::Solved { abs, a, c } => Entry::Solved(camcraft_post::kinematics::MachinePose {
                xyz: [0, 1, 2].map(|k| abs[k] - cfg.work_datum[k]),
                a_deg: a,
                c_deg: c,
            }),
            Carry::Upright(tip) => Entry::Upright(tip),
        }
    }
}

/// `cm` with the setup's trunnion mount (#5007) in its solver
/// configuration, as the pass solves that setup's sections; the file's
/// chain when the setup states none. A mount that does not resolve keeps
/// the file's: [`mount_refusal`] names it.
#[must_use]
pub(crate) fn mounted(world: &World, cm: &crate::fixture_chain::ChainMachine, declared: Option<&str>) -> crate::fixture_chain::ChainMachine {
    let mut cm = cm.clone();
    if let Ok(Some(m)) = crate::setup_trunnion::effective(world, declared) {
        cm.cfg.a_pivot = m.a_pivot;
        cm.cfg.wcs_offset = m.wcs_offset;
        cm.cfg.work_datum = m.work_datum;
    }
    cm
}

/// The refusal of a simultaneous section whose post does not run the pass.
const NO_PASS: &str = "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion whose post script does not run the trunnion pass (it does not declare trunnionInverseKinematics = true) - the script writes the section's rotary words itself, which the track does not follow";

/// The most script texts [`pass_declared`] keeps.
const SEEN_MAX: usize = 32;

/// Whether the setup's post runs the non-RTCP AC trunnion pass
/// (`dialect::runs_trunnion_pass`, the pass's own test), loaded once per
/// script text: the gate asks for every op, and a load runs the script.
///
/// # Errors
/// By name: a post script that cannot be read or does not load.
fn pass_declared(world: &World, declared: Option<&str>) -> Result<bool, String> {
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashMap<u64, bool>>> = OnceLock::new();
    let not_judged = |why: String| format!("the trunnion track is not judged: {why}");
    let (name, text) = crate::posting::script_of(&crate::setup_mount::post_of(world, declared)).map_err(not_judged)?;
    let mut h = std::hash::DefaultHasher::new();
    text.hash(&mut h);
    let key = h.finish();
    let seen = SEEN.get_or_init(Mutex::default);
    if let Some(v) = seen.lock().ok().and_then(|m| m.get(&key).copied()) {
        return Ok(v);
    }
    let v = crate::post::dialect::runs_trunnion_pass(&text)
        .map_err(|e| not_judged(format!("post script {name} does not load: {e}")))?;
    if let Ok(mut m) = seen.lock() {
        // Bounded: each edited user script is one more text.
        if m.len() >= SEEN_MAX {
            m.clear();
        }
        m.insert(key, v);
    }
    Ok(v)
}

/// The refusal of a simultaneous section that starts after a section the pass left alone ending tilted.
const AFTER_TILT: &str = "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion that starts after a section that ends tilted, which the trunnion pass does not solve - the machine pose there is not known, so the pass refuses the section; end that section with the tool upright, or post with RTCP";

/// The refusal of a simultaneous section posted as pattern copies.
const COPIED: &str = "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion posted as pattern copies - each copy starts where the copy before it left the machine, which the track does not follow";
/// The refusal of a simultaneous section whose entry is carried from pattern copies.
const AFTER_COPIES: &str = "the trunnion track is not judged: a simultaneous section on a non-RTCP AC trunnion that starts after pattern copies - the post carries its entry from the last copy, which the track does not follow";

/// The chain's lines as the fixture laws read them.
#[must_use]
pub fn chain_links(cm: &crate::fixture_chain::ChainMachine, wcs: [f64; 3]) -> Vec<camcraft_sim::verify::ChainLink> {
    cm.lines(wcs)
        .into_iter()
        .map(|l| camcraft_sim::verify::ChainLink {
            name: l.name,
            line: camcraft_sim::verify::RotaryAxis { origin: l.origin, dir: l.dir },
        })
        .collect()
}

/// The chain with the track the post runs `path` (world frame, WCS
/// origin `wcs`) along, posted as `posting` says. A path the solver
/// refuses gets no track (its fixed steel keeps the path-frame verdict -
/// the post refuses that path by name).
#[must_use]
pub fn chain_turning(
    cm: &crate::fixture_chain::ChainMachine,
    path: &crate::cl::Toolpath,
    wcs: [f64; 3],
    posting: crate::fixture_chain::Posting,
) -> camcraft_sim::verify::TurningChain {
    let track = cm.track(path, wcs, posting).map(|t| t.stretches).unwrap_or_default();
    camcraft_sim::verify::TurningChain {
        links: chain_links(cm, wcs),
        track: track
            .into_iter()
            .map(|s| camcraft_sim::verify::ChainSpan {
                at: s.at,
                tip: s.tip,
                axis: s.axis,
                joints: [s.joints[0].to_vec(), s.joints[1].to_vec()],
            })
            .collect(),
    }
}

/// [`turning_chain_of`] for the op at `op_entity` on the chain `cm`.
#[must_use]
pub fn chain_turning_of(
    world: &World,
    op_entity: &Entity,
    path: &crate::cl::Toolpath,
    cm: &crate::fixture_chain::ChainMachine,
    wcs: [f64; 3],
) -> camcraft_sim::verify::TurningChain {
    let posting = model::operation_of(world, op_entity)
        .and_then(|op| machine::of_setup(world, op.setup.as_deref()).1.map(|m| chain_posting(world, Some(op_entity), &op, path, &m, cm)));
    let op = model::operation_of(world, op_entity);
    let resolves = || op.as_ref().is_none_or(|op| mount_refusal(world, op.setup.as_deref()).is_none());
    match posting {
        // A track this reading cannot match to the post is left empty: the
        // caller names its steel not judged.
        Some(Ok(posting)) if off_origin(posting, wcs).is_none() && resolves() => {
            let setup = op.as_ref().and_then(|op| op.setup.as_deref());
            chain_turning(&mounted(world, cm, setup), path, wcs, posting)
        }
        Some(Ok(_) | Err(_)) => camcraft_sim::verify::TurningChain { links: chain_links(cm, wcs), track: Vec::new() },
        None => chain_turning(cm, path, wcs, crate::fixture_chain::Posting::Indexed),
    }
}
