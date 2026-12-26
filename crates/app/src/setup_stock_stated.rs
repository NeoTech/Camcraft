//! A stated block that the simulation does not have (#9217, #9239).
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
//! - **A setup that takes what an earlier one leaves is read by the block where
//!   that carry starts.** Its paths are judged on that whole block, so it is
//!   not held when that is the stated block.
//! - **Such a setup can state a block too** (#9239). A carry adds no material,
//!   so that block is lost in the same way. The route can leave the setup out,
//!   so each setup between two steps is read. A later setup whose carry goes
//!   through it is not the work of this clause.
//! - **A clip to a lower block takes the top away.** A later block that states
//!   that top again is lost inside the outline of the lower one. After a turn
//!   of the part, that top can stand beside the lower block or under it, so
//!   then the whole stated block must be covered.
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
use crate::setup_stock_copy::{length, missing, stands_on};
use crate::stock::StockShape;
use crate::stock_sim::{Cut, cut_of, route};

/// The least length that holds the post, mm: as the check of #8078.
const TOL: f64 = 1e-3;

/// A stated block that the simulation does not have.
struct Lost {
    setup: String,
    /// The setup takes the stock "from previous", and states a block too.
    carried: bool,
    /// The setup whose lower block took the top away; `None` where the block
    /// stands past the one that the simulation started on.
    low: Option<String>,
    /// Where it stands past the stock that is there.
    what: String,
}

/// Where the program stands: the setup it is in, the setup whose block the
/// simulation started on, the setups whose block clipped it, and the stated
/// blocks that it does not have.
struct Walk {
    at: String,
    origin: String,
    clips: Vec<String>,
    lost: Vec<Lost>,
}

/// One line for each stated block that is not in the simulation, where a later
/// setup of the program stands on a stock that does not cover that block.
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
        // The block that `user` is planned on: its own, or the one that its
        // carry starts on.
        let stands = stands_on(world, &user);
        for lost in &here.lost {
            if named.contains(&lost.setup) {
                continue;
            }
            if let Some(why) = not_covered(world, &here.origin, lost, &stands) {
                out.push(line(&here.origin, lost, &stands, &user, &why));
                named.push(lost.setup.clone());
            }
        }
        walk = Some(here);
    }
    out
}

fn line(origin: &str, lost: &Lost, stands: &str, user: &str, why: &str) -> String {
    let Lost { setup, carried, low, what } = lost;
    let states = if *carried { "takes the stock 'from previous' and states a block too" } else { "states its own stock" };
    let there = low.as_deref().unwrap_or(origin);
    let taken = if stands == user { String::new() } else { format!(", which setup '{user}' takes,") };
    format!(
        "setup '{setup}' {states}, and that block {what} - the simulation does not have that material, and \
         the own stock of setup '{stands}'{taken} {why}, so a rapid in '{user}' can go into material that no check \
         sees: set the stock of '{setup}' to the stock that is there, set the stock of '{there}' to the full block, or \
         set a stock in '{stands}' that covers it"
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
        let mut walk = Walk { at: at.clone(), origin: origin.clone(), clips: Vec::new(), lost: Vec::new() };
        for name in carried_and_stated(world, &origin, &at) {
            walk.compare(world, &name, true);
        }
        walk
    });
    for to in way {
        // Before the own stock of `to`: a new block takes these away too, and
        // a clip to `to` is after them.
        for name in carried_and_stated(world, &walk.at, &to) {
            walk.compare(world, &name, true);
        }
        if setup_stock::between(world, &walk.at, &to) == StockSource::Own {
            if !setup_stock::same_hold(world, &walk.at, &to) {
                // A new block: the piece before it is not on the machine.
                walk.origin.clone_from(&to);
                walk.clips.clear();
                walk.lost.clear();
            } else {
                if setup_stock::has_declared_stock(world, Some(&to)) {
                    walk.compare(world, &to, false);
                }
                walk.clips.push(to.clone());
            }
        }
        walk.at = to;
    }
    walk
}

impl Walk {
    /// Record where the stated block of `name` is not in the simulation.
    fn compare(&mut self, world: &World, name: &str, carried: bool) {
        let past = stands_past(world, &self.origin, name).map(|what| (None, what));
        let over = self.clips.iter().filter_map(|low| stands_over(world, low, name).map(|what| (Some(low.clone()), what)));
        let found: Vec<_> = past.into_iter().chain(over).collect();
        self.lost.extend(found.into_iter().map(|(low, what)| Lost { setup: name.to_owned(), carried, low, what }));
    }
}

/// The setups after `from`, up to and with `to`, that take their stock "from
/// previous" and state a block.
fn carried_and_stated(world: &World, from: &str, to: &str) -> Vec<String> {
    let after = setup::names(world).into_iter().skip_while(|n| n != from).skip(1);
    let mut out = Vec::new();
    if from == to {
        return out;
    }
    for name in after {
        let last = name == to;
        if setup_stock::effective(world, &name) == Some(StockSource::FromPrevious)
            && setup_stock::has_declared_stock(world, Some(&name))
        {
            out.push(name);
        }
        if last {
            break;
        }
    }
    out
}

/// Whether the setup `a` is `b`, or is after it.
fn not_before(world: &World, a: &str, b: &str) -> bool {
    setup::names(world).iter().skip_while(|n| *n != b).any(|n| n == a)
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

/// Where the block of `stated` stands over the block of `low`, in words. The
/// clip to `low` ended the stock at its top, inside its outline.
fn stands_over(world: &World, low: &str, stated: &str) -> Option<String> {
    let read = || -> Result<Option<String>, String> {
        let there = Block::of(world, low, low)?.bounds;
        let block = Block::of(world, stated, low)?.bounds;
        let apart = |lo: f64, hi: f64, l: f64, h: f64| hi.min(h) - lo.max(l) <= TOL;
        let up = block.max.z - there.max.z;
        if up <= TOL
            || apart(there.min.x, there.max.x, block.min.x, block.max.x)
            || apart(there.min.y, there.max.y, block.min.y, block.max.y)
        {
            return Ok(None);
        }
        Ok(Some(format!("stands {} over the stock of setup '{low}', where the stock ends since then", length(up))))
    };
    read().unwrap_or_else(|why| Some(format!("cannot be compared with the stock of setup '{low}' ({why})")))
}

/// Why the own stock of `stands` does not cover the lost block, if it does not:
/// the outline seen from +Z, or the bottom where that block also goes under the
/// stock of `origin`. A top that a lower block took away is lost only inside
/// the outline of that lower block, so a stock that covers either one is right.
/// This is not so where the part is turned after the lower block.
///
/// A lost block of `stands`, or of a setup after it, is not judged: the later
/// setup is that setup, or its carry goes through it.
fn not_covered(world: &World, origin: &str, lost: &Lost, stands: &str) -> Option<String> {
    let read = || -> Result<Option<String>, String> {
        let own = Block::of(world, stands, stands)?;
        let block = Block::of(world, &lost.setup, stands)?;
        let out = |b: &Block| points(&b.facets).any(|p| own.out_of_outline(p) > TOL);
        let smaller = || Some("is smaller than that block, seen from +Z".to_owned());
        if let Some(low) = lost.low.as_ref().filter(|low| setup_stock::same_hold(world, low, stands)) {
            return Ok(if out(&block) && out(&Block::of(world, low, stands)?) { smaller() } else { None });
        }
        if out(&block) {
            return Ok(smaller());
        }
        let bottom = block.bounds.min.z;
        let under = bottom < own.bounds.min.z - TOL
            && (lost.low.is_some() || bottom < Block::of(world, origin, stands)?.bounds.min.z - TOL);
        Ok(under.then(|| "ends above the bottom of that block".to_owned()))
    };
    if not_before(world, &lost.setup, stands) {
        return None;
    }
    read().unwrap_or_else(|why| Some(format!("cannot be compared with that block ({why})")))
}
