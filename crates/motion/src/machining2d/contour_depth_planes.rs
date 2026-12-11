//! The depth ladder's plane readings: the part's material above a plane (section plus overhead
//! shadow), cached by plane, under one work budget per ladder call (#6534). Provenance: the
//! horizontal-plane reading of `slice` (published marching-slices material); no vendor source.

use std::collections::HashMap;
use std::ops::Range;

use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;
use crate::geometry::slice::{material_above_of, shadow_above};

use super::clear_of;

/// Work one ladder call may spend reading planes, in facet-plane units (one unit = one facet
/// scanned for one fresh plane). A 117k-facet plate reads about 3 planes per second, so the
/// budget is about 850 planes there: the walk of a dense mesh that has no outline proof ends in
/// a named refusal, never in a hang. Small meshes (the catalog) never come near it.
pub(super) const MAX_PLANE_WORK: usize = 100_000_000;
/// Flank planes read for a ring that is PROVEN clear of the part: only their readability
/// matters (an unreadable plane refuses, #3518), so an even sample of them is read, by
/// section only (the overhead shadow cannot change a ring the part's XY hull already clears).
pub(super) const PROVEN_FLANK_READS: usize = 16;

#[cfg(test)]
thread_local! {
    /// Fresh plane readings of this thread, for the work-bound pins.
    pub(super) static FRESH_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The part material standing above a plane, in its two halves: the
/// cross-section and the shadow of the down-facing faces above it.
/// Kept apart (not united) so a ring clear of a part solid down to the
/// plane reads exactly as before - the shadow only ever adds a veto.
pub(super) struct Above {
    section: Region,
    shadow: Region,
}

/// Material above each plane, cached by plane; `Err` = a slice failed
/// (its reason kept) or the work budget is spent, which every reader treats as
/// "not legal" (fail closed). `bodies` are the per-solid ranges of `facets`
/// (fewer than two: one body).
pub(super) struct Sections<'a> {
    pub(super) facets: &'a [Triangle],
    pub(super) bodies: &'a [Range<usize>],
    cache: HashMap<u64, Result<Above, String>>,
    /// Planes read for readability only (no shadow), for rings proven clear.
    read_cache: HashMap<u64, Result<(), String>>,
    work: usize,
    budget: usize,
}

impl<'a> Sections<'a> {
    pub(super) fn new(facets: &'a [Triangle], bodies: &'a [Range<usize>]) -> Self {
        Self::with_budget(facets, bodies, MAX_PLANE_WORK)
    }

    pub(super) fn with_budget(facets: &'a [Triangle], bodies: &'a [Range<usize>], budget: usize) -> Self {
        Sections { facets, bodies, cache: HashMap::new(), read_cache: HashMap::new(), work: 0, budget }
    }

    /// Pay for one fresh plane reading; `Err` once the budget is spent.
    fn spend(&mut self) -> Result<(), String> {
        #[cfg(test)]
        FRESH_READS.with(|c| c.set(c.get() + 1));
        self.work = self.work.saturating_add(self.facets.len().max(1));
        if self.work > self.budget {
            return Err(format!(
                "the depth walk read more planes of this {}-facet part than its work budget allows - \
                 pick the outline edges, or simplify the model",
                self.facets.len()
            ));
        }
        Ok(())
    }

    pub(super) fn at(&mut self, z: f64) -> Result<&Above, &str> {
        let key = z.to_bits();
        if !self.cache.contains_key(&key) {
            let read = self.spend().and_then(|()| {
                let section = material_above_of(self.facets, self.bodies, z).map_err(|e| e.to_string())?;
                let shadow = shadow_above(self.facets, z).map_err(|e| e.to_string())?;
                Ok(Above { section, shadow })
            });
            self.cache.insert(key, read);
        }
        match self.cache.get(&key) {
            Some(Ok(a)) => Ok(a),
            Some(Err(e)) => Err(e.as_str()),
            None => Err("plane reading lost"),
        }
    }

    /// Whether the part can be sectioned at `z` (section only, no shadow).
    pub(super) fn readable(&mut self, z: f64) -> Result<(), String> {
        let key = z.to_bits();
        if let Some(r) = self.cache.get(&key) {
            return r.as_ref().map(|_| ()).map_err(Clone::clone);
        }
        if !self.read_cache.contains_key(&key) {
            let read = self
                .spend()
                .and_then(|()| material_above_of(self.facets, self.bodies, z).map(|_| ()).map_err(|e| e.to_string()));
            self.read_cache.insert(key, read);
        }
        self.read_cache.get(&key).cloned().unwrap_or_else(|| Err("plane reading lost".into()))
    }

    /// The ring keeps `need` off the part's material strictly above `z`:
    /// out of its section and out of the shadow of what hangs above.
    /// (Clear of both halves is clear of their union: outside each, the
    /// union's boundary distance is the nearer of the two.)
    pub(super) fn clear(&mut self, pts: &[Point2], z: f64, need: f64) -> bool {
        let Ok(a) = self.at(z) else { return false };
        let need2 = need.max(0.0) * need.max(0.0);
        clear_of(&a.section, pts, need2) && clear_of(&a.shadow, pts, need2)
    }
}

/// The flank planes of one level: vertex heights strictly above the tip plane and under
/// `above`. A ring not proven clear reads the lowest `max` of them; a proven ring reads an
/// even sample of [`PROVEN_FLANK_READS`] across the whole window (ends included).
pub(super) fn flank_planes(heights: &[f64], lo: f64, above: f64, proven: bool, max: usize) -> Vec<f64> {
    let window = heights.iter().copied().filter(|&v| v > lo && v < above);
    if !proven {
        return window.take(max).collect();
    }
    let all: Vec<f64> = window.collect();
    let (n, k) = (all.len(), PROVEN_FLANK_READS);
    if n <= k {
        return all;
    }
    (0..k).map(|i| all[i * (n - 1) / (k - 1)]).collect()
}
