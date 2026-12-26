//! A stated block that the simulation does not have (#9217).
//!
//! Setup2 has its own stock in the same hold as Setup1, and its block is larger
//! than the stock that is there. The simulation enters Setup2 by a clip, and a
//! clip only takes material away, so the additional material is in no later
//! setup. A later setup with a smaller stock of its own is planned on that
//! stock, and its rapids beside it can go into the block that Setup2 states.
//!
//! ## The laws here
//!
//! - **The post is held by name.** Setup2 states more stock than Setup1 can
//!   leave. One of the two is wrong, and the document does not say which one.
//! - **The setups are walked as the simulation walks them**
//!   (`stock_sim::route`), from the first setup that cuts. A program that
//!   starts on the block of Setup2 has that block, so it is not held.
//! - **The blocks are compared, not what the cuts leave.** A Face in Setup1
//!   and the same block in Setup2 is a usual job.
//! - **Only a block that the user stated is read.** An unedited copy is the
//!   work of `setup_stock_copy`.
//! - **A later own stock that covers the block is not held.** Its setup is
//!   planned on that stock. Material over its top is the user's word, as in the
//!   clip: the stock of the setup ends there. So the outline is compared, and
//!   the bottom.
//! - **A setup that takes what an earlier one leaves is not held here.** Its
//!   paths are judged on the whole block where that carry starts.
//! - **A model that does not fill its bounds** cannot show that a block is
//!   inside it, so the post is held.
//!
//! Provenance: our own design; plain re-clamp practice and standard geometry.
//! No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Point3, Triangle, transform_point};
use crate::model;
use crate::schema::Location;
use crate::setup;
use crate::setup_align;
use crate::setup_relative::transform_between;
use crate::setup_stock::{self, StockSource};
use crate::setup_stock_copy::missing;
use crate::stock::StockShape;
use crate::stock_sim::{Cut, cut_of, route};

/// The least length that holds the post, mm: as the check of #8078.
const TOL: f64 = 1e-3;

/// A stated block that the simulation does not have.
struct Lost {
    setup: String,
    /// Where it stands past the stock that is there.
    what: String,
}

/// Where the program stands: the setup it is in, the setup whose block the
/// simulation started on, and the stated blocks that it does not have.
struct Walk {
    at: String,
    origin: String,
    lost: Vec<Lost>,
}

/// One line for each stated block that is not in the simulation, where a later
/// setup of the program has its own stock and does not cover that block.
#[must_use]
pub(crate) fn program_problems(world: &World) -> Vec<String> {
    let mut walk: Option<Walk> = None;
    let mut named: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.suppressed) else { continue };
        let Some(user) = setup::effective(world, op.setup.as_deref()) else { continue };
        // The simulation starts at the first operation that it counts as a cut.
        if walk.is_none() && cut_of(world, &op) != Cut::Counted {
            continue;
        }
        if walk.as_ref().is_some_and(|w| w.at == user) {
            continue;
        }
        let here = go(world, walk.take(), &user);
        if setup_stock::effective(world, &user) != Some(StockSource::FromPrevious) {
            let open = here.lost.iter().find_map(|l| Some((l, not_covered(world, &here.origin, &l.setup, &user)?)));
            if let Some((lost, why)) = open.filter(|(l, _)| !named.contains(&l.setup)) {
                out.push(line(&here.origin, lost, &user, &why));
                named.push(lost.setup.clone());
            }
        }
        walk = Some(here);
    }
    out
}

fn line(origin: &str, lost: &Lost, user: &str, why: &str) -> String {
    let Lost { setup, what } = lost;
    format!(
        "setup '{setup}' states its own stock, and that block {what} - the simulation does not have that material, and \
         the own stock of setup '{user}' {why}, so a rapid in '{user}' can go into material that no check sees: set the \
         stock of '{setup}' to the stock that is there, set the stock of '{origin}' to the full block, or set a stock \
         in '{user}' that covers it"
    )
}

/// The walk from where it stands into `user`, through each setup that the
/// simulation passes.
fn go(world: &World, walk: Option<Walk>, user: &str) -> Walk {
    let way = route::route(world, walk.as_ref().map(|w| w.at.as_str()), Some(user));
    let mut way = way.into_iter().flatten();
    let mut walk = walk.unwrap_or_else(|| {
        let at = way.next().unwrap_or_else(|| user.to_owned());
        let origin = setup_stock::effective_stock_setup(world, Some(&at)).unwrap_or_else(|| at.clone());
        Walk { at, origin, lost: Vec::new() }
    });
    for to in way {
        if setup_stock::between(world, &walk.at, &to) == StockSource::Own {
            if !setup_stock::same_hold(world, &walk.at, &to) {
                // A new block: the piece before it is not on the machine.
                walk.origin.clone_from(&to);
                walk.lost.clear();
            } else if setup_stock::has_declared_stock(world, Some(&to))
                && let Some(what) = stands_past(world, &walk.origin, &to)
            {
                walk.lost.push(Lost { setup: to.clone(), what });
            }
        }
        walk.at = to;
    }
    walk
}

/// The own stock of a setup, in the frame of the setup `seen`.
struct Block {
    shape: StockShape,
    at: Location,
    facets: Vec<Triangle>,
    bounds: Aabb,
}

impl Block {
    fn of(world: &World, name: &str, seen: &str) -> Result<Self, String> {
        let none = || format!("the stock of '{name}' has no geometry");
        let e = setup::stock_entity(world, Some(name)).ok_or_else(none)?;
        let shape = model::stock_def_of(world, &e).ok_or_else(none)?;
        let at = model::transform_of(world, &e).unwrap_or_default();
        let t = transform_between(world, name, seen)?;
        let p = |q: Point3| transform_point(q, t.pos, t.rot);
        let facets: Vec<Triangle> =
            model::world_facets(world, &e).ok_or_else(none)?.iter().map(|f| Triangle::new(p(f.a), p(f.b), p(f.c))).collect();
        if !points(&facets).all(|p| p.is_finite()) {
            return Err(format!("a point of the stock of '{name}' is not a finite number"));
        }
        let bounds = setup_align::bounds(points(&facets)).ok_or_else(none)?;
        Ok(Self { shape, at, facets, bounds })
    }

    /// Does the solid fill its bounds? Read from the volume of the mesh.
    fn fills_its_bounds(&self) -> bool {
        let o = self.bounds.min;
        let six = |f: &Triangle| {
            let [a, b, c] = [f.a, f.b, f.c].map(|p| [p.x - o.x, p.y - o.y, p.z - o.z]);
            a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        };
        let volume = (self.facets.iter().map(six).sum::<f64>() / 6.0).abs();
        let m = self.bounds.max;
        let full = (m.x - o.x) * (m.y - o.y) * (m.z - o.z);
        volume >= full * (1.0 - 1e-6)
    }

    /// How far `p` stands outside the outline of this own stock, seen from +Z.
    /// A standing bar is round; each other stock that the clip accepts is
    /// square to the setup.
    fn out_of_outline(&self, p: Point3) -> f64 {
        if let StockShape::Cylinder { diameter, .. } = self.shape {
            let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, self.at.rot);
            if axis.z.abs() > 0.5 {
                return (p.x - self.at.pos.x).hypot(p.y - self.at.pos.y) - diameter * 0.5;
            }
        }
        let (lo, hi) = (self.bounds.min, self.bounds.max);
        (lo.x - p.x).max(p.x - hi.x).max(lo.y - p.y).max(p.y - hi.y)
    }
}

fn points(facets: &[Triangle]) -> impl Iterator<Item = Point3> + '_ {
    facets.iter().flat_map(|f| [f.a, f.b, f.c])
}

/// Where the block of `stated` stands outside the uncut stock of `origin`, in
/// words; `None` where it does not.
fn stands_past(world: &World, origin: &str, stated: &str) -> Option<String> {
    let read = || -> Result<Option<String>, String> {
        let there = Block::of(world, origin, origin)?;
        let block = Block::of(world, stated, origin)?;
        let all: Vec<Point3> = points(&block.facets).collect();
        let sides = missing(&all, &there.shape, there.at, Some((there.bounds.min, there.bounds.max)))?;
        if !sides.is_empty() {
            return Ok(Some(format!("stands past the stock of setup '{origin}' by {}, seen in '{origin}'", sides.join(", "))));
        }
        let open = matches!(there.shape, StockShape::FromModel { .. }) && !there.fills_its_bounds();
        Ok(open.then(|| format!("can stand past the stock of setup '{origin}', a model that does not fill its bounds")))
    };
    read().unwrap_or_else(|why| Some(format!("cannot be compared with the stock of setup '{origin}' ({why})")))
}

/// Why the own stock of `user` does not cover the block of `stated`, if it does
/// not: the outline seen from +Z, or the bottom where that block also goes
/// under the stock of `origin`.
fn not_covered(world: &World, origin: &str, stated: &str, user: &str) -> Option<String> {
    let read = || -> Result<Option<String>, String> {
        let own = Block::of(world, user, user)?;
        let block = Block::of(world, stated, user)?;
        let bottom = block.bounds.min.z;
        if points(&block.facets).any(|p| own.out_of_outline(p) > TOL) {
            return Ok(Some("is smaller than that block, seen from +Z".to_owned()));
        }
        let under = bottom < own.bounds.min.z - TOL && bottom < Block::of(world, origin, user)?.bounds.min.z - TOL;
        Ok(under.then(|| "ends above the bottom of that block".to_owned()))
    };
    if stated == user {
        return None;
    }
    read().unwrap_or_else(|why| Some(format!("cannot be compared with that block ({why})")))
}
