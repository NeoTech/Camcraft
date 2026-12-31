//! One rest model read by several threads (#9979): each thread has its own [`Rest`] over the same cuts, grids and sections - the common split of shared read-only data and private notes; our own design.

use super::{Arc, Cell, RefCell, Rest, Threshold};
use crate::geometry::Triangle;
use std::collections::HashMap;

impl Rest<'_, '_> {
    /// The same rest model for another thread. The large data is shared. What it
    /// notes ([`Rest::failed_slice`], [`Rest::law_failed`], the counts) is its own.
    /// In a view the section of a slab stands only for planes that the path cuts at:
    /// the scan reads each of them exactly, so it meets a failed one. Any other
    /// plane (the tip of a ramp in work) has its own section, so its failure
    /// does not depend on what another thread asked first.
    pub(in crate::verify) fn fork(&self) -> Self {
        Self {
            cx: self.cx,
            bodies: self.bodies,
            island_cache: self.island_cache.fork(),
            failed_slice: Cell::new(None),
            law_failed: Cell::new(false),
            slabs: Arc::clone(&self.slabs),
            slab_cache: RefCell::new(self.slab_cache.borrow().clone()),
            flat: Arc::clone(&self.flat),
            view: true,
            sliced: Cell::new(0),
            cut: Arc::clone(&self.cut),
            index: Arc::clone(&self.index),
            threshold: Threshold::fork(&self.threshold),
            hidden_cache: RefCell::new(HashMap::new()),
            overhead_cache: RefCell::new(HashMap::new()),
        }
    }

    /// The slab whose one section stands for plane `z`.
    pub(super) fn shares(&self, facets: &[Triangle], z: f64) -> Option<usize> {
        let cuts = || self.cut.binary_search_by(|c| c.2.total_cmp(&z)).is_ok();
        self.slab_of(facets, z).filter(|_| !self.flat.contains(&z.to_bits()) && (!self.view || cuts()))
    }

    /// Slice each prismatic slab that the planes `zs` read, one time and before
    /// the threads start. The section of a slab is the one of the first plane
    /// that asks, so else the threads would decide which plane that is. A slab
    /// that can not be sliced is noted: the scan reads nothing then, and the read
    /// of one thread names the plane.
    pub(in crate::verify) fn slice_slabs(&self, facets: &[Triangle], zs: &[(u64, usize)]) {
        for &(key, at) in zs {
            let z = f64::from_bits(key);
            if !z.is_finite() || self.flat.contains(&key) {
                continue;
            }
            let Some(k) = self.slab_of(facets, z).filter(|k| !self.slab_cache.borrow().contains_key(k)) else {
                continue;
            };
            if crate::stop::requested() {
                return;
            }
            let Some(s) = self.section(facets, z) else { return self.note_failed(at, z) };
            self.slab_cache.borrow_mut().insert(k, s);
        }
    }

    /// How many slabs have their section in this view; the tests read it.
    #[cfg(test)]
    pub(in crate::verify) fn slabs_sliced(&self) -> usize {
        self.slab_cache.borrow().len()
    }

    /// Take the slab sections and the counts of a [`Rest::fork`] that read all its
    /// planes. The sections of the planes are shared.
    pub(in crate::verify) fn join(&self, fork: &Rest) {
        self.slab_cache.borrow_mut().extend(fork.slab_cache.borrow().iter().map(|(k, s)| (*k, Arc::clone(s))));
        self.add_counts(fork);
    }

    /// Empty the shared section cache. A fork that met a failed section can have
    /// put another section there than the read of one thread takes, or a failure
    /// that this read does not meet.
    pub(in crate::verify) fn forget_sections(&self) {
        self.island_cache.forget();
    }

    pub(in crate::verify) fn is_view(&self) -> bool {
        self.view
    }

    /// Add the counts of a [`Rest::fork`] that is done.
    pub(in crate::verify) fn add_counts(&self, fork: &Rest) {
        self.sliced.set(self.sliced.get().saturating_add(fork.sliced.get()));
        self.threshold.add_counts(&fork.threshold);
    }
}
