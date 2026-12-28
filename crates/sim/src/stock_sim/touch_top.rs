//! The height of the stock at one touch of a probe (#9432).
//!
//! The cell of a grid grows with the stock ([`super::auto_cell`]): past about
//! 256 mm it is larger than a 4 mm probe needs, and one column then holds the
//! height of a wall that is only beside the touch. Such a grid is not read at
//! the touch. The retained cuts are read on the ray through the touch itself,
//! and a grid that keeps none has no height there: a slot narrower than a cell
//! can lie between two rows of columns, and then no column shows it.
//!
//! A column of a carried body that is cut through keeps a finite top, and after a
//! flip that is the old face of the block. [`Touched`] knows such a column (#8777).
//!
//! Provenance: our own design; the rays are the ones of the exact carry (#1805).

use super::carry::Body;
use super::carry_cut::Cut;
use super::carry_history::History;
use super::dexel::Dexel;
use crate::geo2d::Point2;

/// Heights nearer than this are one height, in mm. The control lets 0.5 mm pass
/// at the setup probe, so it does not find an error of this read.
const LEVEL: f64 = 0.01;
/// A span shorter than this is a skin that the ray reader leaves between two
/// cuts (its own step is 0.0001 mm), not stock that a probe touches.
const SKIN: f64 = 1e-3;

const NOT_KEPT: &str = "its cuts are not known closer than that, because the mesh of the stock has a gap or a setup tilts the stock";
const CLIP_EDGE: &str = "the edge of the stock of a setup is beside the touch";
const SIDE_ARC: &str = "a cut along an arc from another side is not known closely enough";
const UNREAD: &str = "the cuts before it are too many to read";

impl Dexel {
    /// The top of the stock at `q`, for a probe that needs a cell of `fine`.
    /// A grid as fine as that answers with the column of `q`. `Ok(None)`: no
    /// stock stands above `floor` there.
    ///
    /// # Errors
    /// The reason why a coarser grid does not show the height at `q`.
    pub fn touch_top(&self, q: Point2, floor: f64, fine: f64) -> Result<Option<f64>, &'static str> {
        let stands = |z: &f64| z.is_finite() && *z > floor + 1e-6;
        if self.cell <= fine * (1.0 + 1e-9) {
            return Ok(self.col(q).map(|k| self.top_at(k)).filter(stands));
        }
        match self.history.as_deref().filter(|h| h.record) {
            Some(h) => Ok(ray_top(h, q, floor)?.filter(stands)),
            None => Err(NOT_KEPT),
        }
    }
}

/// The stock that a probe goes down to: its grid with the record of the cuts, and
/// the columns where no stock stands.
#[derive(Clone, Debug)]
pub struct Touched {
    grid: Dexel,
    /// Per column: nothing stands there but a film ([`Body::FILM`]).
    air: Vec<bool>,
}

impl From<Body> for Touched {
    fn from(body: Body) -> Self {
        let air = (0..body.dex.nx * body.dex.ny).map(|k| !body.stands_at(k)).collect();
        Touched { grid: body.dex, air }
    }
}

/// A stock that no setup carried has no floors: its caller knows the one floor.
impl From<Dexel> for Touched {
    fn from(grid: Dexel) -> Self {
        let air = (0..grid.nx * grid.ny).map(|k| !grid.top_at(k).is_finite()).collect();
        Touched { grid, air }
    }
}

impl Touched {
    /// The grid. A column that is cut through still has its top in it: more
    /// stock, never less.
    #[must_use]
    pub fn grid(&self) -> &Dexel {
        &self.grid
    }

    /// Does stock stand in any column?
    #[must_use]
    pub fn stands(&self) -> bool {
        self.air.iter().any(|air| !air)
    }

    /// [`Dexel::touch_top`], with no top in a column that is cut through. The
    /// record of the cuts, which a coarse grid is read with, knows that itself.
    ///
    /// # Errors
    /// As [`Dexel::touch_top`].
    pub fn top(&self, q: Point2, floor: f64, fine: f64) -> Result<Option<f64>, &'static str> {
        let top = self.grid.touch_top(q, floor, fine)?;
        let resolved = self.grid.cell <= fine * (1.0 + 1e-9);
        let air = resolved && self.grid.col(q).and_then(|k| self.air.get(k)).is_some_and(|air| *air);
        Ok(top.filter(|_| !air))
    }
}

/// The top of the highest span on the ray through `q`.
fn top_of(h: &History, q: Point2) -> Result<Option<f64>, &'static str> {
    let spans = h.spans(q.x, q.y).map_err(|_| UNREAD)?;
    if spans.iter().any(|s| !(s.0.is_finite() && s.1.is_finite())) {
        return Err(UNREAD);
    }
    Ok(spans.iter().filter(|s| s.1 - s.0 > SKIN).map(|s| s.1).reduce(f64::max))
}

fn ray_top(h: &History, q: Point2, floor: f64) -> Result<Option<f64>, &'static str> {
    // A stock that no setup turned has no floor in its history.
    let bounded;
    let h = if h.lo.z.is_finite() {
        h
    } else {
        let mut own = h.clone();
        own.lo.z = floor;
        bounded = own;
        &bounded
    };
    if !h.clips.is_empty() {
        clear_of_clip_edges(h, q)?;
    }
    if h.region_cut_ids(q.x, q.x, q.y, q.y).into_iter().filter_map(|i| h.cuts.get(i)).any(|c| from_the_side(c) && c.residual() > LEVEL) {
        return Err(SIDE_ARC);
    }
    top_of(h, q)
}

/// Whether the vertical ray does not run along the axis of the cutter.
fn from_the_side(cut: &Cut) -> bool {
    let (_, d) = cut.frame.ray(0.0, 0.0);
    d[0] != 0.0 || d[1] != 0.0
}

/// The block of a later setup is kept as a grid with its own coarse cell. Its
/// edge is known to that cell only, so it must not be near the touch.
fn clear_of_clip_edges(h: &History, q: Point2) -> Result<(), &'static str> {
    let step = h.clips.iter().map(|c| c.grid.cell).fold(0.0, f64::max);
    let mut uncut = h.clone();
    uncut.truncate_cuts(0);
    let here = top_of(&uncut, q)?;
    for dx in [-step, 0.0, step] {
        for dy in [-step, 0.0, step] {
            let there = top_of(&uncut, Point2::new(q.x + dx, q.y + dy))?;
            let same = match (here, there) {
                (Some(a), Some(b)) => (a - b).abs() <= LEVEL,
                (None, None) => true,
                _ => false,
            };
            if !same {
                return Err(CLIP_EDGE);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "touch_top_tests.rs"]
mod tests;
