//! Bounded edge-budget cache for per-plane `IndexedSlice` entries (#7515).
//!
//! Keeps the live edges of the sections that only this cache holds under
//! `max_edges`, with FIFO eviction. An evicted plane is sliced again from the
//! same facets when a law asks for it, so eviction costs time and never moves
//! a finding. Two kinds of entry are never evicted: a failed slice (`None`),
//! which must fail closed on every later read (#7677), and a section that a
//! prismatic slab shares, which `slab_cache` holds anyway (#3831).
//! #9979: the threads of one scan share the sections, each through its own view.
//! Provenance: our own bounded cache over `Rest`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use super::IndexedSlice;
use crate::geo2d::Region;

/// The edge budget of the sections that only this cache holds. The process
/// takes about 26 bytes for each edge (#7515, a 90 mm relief), so this is about
/// 10 GB. It is large on purpose: law (d) reads the planes again, so a budget
/// below the edges of a job slices the model again and again (#7515: 12
/// times the verify time on a 50 mm relief with a budget of 2 million).
/// The bound is for the job that would else use all the memory of the host.
pub(super) const DEFAULT_MAX_EDGES: usize = 400_000_000;

/// The part of the budget that one view may keep alive by itself (#9979): an
/// evicted section stays in memory until each view that has it lets it go.
const VIEW_SHARE: usize = 64;

/// Total number of polygon edges in `region`.
pub(super) fn region_edges(region: &Region) -> usize {
    region.loops().iter().map(|l| l.points().len()).sum()
}

/// The section at one plane; `None` is a slice that failed.
type Section = Option<Arc<IndexedSlice>>;

/// What all views share.
struct Shared {
    kept: Mutex<Kept>,
    max_edges: usize,
}

#[derive(Default)]
struct Kept {
    /// Each plane has one place, which the first thread that asks fills. Another
    /// thread that asks meanwhile waits for it and does not slice again.
    map: HashMap<u64, Arc<OnceLock<Section>>>,
    order: VecDeque<(u64, usize)>,
    edges: usize,
    evictions: usize,
}

/// One view of the sections (#9979). A thread has a view of its own: it reads a
/// section that it had before without a lock, and each section is in memory once.
pub(super) struct IslandCache {
    shared: Arc<Shared>,
    seen: RefCell<HashMap<u64, Section>>,
    /// The edges of the sections in `seen`, at most the budget / [`VIEW_SHARE`].
    seen_edges: Cell<usize>,
}

impl IslandCache {
    pub(super) fn new() -> Self {
        Self::with_budget(DEFAULT_MAX_EDGES)
    }

    pub(super) fn with_budget(max_edges: usize) -> Self {
        Self::view(Arc::new(Shared { kept: Mutex::new(Kept::default()), max_edges }))
    }

    fn view(shared: Arc<Shared>) -> Self {
        Self { shared, seen: RefCell::new(HashMap::new()), seen_edges: Cell::new(0) }
    }

    /// A view of the same sections for another thread.
    pub(super) fn fork(&self) -> Self {
        Self::view(Arc::clone(&self.shared))
    }

    /// `f` of the section for plane `key`, if this view has it. It copies no
    /// `Arc`: threads that count one section up and down wait for each other.
    pub(super) fn with_seen<R>(&self, key: u64, f: impl FnOnce(&Section) -> R) -> Option<R> {
        self.seen.borrow().get(&key).map(f)
    }

    /// The section for plane `key`: from this view, from another one, or from
    /// `make`, which also says that `slab_cache` holds the same section: it
    /// then costs nothing here, and to evict it would free nothing.
    pub(super) fn read(&self, key: u64, make: impl FnOnce() -> (Section, bool)) -> Section {
        if let Some(hit) = self.with_seen(key, Clone::clone) {
            return hit;
        }
        let place = Arc::clone(self.kept().map.entry(key).or_default());
        let mut made = None;
        let value = place
            .get_or_init(|| {
                let (value, shared) = make();
                made = Some(shared);
                value
            })
            .clone();
        let cost = value.as_ref().map_or(0, |s| region_edges(s.region()));
        if made == Some(false) && value.is_some() {
            self.count(key, cost);
        }
        self.see(key, &value, cost);
        value
    }

    /// Empty what all views share. This view keeps the sections that it read.
    pub(super) fn forget(&self) {
        *self.kept() = Kept::default();
    }

    /// Count a new section, and evict the oldest ones over the budget.
    fn count(&self, key: u64, cost: usize) {
        let mut kept = self.kept();
        while kept.edges.saturating_add(cost) > self.shared.max_edges
            && let Some((old_key, old_cost)) = kept.order.pop_front()
        {
            kept.map.remove(&old_key);
            kept.edges = kept.edges.saturating_sub(old_cost);
            kept.evictions = kept.evictions.saturating_add(1);
        }
        kept.order.push_back((key, cost));
        kept.edges = kept.edges.saturating_add(cost);
    }

    /// Keep `value` in this view, which starts again when it is full.
    fn see(&self, key: u64, value: &Section, cost: usize) {
        let most = self.shared.max_edges.min(DEFAULT_MAX_EDGES) / VIEW_SHARE;
        let mut seen = self.seen.borrow_mut();
        let mut edges = self.seen_edges.get().saturating_add(cost);
        if edges > most {
            seen.clear();
            edges = cost;
        }
        if edges <= most {
            seen.insert(key, value.clone());
            self.seen_edges.set(edges);
        } else {
            self.seen_edges.set(0);
        }
    }

    /// A thread that panicked leaves the counts as they are: they move the cost only.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.shared.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
impl super::Rest<'_, '_> {
    /// This rest with an island cache of `max_edges`, for the tests that
    /// compare the findings with and without evictions.
    pub(in crate::verify) fn with_island_budget(self, max_edges: usize) -> Self {
        Self { island_cache: IslandCache::with_budget(max_edges), ..self }
    }

    /// How many planes the island cache has now, for all threads (#9979).
    pub(in crate::verify) fn sections_kept(&self) -> usize {
        self.island_cache.kept().map.len()
    }

    /// How many sections the island cache evicted.
    pub(in crate::verify) fn island_evictions(&self) -> usize {
        self.island_cache.kept().evictions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::{Loop, Point2};

    fn square(s: f64) -> Arc<IndexedSlice> {
        let l = Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(s, 0.0),
            Point2::new(s, s),
            Point2::new(0.0, s),
        ])
        .expect("square");
        Arc::new(IndexedSlice::new(Region::new(vec![l]).expect("region")))
    }

    fn insert(cache: &IslandCache, key: u64, value: Section, shared: bool) {
        cache.read(key, || (value, shared));
    }

    fn get(cache: &IslandCache, key: u64) -> Option<Section> {
        cache.kept().map.get(&key).and_then(|place| place.get().cloned())
    }

    fn counts(cache: &IslandCache) -> (usize, usize) {
        let kept = cache.kept();
        (kept.edges, kept.evictions)
    }

    #[test]
    fn fifo_eviction_keeps_edges_within_budget_and_keeps_failed_tombstones() {
        let cache = IslandCache::with_budget(8); // fits 2 squares (4 edges each)
        insert(&cache, 99, None, false); // tombstone
        insert(&cache, 1, Some(square(10.0)), false);
        insert(&cache, 2, Some(square(20.0)), false);
        assert_eq!(counts(&cache), (8, 0));
        insert(&cache, 3, Some(square(30.0)), false);
        assert_eq!(counts(&cache), (8, 1));
        assert!(get(&cache, 1).is_none(), "oldest live slice evicted");
        assert!(get(&cache, 2).is_some() && get(&cache, 3).is_some());
        assert!(matches!(get(&cache, 99), Some(None)), "failed tombstone kept forever");
    }

    /// Many planes of a ramp hold the one section of their slab. They fill
    /// no budget, so they push out no plane that has its own section.
    #[test]
    fn a_section_that_a_slab_shares_costs_nothing_and_stays() {
        let cache = IslandCache::with_budget(8);
        insert(&cache, 1, Some(square(10.0)), false);
        let slab = square(20.0);
        for key in 100..200 {
            insert(&cache, key, Some(slab.clone()), true);
        }
        assert_eq!(counts(&cache), (4, 0));
        assert!(get(&cache, 1).is_some(), "the flat plane's own section stays");
        insert(&cache, 2, Some(square(30.0)), false);
        insert(&cache, 3, Some(square(40.0)), false);
        assert_eq!(counts(&cache), (8, 1));
        assert!(get(&cache, 1).is_none(), "only an own section is evicted");
        assert!((100..200).all(|key| get(&cache, key).is_some()), "no shared section is evicted");
    }

    /// #9979: four threads ask for the same planes. Each plane is sliced one
    /// time, and each thread reads that one section.
    #[test]
    fn views_on_many_threads_make_each_section_one_time() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let (first, made) = (IslandCache::with_budget(usize::MAX), AtomicUsize::new(0));
        let views: Vec<IslandCache> = (0..4).map(|_| first.fork()).collect();
        let read = |view: IslandCache| -> Vec<usize> {
            let plane = |key: u64| {
                view.read(key, || {
                    made.fetch_add(1, Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    (Some(square(key as f64 + 1.0)), false)
                })
            };
            (0..50).map(|key| plane(key).map_or(0, |s| Arc::as_ptr(&s) as usize)).collect()
        };
        let read = &read;
        let answers: Vec<Vec<usize>> = std::thread::scope(|s| {
            let threads: Vec<_> = views.into_iter().map(|v| s.spawn(move || read(v))).collect();
            threads.into_iter().map(|t| t.join().expect("a thread")).collect()
        });
        assert_eq!(made.load(Ordering::Relaxed), 50, "a plane was sliced again");
        assert!(answers.windows(2).all(|w| w[0] == w[1]), "the threads read different sections");
        assert_eq!(counts(&first), (200, 0));
    }

    /// #9979: the memory limit is that of the job, not of a thread, and it does
    /// not grow with the planes: a view keeps a fixed share of the budget alive.
    #[test]
    fn a_view_keeps_a_fixed_share_of_the_budget() {
        let cache = IslandCache::with_budget(64 * 40); // a view keeps 10 squares
        let view = cache.fork();
        for key in 0..5000u64 {
            insert(&view, key, Some(square(key as f64 + 1.0)), false);
            let seen: usize = view.seen.borrow().values().flatten().map(|s| region_edges(s.region())).sum();
            assert!(seen <= 40 && seen == view.seen_edges.get(), "{seen}");
            assert!(counts(&cache).0 <= 64 * 40);
        }
        assert!(cache.kept().map.len() <= 640 && view.with_seen(4999, |_| ()).is_some());
    }
}
