//! How near a fixture of another setup must stand for the question of a setup (#10170).
//!
//! No fixture is proved clear here. One that stands in [`Reach`] asks: in the stock, or nearer to the
//! stock and to the paths than the widest part of the tool. What the post writes, with which options, and
//! where the tool is after a stop do not matter for that, so nothing of it is read. Where a number is not
//! known, or the posted place is not the drawn one (a mirrored work offset), each fixture is near.
//! The same where something can turn the part ([`holds_still`]): the steel goes round with the work, or the work
//! comes round to it, and each sum for that had a gap.
//! [`struck`] can only add a fixture that stands further out.
//!
//! Provenance: our own design (the decisions on #10170 and #10402), over our own workholding laws
//! (`fixture_struck`). No vendor material.

use std::slice;

use flecs_ecs::prelude::World;

use super::Steel;
use crate::cl::{Move, Toolpath as ClPath, is_vertical};
use crate::fixture::{self, FixtureBox, MAX_FIXTURE_DIM, MeshedFixture};
use crate::fixture_clash::{PENETRATION_MM, Solid};
use crate::fixture_struck::{op_hits_by, steel_stack_of};
use crate::geometry::{Point3, Triangle};
use crate::machine::{self, Kind, Machine};
use crate::operation::{Family, OpParams, SinkerBurnOp, rotary_first_law::FirstTurns, sinker_op};
use crate::posting::{self, sections::Section};
use crate::schema::Operation;
use crate::verify::SteelBand;
use crate::{fixture_housing, model, part_in_spindle, setup_wcs_flip, smoothing};

/// An arc is read by its chords, this near, mm.
const CHORD_MM: f64 = 0.1;

/// The steel of a fixture as the laws read it.
pub(super) struct Body {
    pub(super) steel: FixtureBox,
    /// None: the box is the steel. The mesh of a body that is no closed solid acquits nothing.
    mesh: Option<MeshedFixture>,
}

impl Body {
    /// None: the fixture has no shape that can be read.
    pub(super) fn of(world: &World, f: &Steel) -> Option<Self> {
        let tris = model::world_facets(world, &f.entity)?;
        if tris.is_empty() || !tris.iter().all(|t| t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
            return None;
        }
        let steel = fixture::steel_box(world, &f.entity)?;
        if !Solid::new(&tris).sure() {
            return Some(Self { steel: with_no_flat_side(steel), mesh: None });
        }
        Some(Self { steel, mesh: fixture::mesh_of(world, f.name.clone(), &f.entity) })
    }
}

/// The box of an open shape. A flat one does not say how thick the steel is on that axis.
fn with_no_flat_side(mut b: FixtureBox) -> FixtureBox {
    let open = |lo: &mut f64, hi: &mut f64| {
        if *hi - *lo <= PENETRATION_MM {
            (*lo, *hi) = (*lo - MAX_FIXTURE_DIM, *hi + MAX_FIXTURE_DIM);
        }
    };
    open(&mut b.min.x, &mut b.max.x);
    open(&mut b.min.y, &mut b.max.y);
    open(&mut b.min.z, &mut b.max.z);
    b
}

fn machine_of(world: &World, section: &Section) -> Option<Machine> {
    machine::of_setup(world, section.op.setup.as_deref()).1
}

/// The cutter, the shank, the holder with its own body, and the spindle where the machine states it.
/// None: there is no tool, or it cannot be read.
fn stack_of(world: &World, section: &Section) -> Option<Vec<SteelBand>> {
    steel_stack_of(world, &section.op, &machine_of(world, section).unwrap_or_default()).ok().flatten().filter(|s| !s.is_empty())
}

/// Does a path of the section, or the first turn of a rotary, meet the fixture? A yes counts also out of
/// [`Reach`]. A no says nothing: the post writes more moves than the path has.
pub(super) fn struck(world: &World, section: &Section, body: &Body, turns: &FirstTurns) -> bool {
    // A copy that cannot be made counts, and so does a clearance height that cannot be read.
    let (Ok(path), true) = (&section.path, section.clearance.is_finite()) else { return true };
    (section.turned && body.steel.max.z > section.clearance)
        || meets(world, section, path, body)
        || turns.meet(world, &section.name, &body.steel, body.mesh.as_ref())
}

/// Does the path meet the fixture, by the laws that read the tool of a setup against its own fixtures?
fn meets(world: &World, cut: &Section, path: &ClPath, body: &Body) -> bool {
    // Those laws find no hit for a tool that is not there.
    if model::find_by_name(world, &cut.op.tool).and_then(|t| model::tool_of(world, &t)).is_none() {
        return true;
    }
    let (meshes, one) = (body.mesh.as_slice(), slice::from_ref(&body.steel));
    // The post can write the joints of the solver or not, and the steel can turn with the work or stand
    // still: a hit in one of the readings counts.
    let turns = path.moves.iter().any(|m| m.rotary.is_some() || m.axis.is_some_and(|a| !is_vertical(&a)));
    let frames: &[_] = if turns { &[(&[][..], one), (one, &[][..])] } else { &[(one, &[][..])] };
    let joints: &[bool] = if path.moves.iter().any(|m| m.axis.is_some()) { &[true, false] } else { &[true] };
    let hits = |steel, joints| op_hits_by(world, Some(&cut.entity), &cut.op, path, steel, meshes, joints).map_or(true, |hits| !hits.is_empty());
    frames.iter().any(|steel| joints.iter().any(|j| hits(*steel, *j)))
}

/// Is it proved that nothing turns the part while the section runs? An axis that nobody can read is no proof.
fn holds_still(world: &World, s: &Section) -> bool {
    let setup = s.op.setup.as_deref();
    let turning = matches!(part_in_spindle::work_kind(world, setup), Kind::Lathe | Kind::MillTurn);
    if turning || part_in_spindle::of(world, setup).is_some() || s.op.params.kind().info().family() == Family::Turn {
        return false;
    }
    let head = match machine::of_setup(world, setup) {
        (_, Some(m)) if no_table(&m) => m.axes.iter().any(|a| a.rotary),
        // With no machine the post takes the default one.
        (file, None) if file.is_empty() && default_has_slides_only() => false,
        _ => return false,
    };
    // A tilted tool on a machine with no head that tilts is a part that somebody turns.
    let still = |m: &Move| m.rotary.is_none() && (head || m.axis.is_none_or(|a| is_vertical(&a)));
    s.path.as_ref().is_ok_and(|p| p.moves.iter().all(still))
}

/// The machine states its slides, and each of its rotaries carries the head.
fn no_table(m: &Machine) -> bool {
    !m.unread_part && m.axes.iter().any(|a| !a.rotary) && m.axes.iter().all(|a| !a.rotary || a.turns_part == Some(false))
}

fn default_has_slides_only() -> bool {
    let machine = posting::default_machine();
    let axes = machine.pointer("/kinematics/static/axes").and_then(serde_json::Value::as_array);
    axes.is_some_and(|all| !all.is_empty() && all.iter().all(|a| matches!(a.get("letter").and_then(serde_json::Value::as_str), Some("X" | "Y" | "Z"))))
}

/// What the cut takes that is no steel of the tool, mm: half of the kerf that a sheet cut states, from the
/// middle of the head, and the spark gap of a sinker EDM, past the electrode. None: it cannot be read.
fn past_the_tool(world: &World, op: &Operation) -> Option<(f64, f64)> {
    let spark = |burn: &SinkerBurnOp| sinker_op::condition_gap(world, op.setup.as_deref(), burn).ok();
    let (kerf, gap) = match &op.params {
        OpParams::PlasmaProfile(p) => (p.kerf, 0.0),
        OpParams::WaterjetProfile(p) => (p.kerf, 0.0),
        OpParams::LaserProfile(p) => (p.kerf, 0.0),
        OpParams::SinkerBurn(p) => (None, spark(p)?),
        OpParams::SinkerSideBurn(p) => (None, spark(&p.burn)?),
        _ => (None, 0.0),
    };
    Some((kerf.unwrap_or_default() / 2.0, gap)).filter(|(kerf, gap)| kerf.is_finite() && gap.is_finite())
}

/// The space that the tools of a setup reach: the stock, each path and the places that the tool comes from,
/// as wide as the stack of the tool. It is one box, so each straight way between two of them is in it.
pub(super) struct Reach {
    lo: [f64; 3],
    hi: [f64; 3],
    /// The lowest place of a spindle whose size the machine does not state. The report names steel over it.
    head: f64,
}

impl Reach {
    /// None: nobody can say how far the tools reach, or something can turn the part. Then each fixture is
    /// near. `all`: the whole program.
    pub(super) fn of(world: &World, stock: Option<&[Triangle]>, mine: &[&Section], all: &[Section]) -> Option<Self> {
        // A flipped axis of one setup is another place for the tool in each setup that shares its offset.
        if all.iter().any(|s| setup_wcs_flip::of_setup(world, s.op.setup.as_deref()).contains(&true)) {
            return None;
        }
        if !mine.iter().all(|s| holds_still(world, s)) {
            return None;
        }
        let mut out = Self { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3], head: f64::INFINITY };
        stock?.iter().flat_map(|t| [t.a, t.b, t.c]).for_each(|p| out.hold(p));
        let (mut side, mut down, mut beside) = (0.0_f64, 0.0_f64, [0.0_f64; 2]);
        for s in mine {
            let (kerf, gap) = past_the_tool(world, &s.op)?;
            // The control can leave the path by this much, and the spark burns past the electrode, to each side and down.
            let off = smoothing::deviation_of(world, &s.op) + gap;
            for m in &s.path.as_ref().ok()?.moves {
                for p in m.segments3(CHORD_MM).into_iter().flat_map(|(p, q)| [p, q]) {
                    out.hold(p);
                    out.hold(Point3::new(p.x, p.y, p.z - off));
                }
            }
            // A probe that finds nothing goes on to the end of its overtravel.
            s.path.as_ref().ok()?.probes.iter().for_each(|p| out.hold(p.target));
            // The way from the last cut of the setup before, also after a stop or a trip home.
            if let Some(p) = s.came_from {
                out.hold(p);
            }
            // A marking head hangs beside the torch. To mark with it, the torch goes the same way to the other side.
            if let Some(m) = machine_of(world, s).and_then(|m| m.marking_head) {
                if !(m.dx.is_finite() && m.dy.is_finite()) {
                    return None;
                }
                beside = [beside[0].max(m.dx.abs()), beside[1].max(m.dy.abs())];
            }
            let stack = stack_of(world, s)?;
            // `f64::max` drops a number that is none.
            if !stack.iter().all(|b| b.r.is_finite() && b.hi.is_finite()) {
                return None;
            }
            let top = stack.iter().fold(0.0, |l: f64, b| l.max(b.hi));
            let wide = CHORD_MM + off + stack.iter().fold(kerf, |w: f64, b| w.max(b.r));
            let long = wide + top;
            let upright = s.stands_upright(world);
            if fixture_housing::gap_of(machine_of(world, s).as_ref()).is_some() {
                let path = s.path.as_ref().ok()?;
                let low = path.moves.iter().map(|m| m.to.z).chain(path.probes.iter().map(|p| p.target.z));
                // A head that tilts can lie at each height.
                out.head = if upright { low.fold(out.head, |h, z| h.min(z - off + top)) } else { f64::NEG_INFINITY };
            }
            side = side.max(if upright { wide } else { long });
            down = down.max(match part_in_spindle::work_kind(world, s.op.setup.as_deref()) {
                // The wire, the jet, the arc or the beam goes out under the work, and nobody states how far.
                Kind::WireEdm | Kind::Waterjet | Kind::Plasma | Kind::Laser => f64::INFINITY,
                _ if upright => 0.0,
                _ => long,
            });
        }
        let known = out.lo.iter().chain(&out.hi).all(|v| v.is_finite()) && side.is_finite();
        // Steel that ends at the foot of the stock is under it. The head and the spindle come from above.
        out.lo = [out.lo[0] - side - beside[0], out.lo[1] - side - beside[1], out.lo[2] - down + PENETRATION_MM];
        out.hi = [out.hi[0] + side + beside[0], out.hi[1] + side + beside[1], f64::INFINITY];
        known.then_some(out)
    }

    /// A point that is no number makes the space one that nobody can read.
    fn hold(&mut self, p: Point3) {
        for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            self.lo[k] = if v.is_finite() { self.lo[k].min(v) } else { f64::NEG_INFINITY };
            self.hi[k] = if v.is_finite() { self.hi[k].max(v) } else { f64::INFINITY };
        }
    }

    /// Can a spindle whose size the machine does not state come to this steel?
    pub(super) fn under_head(&self, steel: &FixtureBox) -> bool {
        steel.max.z > self.head
    }

    /// Does this steel stand in the space? A number that is none is near.
    pub(super) fn holds(&self, steel: &FixtureBox) -> bool {
        let (min, max) = ([steel.min.x, steel.min.y, steel.min.z], [steel.max.x, steel.max.y, steel.max.z]);
        !(0..3).any(|k| max[k] < self.lo[k] || min[k] > self.hi[k])
    }
}

#[cfg(test)]
#[path = "fixture_elsewhere_reach_tests.rs"]
mod tests;
