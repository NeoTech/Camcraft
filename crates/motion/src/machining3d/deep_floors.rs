//! #10284: with a stock to leave of 0, a flat floor under the first ladder
//! plane gets a level of its own too, on the band of that floor only
//! (#5446). Before, such a floor kept up to one stepdown of stock where it
//! lay between two planes. Each such level is cut on trial ([`Trial`]): a
//! floor that the tool cannot enter is left and named, and the rest of the
//! operation stands as it did.
//! Provenance: our own floor discovery over the triangle mesh; no vendor
//! material.

use super::floor_levels::flat_top;
use super::params::Pocket3DParams;
use super::rest_standing::StockNow;
use super::tool_fit::{Skipped, mm};
use super::troch;

use crate::cl::PathBuilder;
use crate::cl::MoveKind;
use crate::geo2d::Region;
use crate::geometry::{Point3, Triangle};
use crate::links::{Link, LinkTally};
use crate::machining2d::GenError;

/// Two heights this close (mm) are one level, as in the ladder's own list.
const SAME: f64 = 1e-9;

/// Floors within this height (mm) share the level of the highest one, and
/// a floor this little under a ladder plane is left to that plane: the
/// last digit that a program posts. It takes in the rounding of an STL's
/// 32-bit numbers and of a turned setup.
pub(super) const MICRON: f64 = 1e-3;

/// A floor this little (mm) over a ladder plane is in that plane's cut
/// already: `slice::material_above` reads the part 1e-6 over the plane.
const GRAZE: f64 = 5e-7;

/// The most floor heights that get a level of their own. Each one costs a
/// slice of the model: a relief of a picture has hundreds of small flats.
pub(super) const MAX_FLOORS: usize = 100;

/// The most floors that one note lists.
const LISTED: usize = 10;

/// The floors of one ladder: their levels, top down, and how many more
/// floor heights got none ([`MAX_FLOORS`]).
#[derive(Default)]
pub(super) struct Floors {
    pub zs: Vec<f64>,
    pub more: usize,
    /// The levels that left a narrow ledge ([`area`]), as they were read.
    pub narrow: std::cell::RefCell<Vec<f64>>,
}

/// The flat floors from Bottom Z up to the first plane under Top Z (and a
/// hair over it: a level there would lap the whole plane twice) that no
/// plane of the ladder `planes` (top down) cuts to height. A positive
/// stock to leave has its levels from `cut_levels` itself.
pub(super) fn find(facets: &[Triangle], p: &Pocket3DParams, planes: &[f64]) -> Floors {
    let first = planes.iter().copied().find(|z| *z < p.top_z);
    let Some(first) = first.filter(|_| p.stock_to_leave <= 0.0) else {
        return Floors::default();
    };
    let mut flats: Vec<(f64, f64)> = facets
        .iter()
        .filter_map(|t| flat_top(t).map(|z| (z, plan_area(t))))
        .filter(|(z, area)| *z <= first + MICRON && *z < p.top_z && *z >= p.bottom_z && *area > SAME)
        .collect();
    flats.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut floors: Vec<(f64, f64)> = Vec::new();
    for (z, area) in flats {
        match floors.last_mut() {
            Some(top) if top.0 - z <= MICRON => top.1 += area,
            _ => floors.push((z, area)),
        }
    }
    floors.retain(|(z, _)| over(planes, z - GRAZE).is_none_or(|q| q - z > MICRON));
    let more = floors.len().saturating_sub(MAX_FLOORS);
    if more > 0 {
        floors.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.total_cmp(&a.0)));
        floors.truncate(MAX_FLOORS);
        floors.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    Floors { zs: floors.into_iter().map(|(z, _)| z).collect(), more, ..Floors::default() }
}

/// The lowest plane at or over `z`, of planes sorted top down.
fn over(planes: &[f64], z: f64) -> Option<f64> {
    planes.partition_point(|q| *q >= z - SAME).checked_sub(1).and_then(|i| planes.get(i).copied())
}

/// A facet's area in plan (mm²).
fn plan_area(t: &Triangle) -> f64 {
    ((t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.c.x - t.a.x) * (t.b.y - t.a.y)).abs() * 0.5
}

impl Floors {
    /// Is `z` the level of one of these floors?
    pub(super) fn holds(&self, z: f64) -> bool {
        self.zs.iter().any(|f| (f - z).abs() <= SAME)
    }

    /// The level that cuts the flat facet with its highest corner at `z`.
    pub(super) fn level_of(&self, z: f64) -> Option<f64> {
        over(&self.zs, z).filter(|f| f - z <= MICRON)
    }
}

/// Half the width (mm) of the strips of a floor that are chords of arcs.
const SLIVER: f64 = 0.01;

/// The least width of a ledge that the tool goes along the wall for, in
/// tool diameters. The stairs of a relief have very many narrower ones.
const LEDGE: f64 = 1.0 / 6.0;

/// The area of one deep floor's level, and whether a ledge narrower than
/// [`LEDGE`] stays out of it. `target`: all that is open there.
/// `cover`: the floor's `faces` grown by the tool radius `r`, which gives
/// the tool the floor itself. Beside a wall, a ledge narrower than the
/// radius has no such room, so there the area reaches one more radius
/// out: every centre whose disc is on that part of the ledge. The air
/// beside the stock is not in it: a ring there is a lap that cuts nothing,
/// and a ring set back into the air took the entry away from floors at the
/// stock's edge.
pub(super) fn area(target: &Region, faces: &Region, cover: &Region, r: f64) -> Result<(Region, bool), GenError> {
    let swept = |a: &Region| a.offset(-r).and_then(|c| c.offset(r));
    let mut own = target.intersect(cover)?;
    let mut missed = faces.intersect(&swept(target)?)?.difference(&swept(&own)?)?;
    let wide = missed.offset(-LEDGE * r)?;
    if !wide.is_empty() {
        own = own.union(&target.intersect(&wide.offset((LEDGE + 2.0) * r)?)?)?;
        missed = missed.difference(&swept(&own)?)?;
    }
    Ok((own, !missed.offset(-SLIVER)?.is_empty()))
}

/// What one level can change in the ladder's run, as it was before it.
struct Before {
    z: f64,
    b: PathBuilder,
    narrow: Skipped,
    lifted: LinkTally,
    tr: troch::Run,
    last_z: Option<f64>,
}

/// The floor level under trial, and the floors left because the tool has
/// no permitted entry there.
#[derive(Default)]
pub(super) struct Trial {
    before: Option<Before>,
    /// Where the tool stood before the floors since the last plane.
    back: Option<Point3>,
    failed: bool,
    left: Vec<f64>,
}

impl Trial {
    /// The level at `z` is a floor's own (`deep`): keep the run as it is.
    /// Else it is a plane of the ladder: it starts where it would start
    /// without the floors cut since the plane above, so its entry is the
    /// same one (a ramp from another place can be refused).
    pub(super) fn begin(&mut self, deep: bool, z: f64, p: &Pocket3DParams, (b, narrow, lifted, tr, last_z): (&mut PathBuilder, &Skipped, &LinkTally, &troch::Run, Option<f64>)) {
        self.failed = false;
        if let Some(at) = self.back.take_if(|_| !deep) {
            let here = b.at();
            b.push(MoveKind::Rapid, Point3::new(here.x, here.y, p.clearance_z), None);
            b.push(MoveKind::Rapid, Point3::new(at.x, at.y, p.clearance_z), None);
            if p.links.level == Link::KeepDown && at.z < p.clearance_z {
                // The link to the next plane goes on from the depth it left.
                let over = at.z + p.links.approach.plunge_height;
                if over > at.z && over < p.clearance_z {
                    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, over), None);
                }
                b.push(MoveKind::Plunge, at, Some(p.plunge_feed));
            }
        }
        self.before = deep.then(|| Before { z, b: b.clone(), narrow: narrow.clone(), lifted: lifted.clone(), tr: tr.clone(), last_z });
    }

    /// A step of a level, passed through. `None`: the step refused a
    /// floor under trial, which costs that floor and not the operation.
    pub(super) fn plan<T>(&mut self, plan: Result<T, GenError>) -> Result<Option<T>, GenError> {
        match plan {
            Err(e) if self.before.is_some() && !matches!(e, GenError::Cancelled) => {
                self.failed = true;
                Ok(None)
            }
            plan => plan.map(Some),
        }
    }

    /// A law that only the last level of a run must keep (`exit_at`), read
    /// at the end of a floor's level, which can be that one.
    pub(super) fn check(&mut self, law: impl FnOnce() -> Result<(), GenError>) -> Result<(), GenError> {
        if self.before.is_some() {
            self.plan(law())?;
        }
        Ok(())
    }

    /// The end of a level: a floor that was refused is taken back whole.
    pub(super) fn settle(&mut self, b: &mut PathBuilder, narrow: &mut Skipped, lifted: &mut LinkTally, tr: &mut troch::Run, last_z: &mut Option<f64>, now: &mut StockNow) {
        let Some(was) = self.before.take() else { return };
        let said = b.notes().get(was.b.notes().len()..).unwrap_or(&[]);
        if !self.failed && crate::approach::refusal_in(said).is_none() {
            self.back.get_or_insert(was.b.at());
            return;
        }
        self.left.push(was.z);
        (*b, *narrow, *lifted, *tr, *last_z) = (was.b, was.narrow, was.lifted, was.tr, was.last_z);
        *now = StockNow::new();
    }

    /// Name the floors that keep stock. `planes`: the ladder, top down.
    pub(super) fn say(&self, b: &mut PathBuilder, floors: &Floors, planes: &[f64], top_z: f64) {
        for (what, zs) in [(FLOORS_LEFT, &self.left), (LEDGES_LEFT, &*floors.narrow.borrow())] {
            if zs.is_empty() {
                continue;
            }
            let mut list: Vec<String> = zs.iter().take(LISTED).map(|z| format!("Z{} (up to {} mm can stay)", mm(*z), mm(over(planes, *z).unwrap_or(top_z) - z))).collect();
            if zs.len() > LISTED {
                list.push(format!("and {} more", zs.len() - LISTED));
            }
            b.note(format!("{what}: {}", list.join(", ")));
        }
        if floors.more > 0 {
            b.note(format!("{FLOORS_OVER}: {} more flat floor heights can keep up to one stepdown of stock", floors.more));
        }
    }
}

/// The first words of the note that names the floors the tool cannot enter.
pub const FLOORS_LEFT: &str = "flat floors not cut to height, because the tool has no permitted entry there";

/// The first words of the note that names the floors with a narrow ledge.
pub const LEDGES_LEFT: &str = "flat ledges left out, because they are narrower than a sixth of the tool diameter and stand beside a wall";

/// The first words of the note on floors over the count of [`MAX_FLOORS`].
pub const FLOORS_OVER: &str = "flat floors not cut to height, because the model has more than 100 of them (the largest 100 are cut)";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Entry3D;
    use crate::machining2d::{AdaptiveMethod, PocketStrategy};

    /// A stopped job is no floor without an entry: the stop goes through.
    #[test]
    fn a_cancelled_level_is_not_a_floor_left() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
        let p = Pocket3DParams {
            pass_start: Default::default(),
            tool_diameter: 6.0,
            stepover: 2.0,
            stock_to_leave: 0.0,
            clearance_z: 5.0,
            top_z: 0.0,
            bottom_z: -14.0,
            stepdown: 5.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            strategy: PocketStrategy::OffsetRings,
            retract_z: None,
            entry: Entry3D::Helix,
            helix_radius: 1.0,
            optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
            links: crate::links::Links::ROUGH3D,
        };
        let run = troch::Run::new(AdaptiveMethod::Spiral, &p, true);
        let mut trial = Trial::default();
        trial.begin(true, -8.0, &p, (&mut b, &Skipped::new(&Region::empty()), &LinkTally::default(), &run, None));
        assert_eq!(trial.plan::<()>(Err(GenError::Cancelled)), Err(GenError::Cancelled));
        assert_eq!(trial.plan::<()>(Err(GenError::Invalid("no room".into()))), Ok(None));
    }
}
