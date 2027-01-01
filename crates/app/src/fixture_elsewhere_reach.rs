//! How near a fixture of another setup must stand for the question of a setup (#10170).
//!
//! No fixture is proved clear here. One that stands in [`Reach`] asks: in the stock, or nearer to the
//! stock and to the paths than the widest part of the tool. What the post writes, with which options, and
//! where the tool is after a stop do not matter for that, so nothing of it is read. Where a number is not
//! known, or the posted place is not the drawn one (a mirrored work offset), each fixture is near.
//! [`struck`] can only add a fixture that stands further out.
//!
//! Provenance: our own design (the decisions on #10170 and #10402), over our own workholding laws
//! (`fixture_struck`) and the rigid motion about a fixed line. No vendor material.

use std::slice;

use flecs_ecs::prelude::World;

use super::Steel;
use crate::cl::{Toolpath as ClPath, is_vertical};
use crate::fixture::{self, FixtureBox, MAX_FIXTURE_DIM, MeshedFixture};
use crate::fixture_clash::{PENETRATION_MM, Solid};
use crate::fixture_struck::{op_hits_by, steel_stack_of};
use crate::geometry::{Point3, Triangle};
use crate::machine::{self, Kind, Machine};
use crate::operation::rotary_first_law::FirstTurns;
use crate::posting::{sections::{Section, Start}, swing_pivot};
use crate::verify::SteelBand;
use crate::{model, part_in_spindle, setup_wcs_flip};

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

/// The space that the tools of a setup reach: the stock, each path and the places that the tool comes from,
/// as wide as the stack of the tool. It is one box, so each straight way between two of them is in it.
pub(super) struct Reach {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Reach {
    /// None: nobody can say how far the tools reach, so each fixture is near. `all`: the whole program.
    pub(super) fn of(world: &World, here: Option<&str>, stock: Option<&[Triangle]>, mine: &[&Section], all: &[Section]) -> Option<Self> {
        // A flipped axis of one setup is another place for the tool in each setup that shares its offset.
        if all.iter().any(|s| setup_wcs_flip::of_setup(world, s.op.setup.as_deref()).contains(&true)) {
            return None;
        }
        let mut out = Self { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3] };
        stock?.iter().flat_map(|t| [t.a, t.b, t.c]).for_each(|p| out.hold(p));
        let (mut side, mut up, mut down) = (0.0_f64, 0.0_f64, 0.0_f64);
        for s in mine {
            for m in &s.path.as_ref().ok()?.moves {
                m.segments3(CHORD_MM).into_iter().for_each(|(p, q)| [p, q].into_iter().for_each(|p| out.hold(p)));
            }
            if let Start::At(p) = s.start {
                out.hold(p);
            }
            let stack = stack_of(world, s)?;
            let wide = CHORD_MM + stack.iter().fold(0.0, |w: f64, b| w.max(b.r));
            let long = stack.iter().fold(0.0, |l: f64, b| l.max(b.hi));
            let (x, u, d) = match part_in_spindle::work_kind(world, s.op.setup.as_deref()) {
                _ if s.stands_upright(world) => (wide, f64::INFINITY, 0.0),
                // The guides are over the work and under it, and nobody states their size.
                Kind::WireEdm => (wide + long, f64::INFINITY, f64::INFINITY),
                Kind::Lathe | Kind::MillTurn if !s.over => (wide + long, wide + long, wide + long),
                Kind::Lathe | Kind::MillTurn | Kind::Mill | Kind::SinkerEdm | Kind::Plasma | Kind::Waterjet | Kind::Laser => (wide + long, f64::INFINITY, wide + long),
            };
            (side, up, down) = (side.max(x), up.max(u), down.max(d));
        }
        for s in mine {
            out.turn(world, here, machine_of(world, s).as_ref())?;
        }
        let known = out.lo.iter().chain(&out.hi).all(|v| v.is_finite()) && side.is_finite();
        // Steel that ends at the foot of the stock is under it.
        out.lo = [out.lo[0] - side, out.lo[1] - side, out.lo[2] - down + PENETRATION_MM];
        out.hi = [out.hi[0] + side, out.hi[1] + side, out.hi[2] + up];
        known.then_some(out)
    }

    /// A point that is no number makes the space one that nobody can read.
    fn hold(&mut self, p: Point3) {
        for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            self.lo[k] = if v.is_finite() { self.lo[k].min(v) } else { f64::NEG_INFINITY };
            self.hi[k] = if v.is_finite() { self.hi[k].max(v) } else { f64::INFINITY };
        }
    }

    /// The work goes round with a table: each point keeps its distance from the line. Two lines that do
    /// not meet move a point by two times the way between them at most. None: the place of the lines is
    /// not stated.
    fn turn(&mut self, world: &World, here: Option<&str>, machine: Option<&Machine>) -> Option<()> {
        let tables = machine.into_iter().flat_map(|m| &m.axes).filter(|a| a.rotary && a.turns_part != Some(false));
        let apart: Vec<f64> = tables.map(|a| [a.pivot, a.offset].iter().flatten().map(|v| v[0].hypot(v[1]).hypot(v[2])).sum()).collect();
        if apart.is_empty() {
            return Some(());
        }
        let about = swing_pivot::about(world, here);
        if !about.stated {
            return None;
        }
        let far = (0..3).map(|k| (self.hi[k] - about.point[k]).abs().max((self.lo[k] - about.point[k]).abs())).fold(0.0, f64::hypot);
        let r = far + 2.0 * apart.iter().sum::<f64>();
        for k in 0..3 {
            (self.lo[k], self.hi[k]) = (self.lo[k].min(about.point[k] - r), self.hi[k].max(about.point[k] + r));
        }
        Some(())
    }

    /// Does this steel stand in the space? A number that is none is near.
    pub(super) fn holds(&self, steel: &FixtureBox) -> bool {
        let (min, max) = ([steel.min.x, steel.min.y, steel.min.z], [steel.max.x, steel.max.y, steel.max.z]);
        !(0..3).any(|k| max[k] < self.lo[k] || min[k] > self.hi[k])
    }
}
