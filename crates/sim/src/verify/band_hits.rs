//! The readings of law (c) and (c3) that several threads write at the same time (#9979): each is the greatest of its samples, so atomic max and or (Herlihy & Shavit, "The Art of Multiprocessor Programming") give one answer for each order of the samples and each number of threads - our own layout.

use crate::verify::band_read::Slot;
use crate::verify::disc_index::Disc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

const STOCK: u8 = 1;
const PART: u8 = 2;
const ENCLOSED: u8 = 4;
const ENCLOSED_PART: u8 = 8;

/// One reading per move and band of the shank, then of the holder. It folds
/// each sample as [`crate::verify::band_read::prefer`] does: part outranks stock, stock
/// outranks an enclosure, and two enclosures keep the worse label and the larger
/// slack. The memory is that of the moves; no thread has a copy.
pub(in crate::verify) struct BandHits {
    shank: usize,
    bands: usize,
    marks: Vec<AtomicU8>,
    /// The bits of the greatest slack; NaN until an enclosure is read.
    slack: Vec<AtomicU64>,
}

impl BandHits {
    /// Open readings for `moves` moves, `bands` of the shank and of the holder.
    pub(in crate::verify) fn new(moves: usize, bands: [usize; 2]) -> Self {
        let n = bands[0] + bands[1];
        let len = moves.saturating_mul(n);
        Self {
            shank: bands[0],
            bands: n,
            marks: std::iter::repeat_with(|| AtomicU8::new(0)).take(len).collect(),
            slack: std::iter::repeat_with(|| AtomicU64::new(f64::NAN.to_bits())).take(len).collect(),
        }
    }

    fn place(&self, mov: usize, group: usize, slot: usize) -> usize {
        mov * self.bands + if group == 0 { slot } else { self.shank + slot }
    }

    /// Fold the reading of one sample.
    pub(in crate::verify) fn raise(&self, mov: usize, group: usize, slot: usize, read: Slot) {
        let k = self.place(mov, group, slot);
        let (Some(marks), Some(slack)) = (self.marks.get(k), self.slack.get(k)) else { return };
        let mark = match read {
            Slot::Open => return,
            Slot::Stock => STOCK,
            Slot::Part => PART,
            Slot::Enclosure { part, over_mm } => {
                let _ = slack.try_update(Relaxed, Relaxed, |was| {
                    let was = f64::from_bits(was);
                    let more = !over_mm.is_nan() && (was.is_nan() || was.total_cmp(&over_mm).is_lt());
                    more.then(|| over_mm.to_bits())
                });
                if part { ENCLOSED | ENCLOSED_PART } else { ENCLOSED }
            }
        };
        // Most samples say again what is known: a load does not take the memory
        // line from the other threads.
        if marks.load(Relaxed) & mark != mark {
            marks.fetch_or(mark, Relaxed);
        }
    }

    pub(in crate::verify) fn slot(&self, mov: usize, group: usize, slot: usize) -> Slot {
        let k = self.place(mov, group, slot);
        let marks = self.marks.get(k).map_or(0, |m| m.load(Relaxed));
        if marks & PART != 0 {
            Slot::Part
        } else if marks & STOCK != 0 {
            Slot::Stock
        } else if marks & ENCLOSED != 0 {
            let over_mm = self.slack.get(k).map_or(f64::NAN, |s| f64::from_bits(s.load(Relaxed)));
            Slot::Enclosure { part: marks & ENCLOSED_PART != 0, over_mm }
        } else {
            Slot::Open
        }
    }

    /// Whether `d`'s band, or a lower band of the same move and group, already
    /// reads the part: each later sample skips such a disc. A band over one that
    /// reads the part is not named ([`crate::verify::sample_close`]), so it does not
    /// matter which of its samples were read.
    pub(in crate::verify) fn settled(&self, d: &Disc) -> bool {
        (0..=d.slot).any(|s| self.slot(d.mov, d.group, s).is_part())
    }
}

/// One reading per move of the mid-turn sweep: open, stock or part.
pub(in crate::verify) struct SweepHits(Vec<AtomicU8>);

impl SweepHits {
    pub(in crate::verify) fn new(moves: usize) -> Self {
        Self(std::iter::repeat_with(|| AtomicU8::new(0)).take(moves).collect())
    }

    /// Fold one meeting of move `i`: part outranks stock.
    pub(in crate::verify) fn raise(&self, i: usize, part: bool) {
        if let Some(h) = self.0.get(i) {
            h.fetch_max(1 + u8::from(part), Relaxed);
        }
    }

    pub(in crate::verify) fn get(&self, i: usize) -> Option<bool> {
        match self.0.get(i).map_or(0, |h| h.load(Relaxed)) {
            0 => None,
            h => Some(h > 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::verify::band_read::prefer;
    use super::*;

    /// Each order of the samples gives the fold of `prefer`, on one thread and
    /// on two threads.
    #[test]
    fn a_reading_is_the_fold_of_its_samples_in_each_order() {
        let e = |part, over_mm| Slot::Enclosure { part, over_mm };
        let all = [Slot::Open, Slot::Stock, Slot::Part, e(false, 0.5), e(true, 0.25), e(false, 2.0)];
        let same = |a: Slot, b: Slot, what: &str| assert!(a == b, "{what}");
        for (i, &a) in all.iter().enumerate() {
            for (j, &b) in all.iter().enumerate() {
                for (k, &c) in all.iter().enumerate() {
                    let want = prefer(prefer(a, b), c);
                    let hits = BandHits::new(3, [2, 1]);
                    for read in [a, b, c] {
                        hits.raise(1, 1, 0, read);
                    }
                    same(hits.slot(1, 1, 0), want, &format!("{i} {j} {k}"));
                    let hits = BandHits::new(3, [2, 1]);
                    std::thread::scope(|s| {
                        s.spawn(|| hits.raise(1, 1, 0, c));
                        hits.raise(1, 1, 0, a);
                        hits.raise(1, 1, 0, b);
                    });
                    same(hits.slot(1, 1, 0), want, &format!("two threads {i} {j} {k}"));
                    for (m, g, s) in [(0, 0, 0), (0, 0, 1), (0, 1, 0), (1, 0, 0), (1, 0, 1), (2, 0, 0), (2, 1, 0)] {
                        same(hits.slot(m, g, s), Slot::Open, "a reading of another band moved");
                    }
                }
            }
        }
    }

    #[test]
    fn a_sweep_reads_part_over_stock_in_each_order() {
        for (reads, want) in [(vec![], None), (vec![false], Some(false)), (vec![true, false], Some(true)), (vec![false, true], Some(true))] {
            let hits = SweepHits::new(2);
            reads.iter().for_each(|&part| hits.raise(1, part));
            assert_eq!((hits.get(0), hits.get(1), hits.get(9)), (None, want, None));
        }
    }
}
