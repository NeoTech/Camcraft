//! The depth ladder's plane readings: the part's material above a plane (section plus overhead
//! shadow), cached by plane, under one work budget per generate (#6534). Provenance: the
//! horizontal-plane reading of `slice` (published marching-slices material); no vendor source.

use std::collections::HashMap;
use std::ops::Range;

use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;
use crate::geometry::slice::{material_above_of, shadow_above};

use super::clear_of;

/// Work one contour generate may spend reading planes, in facet units: a full reading
/// (section plus overhead shadow) costs one unit per facet, a section-only reading
/// `1 / READ_ONLY_DIVISOR` of that. Measured on a 117k-facet plate: a full reading takes 0.35 to
/// 0.84 s (3 to 7 us per facet), a section-only one 0.065 s. 8M units is then about 68 full
/// readings (under 60 s) or 545 section-only ones (about 35 s), so a walk that no outline proof
/// shortens ends in a named refusal within about a minute, never in a hang. The budget is shared
/// by every ladder call of one generate that holds a [`Scope`] (the whole-model loops); a ladder
/// call outside a scope has the whole budget to itself.
pub(super) const MAX_PLANE_WORK: usize = 8_000_000;
#[cfg(test)]
thread_local! {
    /// The work the last owning [`Scope`] of this thread had spent when it dropped.
    pub(super) static LAST_SCOPE_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Fault injection: every shadow reading fails (the section still reads).
    pub(super) static SHADOW_FAULT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The overhead shadow above `z`, as a reading error text.
fn shadow_of(facets: &[Triangle], z: f64) -> Result<Region, String> {
    #[cfg(test)]
    if SHADOW_FAULT.with(std::cell::Cell::get) {
        return Err("injected shadow failure".into());
    }
    shadow_above(facets, z).map_err(|e| e.to_string())
}

/// Test hook: spend the whole shared budget of the scope this thread holds.
#[cfg(test)]
pub(super) fn exhaust_scope_for_test() {
    SHARED_WORK.with(|c| c.set(Some(MAX_PLANE_WORK)));
}

/// A section-only reading costs this fraction (1/n) of a full one.
pub(super) const READ_ONLY_DIVISOR: usize = 8;
/// Flank planes read for a ring that is PROVEN clear of the part: only their readability
/// matters (an unreadable plane refuses, #3518), so an even sample of them is read, by
/// section only (the overhead shadow cannot change a ring the part's XY hull already clears).
/// The tip plane of each level is still read in full, shadow included.
pub(super) const PROVEN_FLANK_READS: usize = 16;

thread_local! {
    /// Work spent so far by the generate that holds a [`Scope`] on this thread (`None`: no scope).
    static SHARED_WORK: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// One generate's shared plane budget (#6534): the outermost scope of a thread owns it, a nested
/// one joins it. Dropped, the owner clears it, so the next generate starts from zero.
pub(in crate::machining2d) struct Scope(bool);

impl Scope {
    pub(in crate::machining2d) fn enter() -> Scope {
        Scope(SHARED_WORK.with(|c| {
            let fresh = c.get().is_none();
            if fresh {
                c.set(Some(0));
            }
            fresh
        }))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            #[cfg(test)]
            LAST_SCOPE_WORK.with(|l| l.set(SHARED_WORK.with(|c| c.get()).unwrap_or(0)));
            SHARED_WORK.with(|c| c.set(None));
        }
    }
}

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

    /// Pay `cost` for one fresh plane reading; `Err` once the budget is spent.
    fn spend(&mut self, cost: usize) -> Result<(), String> {
        #[cfg(test)]
        FRESH_READS.with(|c| c.set(c.get() + 1));
        let cost = cost.max(1);
        let spent = SHARED_WORK.with(|c| match c.get() {
            Some(w) => {
                let n = w.saturating_add(cost);
                c.set(Some(n));
                n
            }
            None => {
                self.work = self.work.saturating_add(cost);
                self.work
            }
        });
        if spent > self.budget {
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
            let read = self.spend(self.facets.len()).and_then(|()| {
                let section = material_above_of(self.facets, self.bodies, z).map_err(|e| e.to_string())?;
                let shadow = shadow_of(self.facets, z)?;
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
                .spend(self.facets.len() / READ_ONLY_DIVISOR)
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
