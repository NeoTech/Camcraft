//! #9139: the program ahead in a carried setup that declares a block over an empty part of the carried stock - our own design notes (the grid law is `camcraft_sim::stock_sim::DeclaredGaps`), no vendor material consulted.
//!
//! The declared block is not taller than the carried one here
//! (`rest::declared_over` has that case), but a round, a model or a turned box
//! does not fill its bounds. In the empty part the declared material is
//! present, and only the operations ahead in the setup itself cut it. Each
//! other column keeps the cuts of the earlier setups.
//!
//! A box that no turn off the quarter turns moved fills its bounds: nothing is
//! read for it, and its grid and its stamp are as before. The same holds for a
//! declared bar inside the carried bar on one axis, at each turn.

use flecs_ecs::prelude::World;

use super::across::{self, Chain};
use super::ahead::Ahead;
use super::declared_over::cut_by;
use crate::geometry::{Point3, Triangle, transform_point};
use crate::stock::StockShape;
use crate::stock_sim::{CarryTurn, DeclaredGaps, Dexel};

/// The columns along the longest side of the block in [`stands_past`].
const READ_COLUMNS: f64 = 256.0;
/// The slack of a bar inside a bar, mm: over the noise of a turned block.
const BAR_TOL: f64 = 1e-5;

/// A declared block, and the uncut carried stock that can leave a part of its
/// own bounds empty, in the consumer's frame.
pub(super) struct DeclaredPast {
    declared: Vec<Triangle>,
    carried: Vec<Triangle>,
}

impl DeclaredPast {
    /// The case of the consumer `setup` of `chain`; `None` when the carried
    /// stock surely fills its bounds, or when `setup` declares no block.
    ///
    /// # Errors
    /// A stock with no geometry.
    pub(super) fn of(world: &World, chain: &Chain, setup: Option<&str>) -> Result<Option<Self>, String> {
        if !can_leave_gaps(world, chain, setup) {
            return Ok(None);
        }
        let origin = crate::setup::effective(world, chain.origin());
        let carried = turned_facets(world, chain, origin.as_deref())?;
        Ok(Some(Self { declared: stock_facets(world, setup)?, carried }))
    }

    /// `left`, what the whole program ahead leaves of the carried stock, with
    /// the declared material in the gaps, cut by those of `own` that cut.
    ///
    /// # Errors
    /// A stock that cannot be read, or a cut that the column grid refuses.
    pub(super) fn grid(&self, left: Dexel, own: &[Ahead]) -> Result<Dexel, String> {
        match DeclaredGaps::of(&left, &self.declared, &self.carried)? {
            Some(gaps) => gaps.fill(&left, |dex| cut_by(dex, own)),
            None => Ok(left),
        }
    }
}

/// The cheap half, for the stamp: does `setup` declare a block, and can the
/// stock that `chain` carries into it leave a part of its bounds empty?
pub(super) fn can_leave_gaps(world: &World, chain: &Chain, setup: Option<&str>) -> bool {
    chain.crosses()
        && crate::setup_stock::has_declared_stock(world, setup)
        && !(chain.segments.iter().all(|s| !matches!(s.turn, Some(CarryTurn::Tilted(_)))) && is_square_box(world, chain.origin()))
        && !is_bar_in_bar(world, chain, setup)
}

/// `p` of the origin setup of `chain`, in the consumer's frame.
fn turned(chain: &Chain, p: Point3) -> Point3 {
    chain.segments.iter().filter_map(|s| s.turn.as_ref()).fold(p, |p, t| t.apply(p))
}

/// Is the declared stock of `setup` a bar inside the carried bar, on one axis?
/// The two are compared as true rounds. Their facets do not agree after a turn
/// that is not a step of the facets, and slivers at the rim would read as gaps.
fn is_bar_in_bar(world: &World, chain: &Chain, setup: Option<&str>) -> bool {
    // The two ends of the axis, and the radius.
    let bar = |setup: Option<&str>| {
        let e = crate::setup::stock_entity(world, setup)?;
        let Some(StockShape::Cylinder { diameter, height }) = crate::model::stock_def_of(world, &e) else {
            return None;
        };
        let at = crate::model::transform_of(world, &e).unwrap_or_default();
        let end = |z: f64| transform_point(Point3::new(0.0, 0.0, z), at.pos, at.rot);
        Some((end(0.0), end(height), diameter * 0.5))
    };
    let origin = crate::setup::effective(world, chain.origin());
    let (Some((a, b, carried_r)), Some((p, q, declared_r))) = (bar(origin.as_deref()), bar(setup)) else {
        return false;
    };
    let (a, b) = (turned(chain, a), turned(chain, b));
    let axis = [b.x - a.x, b.y - a.y, b.z - a.z];
    let len = axis[0].hypot(axis[1]).hypot(axis[2]);
    let on_axis = |e: Point3| {
        let d = [e.x - a.x, e.y - a.y, e.z - a.z];
        let along = (d[0] * axis[0] + d[1] * axis[1] + d[2] * axis[2]) / len;
        let off = |i: usize| d[i] - along * axis[i] / len;
        off(0).hypot(off(1)).hypot(off(2)) <= BAR_TOL && (-BAR_TOL..=len + BAR_TOL).contains(&along)
    };
    // A length of 0 gives no number, and no number is on the axis.
    declared_r <= carried_r + BAR_TOL && on_axis(p) && on_axis(q)
}

/// Is the stock of `setup` a box that is square to its frame? Its volume is
/// then the volume of its bounds.
fn is_square_box(world: &World, setup: Option<&str>) -> bool {
    let origin = crate::setup::effective(world, setup);
    let shape = crate::setup::stock_entity(world, origin.as_deref()).and_then(|e| crate::model::stock_def_of(world, &e));
    let (Some(StockShape::Box { dx, dy, dz }), Some(b)) = (shape, crate::model::stock_world_aabb_for(world, origin.as_deref())) else {
        return false;
    };
    let bounds = (b.max.x - b.min.x) * (b.max.y - b.min.y) * (b.max.z - b.min.z);
    (bounds - dx * dy * dz).abs() <= 1e-9 * bounds
}

/// The stock that the setup of `name` takes from an earlier one is inside these
/// solids together, in the frame of `setup`: the uncut stock of the origin setup
/// after the turns, and the block that `setup` declares (#9001). With them, the
/// setups whose stocks they are. `None` when nothing is carried.
///
/// # Errors
/// A refused carry, or a stock with no geometry.
pub(crate) fn carried_solids(world: &World, name: &str, setup: Option<&str>) -> Result<Option<CarriedSolids>, String> {
    let chain = across::chain_of(world, name, setup, false)?;
    if !chain.crosses() {
        return Ok(None);
    }
    let origin = crate::setup::effective(world, chain.origin());
    let mut out = vec![(origin.clone(), turned_facets(world, &chain, origin.as_deref())?)];
    if crate::setup_stock::has_declared_stock(world, setup) {
        out.push((setup.map(str::to_owned), stock_facets(world, setup)?));
    }
    Ok(Some(out))
}

/// Each setup of [`carried_solids`] with the facets of its stock.
pub(crate) type CarriedSolids = Vec<(Option<String>, Vec<Triangle>)>;

/// The uncut stock of `origin`, the first setup of `chain`, in the consumer's frame.
fn turned_facets(world: &World, chain: &Chain, origin: Option<&str>) -> Result<Vec<Triangle>, String> {
    Ok(stock_facets(world, origin)?
        .iter()
        .map(|f| Triangle::new(turned(chain, f.a), turned(chain, f.b), turned(chain, f.c)))
        .collect())
}

fn stock_facets(world: &World, setup: Option<&str>) -> Result<Vec<Triangle>, String> {
    crate::setup::stock_entity(world, setup)
        .and_then(|e| crate::model::world_facets(world, &e))
        .ok_or_else(|| format!("the stock of setup '{}' has no geometry", setup.unwrap_or_default()))
}

/// For the note on the path of `name`: does its setup declare material in an
/// empty part of the carried stock?
///
/// # Errors
/// A refused carry, or a stock that cannot be read.
pub(crate) fn declared_gaps(world: &World, name: &str, setup: Option<&str>) -> Result<bool, String> {
    let chain = across::chain_of(world, name, setup, false)?;
    match DeclaredPast::of(world, &chain, setup)? {
        Some(past) => stands_past(&past.declared, &past.carried),
        None => Ok(false),
    }
}

/// Does `declared` stand over the empty part or over the top of `carried`,
/// seen from +Z? Both are in one frame.
///
/// # Errors
/// A stock that cannot be read.
pub(crate) fn stands_past(declared: &[Triangle], carried: &[Triangle]) -> Result<bool, String> {
    let points = declared.iter().flat_map(|f| [f.a, f.b, f.c]);
    let b = crate::setup_align::bounds(points).ok_or("the declared stock has no geometry")?;
    let cell = (b.max.x - b.min.x).max(b.max.y - b.min.y) / READ_COLUMNS;
    let grid = Dexel::block(b.min.x, b.min.y, b.max.x, b.max.y, b.max.z, cell).map_err(|e| e.to_string())?;
    Ok(DeclaredGaps::of(&grid, declared, carried)?.is_some())
}
