//! The scan of law (c) and (c3) over the cut planes, on one thread or on several (#9979) - rounds of a shared counter ("guided self-scheduling", Polychronopoulos & Kuck 1987, public literature) over the standard library's scoped threads; our own design.
//!
//! **Why each number of threads names the same findings.** The reading of a
//! band is the greatest of its samples ([`band_hits`]), and a sample's
//! answers are pure: the rest model does not change in the scan, and the one
//! choice that depended on the order (which plane gives the section of a
//! prismatic slab) is made before the scan ([`Rest::slice_slabs`]). A disc is
//! skipped only where its band, or one under it, reads the part, and nothing over
//! that band is named. The warnings are made after the scan, on one thread.
//!
//! **A section that can not be sliced** gives no finding of this law, but its
//! refusal names the first one that the scan met. **The invariant: any section
//! that fails, before or during the read on several threads, makes the read of
//! one thread the only answer.** The scan drops what it read, the sections too,
//! and one thread reads again as before #9979, with no slab made first
//! ([`Rest::forget_sections`]). It holds because the threads together ask each
//! plane that one thread asks, each by a section that fails if the plane fails
//! ([`Rest::fork`]), and each failure is noted (`Rest::note_failed`).
//!
//! **Memory.** The threads share the sections and the readings. A thread's own
//! part has a limit: a share of the section budget ([`Rest::fork`]) and the memo
//! of the sweep ([`MEMO_MOST`]).

#[path = "band_hits.rs"]
pub(in crate::verify) mod band_hits;
use band_hits::{BandHits, SweepHits};
use crate::verify::band_read::{self, Slot};
use crate::verify::disc_index::{Disc, DiscIndex};
use crate::verify::laws::boundary_samples;
use crate::verify::reach::ReachStats;
use crate::verify::rest::Rest;
use crate::verify::slice_index::IndexedSlice;
use crate::verify::sweep_batch::{ReachMemo, fold_sweep_samples};
use crate::verify::turn_cells::Cell;
use crate::verify::types::VerifyContext;
use crate::verify::upright::is_upright;
use crate::cl::Toolpath;
use crate::geo2d::Point2;
use crate::stop;

use std::panic::resume_unwind;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::thread;

/// The first planes are rounds of one plane, which one thread reads: a small job
/// starts no thread. Each later round has as many planes as were read before it,
/// up to [`ROUND_MOST`]. Between two rounds the settled discs leave the index.
const ALONE: usize = 32;
const ROUND_MOST: usize = 1024;

/// The columns that one thread keeps for the sweep before it starts again.
const MEMO_MOST: usize = if cfg!(test) { 1 << 7 } else { 1 << 16 };

/// The part of a path's area: outside the region, and in the deepest section.
pub(in crate::verify) struct PartArea {
    pub(in crate::verify) region: IndexedSlice,
    /// #9814: the region of an Engrave is a line of the stock, so what stands
    /// outside is stock too.
    pub(in crate::verify) edge_is_part: bool,
    pub(in crate::verify) deepest: Option<Arc<IndexedSlice>>,
}

impl PartArea {
    pub(in crate::verify) fn holds(&self, q: Point2) -> bool {
        self.edge_is_part && !self.region.contains(q) || self.deepest.as_ref().is_some_and(|s| s.contains(q))
    }
}

/// What the threads of one scan read, and the readings that they write.
pub(in crate::verify) struct PlaneScan<'s> {
    pub(in crate::verify) path: &'s Toolpath,
    pub(in crate::verify) cx: &'s VerifyContext<'s>,
    pub(in crate::verify) groups: &'s [Vec<(f64, f64, f64)>; 2],
    pub(in crate::verify) r: f64,
    pub(in crate::verify) kerf_tol: f64,
    pub(in crate::verify) grow: f64,
    pub(in crate::verify) part: &'s PartArea,
    pub(in crate::verify) turns: &'s [Option<Vec<Cell>>],
    pub(in crate::verify) hits: BandHits,
    pub(in crate::verify) sweeps: SweepHits,
}

/// One thread's own part of the scan.
struct Own {
    near: Vec<usize>,
    memo: ReachMemo,
    stats: ReachStats,
}

impl Own {
    fn new() -> Self {
        Self { near: Vec::new(), memo: ReachMemo::new(), stats: ReachStats::default() }
    }
}

/// The planes of one round, `next` up to `end`, for whichever thread is free.
struct Round<'r> {
    zs: &'r [(u64, usize)],
    next: AtomicUsize,
    /// A thread met a section that can not be sliced.
    failed: AtomicBool,
}

impl PlaneScan<'_> {
    /// Region and stock first, then each distinct cut plane on its own, with
    /// `threads` threads. When one of them meets a failed section, `rest` has a
    /// note of it at the end, and the readings are not complete.
    pub(in crate::verify) fn run(&self, rest: &Rest, discs: &mut DiscIndex, threads: usize, stats: &mut ReachStats) {
        let zs = planes(rest);
        let mut first = Own::new();
        let mut base = boundary_samples(self.cx.region);
        if let Some(s) = self.cx.stock {
            base.extend(boundary_samples(s));
        }
        let mut forks: Vec<(Rest, Own)> = Vec::new();
        self.read_samples(&base, rest, discs, &mut first);
        self.drop_settled(discs, stats);
        let mut from = 0usize;
        while from < zs.len() && !rest.law_failed() && !stop::cut_short() {
            let len = if from < ALONE { 1 } else { from.min(ROUND_MOST) };
            let end = from.saturating_add(len).min(zs.len());
            let round = Round { zs: zs.get(from..end).unwrap_or_default(), next: AtomicUsize::new(0), failed: AtomicBool::new(false) };
            let more = threads.min(end - from).saturating_sub(1);
            while forks.len() < more {
                forks.push((rest.fork(), Own::new()));
            }
            let index: &DiscIndex = discs;
            self.read_round(&round, index, (rest, &mut first), forks.get_mut(..more).unwrap_or_default());
            for (at, z) in forks.iter().filter_map(|(fork, _)| fork.failed_slice()) {
                rest.note_failed(at, z);
            }
            self.drop_settled(discs, stats);
            from = end;
        }
        crate::threads::note_scan(1 + forks.len());
        add(stats, &first.stats);
        for (fork, own) in &forks {
            rest.add_counts(fork);
            add(stats, &own.stats);
        }
    }

    /// Read one round on this thread and on one more for each of `forks`. The
    /// planes are given out one by one, so a thread that the system does not
    /// start costs time only.
    fn read_round(&self, round: &Round, discs: &DiscIndex, (rest, own): (&Rest, &mut Own), forks: &mut [(Rest, Own)]) {
        if forks.is_empty() {
            self.read_planes(round, discs, rest, own);
            return;
        }
        let flag = stop::flag();
        let cut = thread::scope(|s| {
            let threads: Vec<_> = forks
                .iter_mut()
                .map_while(|(rest, own)| {
                    let flag = flag.clone();
                    let read = move || {
                        let _stop = flag.map(stop::Scope::install);
                        self.read_planes(round, discs, rest, own);
                        stop::cut_short()
                    };
                    thread::Builder::new().name("shank scan".to_owned()).spawn_scoped(s, read).ok()
                })
                .collect();
            self.read_planes(round, discs, rest, own);
            threads.into_iter().fold(false, |cut, t| t.join().unwrap_or_else(|panic| resume_unwind(panic)) | cut)
        });
        if cut {
            stop::note_cut_short();
        }
    }

    /// Take planes of `round` until none is left, a stop or a failed section.
    fn read_planes(&self, round: &Round, discs: &DiscIndex, rest: &Rest, own: &mut Own) {
        let Some(facets) = self.cx.model else { return };
        while !rest.law_failed() && !round.failed.load(Relaxed) {
            let Some(&(key, at)) = round.zs.get(round.next.fetch_add(1, Relaxed)) else { return };
            // #7121: a stopped job ends here, one plane at most after its stop.
            if stop::requested() {
                return;
            }
            own.stats.slices += 1;
            let z = f64::from_bits(key);
            if !z.is_finite() {
                continue;
            }
            if let Some(s) = rest.reach_slice(facets, z, at) {
                self.read_samples(&boundary_samples(s.region()), rest, discs, own);
            }
        }
        if rest.law_failed() {
            round.failed.store(true, Relaxed);
        }
    }

    /// Read the samples of one grid: the bands, then the sweeps.
    fn read_samples(&self, raw: &[Point2], rest: &Rest, discs: &DiscIndex, own: &mut Own) {
        if raw.is_empty() {
            return;
        }
        own.stats.max_raw = own.stats.max_raw.max(raw.len());
        own.stats.raw_sum = own.stats.raw_sum.saturating_add(raw.len());
        // The same first-seen bit dedup as one `SampleGrid`: a repeat cannot move a max.
        let mut seen = std::collections::HashSet::with_capacity(raw.len());
        let samples: Vec<Point2> = raw.iter().copied().filter(|q| seen.insert((q.x.to_bits(), q.y.to_bits()))).collect();
        if rest.law_failed() {
            return;
        }
        for &q in &samples {
            self.read_bands(q, rest, discs, &mut own.near, &mut own.stats);
        }
        own.memo.keep_under(MEMO_MOST);
        fold_sweep_samples(
            self.turns,
            self.r,
            self.kerf_tol,
            &samples,
            &|q| rest.in_stock(q),
            &|q| rest.surface_steps(q),
            &|q| self.part.holds(q),
            &self.sweeps,
            &mut own.memo,
        );
        own.stats.max_memo = own.stats.max_memo.max(own.memo.len());
    }

    /// Each disc over `q` reads its column.
    fn read_bands(&self, q: Point2, rest: &Rest, index: &DiscIndex, near: &mut Vec<usize>, stats: &mut ReachStats) {
        // #7104: a bucket read is paid only by a sample some disc box holds.
        if index.reads_buckets(q) {
            // #9327: a sample outside the stock meets no material, whatever
            // discs lie over it. Most reads were of such samples.
            if !rest.in_stock(q) {
                return;
            }
            stats.bucket_reads += 1;
            #[cfg(test)]
            { stats.boxed_samples += usize::from(index.in_box(q)) }
        }
        stats.sample_tests += index.reach(q, near);
        // #7121: a narrow pocket stacks thousands of discs over one sample, and
        // the stock, the part and the cut history there are the same for them
        // all. So the sample's column is read once, at its first disc
        // (`Rest::surface_steps`, exact for every move index): `None` outside
        // the stock.
        let mut column = None;
        for d in near.iter().filter_map(|&k| index.disc(k)) {
            if self.hits.settled(d) {
                // Another thread can have settled it by a later plane. One thread
                // alone would then still read this sample, so ask the same planes.
                if rest.is_view() && d.partial.is_some() && rest.in_stock(q) {
                    rest.less_partial(q, f64::INFINITY, d.partial.as_ref().map(|c| &c[..]));
                }
                continue;
            }
            let Some((steps, part)) = column.get_or_insert_with(|| {
                stats.columns += 1;
                rest.in_stock(q).then(|| (rest.surface_steps(q), self.part.holds(q)))
            }) else {
                return; // no disc over q meets material
            };
            let surface = rest.less_partial(q, steps.before(d.upto), d.partial.as_ref().map(|c| &c[..]));
            self.hits.raise(d.mov, d.group, d.slot, self.read_one(d, q, surface, *part));
        }
    }

    /// The reading of one sample under one disc.
    fn read_one(&self, d: &Disc, q: Point2, surface: f64, part: bool) -> Slot {
        let axis = self.path.moves.get(d.mov).and_then(|m| m.axis).filter(|a| !is_upright(a));
        let band = self.groups.get(d.group).and_then(|g| g.get(d.slot)).copied();
        band_read::on_sample(Slot::Open, axis, band, self.grow, q.x - d.tip.x, q.y - d.tip.y, d.h0, surface, part)
    }

    /// #7104: a disc whose band, or a lower band of its move, reads the part
    /// already is skipped by every later sample (part sticks). Such discs leave
    /// the index in bulk, the rest in their order.
    fn drop_settled(&self, discs: &mut DiscIndex, stats: &mut ReachStats) {
        let dead = discs.discs().iter().filter(|d| self.hits.settled(d)).count();
        if dead > 0 && dead * 4 >= discs.discs().len() {
            discs.retain(|d| !self.hits.settled(d));
            stats.discs_dropped += dead;
        }
    }
}

/// Each distinct cut plane by its bits, with the first move that cuts there. A
/// path with no model has no planes to read.
pub(in crate::verify) fn planes(rest: &Rest) -> Vec<(u64, usize)> {
    if rest.cx().model.is_none() {
        return Vec::new();
    }
    let mut zs: Vec<(u64, usize)> = rest.cut().iter().map(|c| (c.2.to_bits(), c.3)).collect();
    zs.sort_unstable();
    zs.dedup_by_key(|p| p.0);
    zs
}

fn add(sum: &mut ReachStats, more: &ReachStats) {
    sum.slices += more.slices;
    sum.sample_tests += more.sample_tests;
    sum.bucket_reads += more.bucket_reads;
    sum.boxed_samples += more.boxed_samples;
    sum.max_raw = sum.max_raw.max(more.max_raw);
    sum.max_memo = sum.max_memo.max(more.max_memo);
    sum.raw_sum = sum.raw_sum.saturating_add(more.raw_sum);
    sum.columns += more.columns;
}
