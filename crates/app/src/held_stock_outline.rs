//! How far the held stock comes toward a jaw, along it (#9743): the convex outline that a
//! flat jaw can touch, and from where to where it touches.
//!
//! - **Its own surface** gives the corners of its facets. **A cut stock with exact sides**
//!   is read line by line, and closer round its summits: the columns only say where to look.
//!   A round of 3 mm has 0.5 mm of contact, which can lie between two columns.
//! - **A stock that is known to a grid cell** gives its columns. The contact of the seat
//!   check is a cell deeper for it ([`Held::tol`]), so it is the widest that it can have.
//!
//! Provenance: plain bisection over the exact ray reads of the body, as in
//! `held_stock_faces`; the hull of points in order along one axis is the monotone
//! chain of Andrew (1979).

use super::{Held, Plan, Range, faces, uncut_faces};

/// Two faces nearer than this are one, mm.
const SAME: f64 = 1e-4;

/// The convex outline of the stock at one jaw, seen from above.
pub(crate) struct Outline {
    /// (along the jaw, how far out), in order.
    hull: Vec<(f64, f64)>,
    /// How far out it comes.
    pub(crate) top: f64,
}

/// One jaw: its frame, the side of it (+1 for the jaw toward +y, else -1), and the face.
#[derive(Clone, Copy)]
pub(crate) struct Jaw<'a> {
    pub held: &'a Held,
    pub plan: &'a Plan,
    pub side: f64,
    pub z: Range,
    pub wide: Range,
}

impl Jaw<'_> {
    /// The outline there, good down to `deep` under its top for each mm of the width of
    /// the stock. `None` when the stock does not come there.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub(crate) fn outline(&self, deep: f64) -> Result<Option<Outline>, String> {
        if let Some(w) = &self.held.kept.whole {
            let mut all = Vec::new();
            uncut_faces::corners(w, self.plan, self.z, self.wide, |a, c| {
                all.push((a, c * self.side));
                if all.len() == 4096 {
                    all = hull(std::mem::take(&mut all));
                }
            });
            return Ok(Outline::of(all));
        }
        let (cell, centres) = (self.held.cell(), self.centres());
        if !self.held.exact() {
            return Ok(Outline::of(centres));
        }
        let Some(ends) = self.ends(&centres) else { return Ok(None) };
        let (low, top) = centres.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, c| (o.0.min(c.1), o.1.max(c.1)));
        let floor = top - deep * (top - low) - 2.0 * cell;
        let count = ((ends.1 - ends.0) / cell).ceil().max(2.0) as usize;
        let mut lines = Vec::new();
        for k in 0..=count {
            let a = ends.0 + (ends.1 - ends.0) * k as f64 / count as f64;
            lines.push((a, self.line(&centres, a, floor)?));
        }
        self.sharpen(&mut lines, &centres, floor)?;
        lines.retain(|l| l.1 > floor);
        Ok(Outline::of(lines))
    }

    /// The columns of the stock at the jaw: (along, how far out), in order.
    fn centres(&self) -> Vec<(f64, f64)> {
        let mut centres = Vec::new();
        self.held.over(self.plan, (self.wide, super::ALL), |x, y, spans| {
            if faces::stands(spans, self.z) {
                let (a, c) = self.plan.local(x, y);
                centres.push((a, c * self.side));
            }
        });
        centres.sort_by(|p, q| p.0.total_cmp(&q.0));
        centres
    }

    /// Where the stock can end along the jaw: less than a cell past its last column.
    fn ends(&self, centres: &[(f64, f64)]) -> Option<Range> {
        let cell = self.held.cell();
        Some(((centres.first()?.0 - cell).max(self.wide.0), (centres.last()?.0 + cell).min(self.wide.1)))
    }

    /// Does the exact stock stand at `out` on the line `a`?
    fn solid(&self, a: f64, out: f64) -> Result<bool, String> {
        let (x, y) = self.plan.world(a, out * self.side);
        Ok(faces::stands(&self.held.spans_at(x, y)?, self.z))
    }

    /// The outermost column next to the line `a`.
    fn near(&self, centres: &[(f64, f64)], a: f64) -> f64 {
        let reach = faces::REACH * self.held.cell();
        let from = centres.partition_point(|c| c.0 < a - reach);
        centres[from..].iter().take_while(|c| c.0 <= a + reach).map(|c| c.1).fold(f64::NEG_INFINITY, f64::max)
    }

    /// How far out the exact stock comes on the line `a`; not looked for under `floor`.
    fn line(&self, centres: &[(f64, f64)], a: f64, floor: f64) -> Result<f64, String> {
        let cell = self.held.cell();
        let far = self.near(centres, a);
        let (step, mut no) = (0.25 * cell, far + faces::REACH * cell);
        let mut yes = no - step;
        while yes > floor && !self.solid(a, yes)? {
            (no, yes) = (yes, yes - step);
        }
        if yes <= floor {
            return Ok(f64::NEG_INFINITY);
        }
        while no - yes > 0.1 * SAME {
            let mid = 0.5 * (no + yes);
            if self.solid(a, mid)? { yes = mid } else { no = mid }
        }
        Ok(yes)
    }

    /// Look for the summits between the lines.
    fn sharpen(&self, lines: &mut Vec<(f64, f64)>, centres: &[(f64, f64)], floor: f64) -> Result<(), String> {
        let cell = self.held.cell();
        let top = lines.iter().map(|l| l.1).fold(f64::NEG_INFINITY, f64::max);
        let mut more = Vec::new();
        for (k, &(at, h)) in lines.iter().enumerate() {
            let [before, after] = [k.checked_sub(1), Some(k + 1)].map(|k| k.and_then(|k| lines.get(k)).map_or(h, |l| l.1));
            if h + 2.0 * cell < top || before.max(after) > h + SAME || before.min(after) >= h - SAME {
                continue;
            }
            let (mut best, mut step) = ((at, h), 0.5 * cell);
            for _ in 0..9 {
                for a in [best.0 - step, best.0 + step] {
                    if a > self.wide.0 && a < self.wide.1 {
                        let line = (a, self.line(centres, a, floor)?);
                        more.push(line);
                        best = if line.1 > best.1 { line } else { best };
                    }
                }
                step *= 0.5;
            }
        }
        lines.extend(more);
        Ok(())
    }

    /// From where to where the stock comes to `limit`, looked for on the lines of the grid
    /// only: one read a line. For the exact stock that was cut.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub(crate) fn lines_at(&self, limit: f64) -> Result<Option<Range>, String> {
        let (cell, centres) = (self.held.cell(), self.centres());
        let Some(ends) = self.ends(&centres) else { return Ok(None) };
        let count = ((ends.1 - ends.0) / cell).ceil() as usize;
        let find = |from: f64, way: f64| -> Result<Option<f64>, String> {
            for k in 0..=count {
                let a = from + way * cell * k as f64;
                // A piece that was cut free can stand past the end of this one.
                if self.near(&centres, a) + faces::REACH * cell >= limit && self.solid(a, limit)? {
                    return Ok(Some(a));
                }
            }
            Ok(None)
        };
        let Some(low) = find(ends.0, 1.0)? else { return Ok(None) };
        Ok(find(ends.1, -1.0)?.map(|high| (low, high)))
    }

    /// How far out the stock comes on each of the lines `at`; `None` where it is not.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub(crate) fn reads(&self, at: impl Iterator<Item = f64>) -> Result<Vec<Option<f64>>, String> {
        if self.held.kept.whole.is_none() && self.held.exact() {
            let centres = self.centres();
            let floor = centres.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
            return at.map(|a| Ok(Some(self.line(&centres, a, floor)?).filter(|out| out.is_finite()))).collect();
        }
        let out = |on: Range| if self.side < 0.0 { -on.0 } else { on.1 };
        at.map(|a| Ok(self.held.faces(self.plan, self.z, (a, a))?.map(out))).collect()
    }
}

impl Outline {
    fn of(points: Vec<(f64, f64)>) -> Option<Self> {
        let hull = hull(points);
        let top = hull.iter().map(|p| p.1).reduce(f64::max)?;
        Some(Self { hull, top })
    }

    /// From where to where along the jaw it comes to `under` its top.
    pub(crate) fn along(&self, under: f64) -> Range {
        let limit = self.top - under;
        let cross = |p: &(f64, f64), q: &(f64, f64)| p.0 + (q.0 - p.0) * (limit - p.1) / (q.1 - p.1);
        let end = |k: Option<usize>, next: Option<usize>| match (k, next.and_then(|n| self.hull.get(n))) {
            (Some(k), Some(out)) => cross(out, &self.hull[k]),
            (Some(k), None) => self.hull[k].0,
            (None, _) => 0.0,
        };
        let on = |p: &(f64, f64)| p.1 >= limit;
        let (first, last) = (self.hull.iter().position(on), self.hull.iter().rposition(on));
        (end(first, first.and_then(|k| k.checked_sub(1))), end(last, last.map(|k| k + 1)))
    }

    /// The turns that lay one of its sides flat on the jaw, in radians toward its low end.
    pub(crate) fn turns(&self) -> impl Iterator<Item = f64> + '_ {
        self.hull.windows(2).map(|s| (s[0].1 - s[1].1).atan2(s[1].0 - s[0].0))
    }

    /// From where to where it touches the jaw after a turn by `t`, as in [`Outline::turns`].
    pub(crate) fn turned(&self, t: f64) -> Range {
        let (sin, cos) = t.sin_cos();
        let hull: Vec<_> = self.hull.iter().map(|&(a, out)| (a * cos - out * sin, out * cos + a * sin)).collect();
        let top = hull.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        Self { hull, top }.along(SAME)
    }

    /// The straight side that goes down from its top toward `way` (+1 or -1): its two ends.
    pub(crate) fn side(&self, way: f64) -> Option<[(f64, f64); 2]> {
        let on = |p: &(f64, f64)| p.1 >= self.top - SAME;
        let down: Vec<(f64, f64)> = if way > 0.0 {
            self.hull[self.hull.iter().rposition(on)?..].to_vec()
        } else {
            self.hull[..=self.hull.iter().position(on)?].iter().rev().copied().collect()
        };
        // The corners of the facets of one plane are on its line only as far as they round.
        let straight = |k: &usize| {
            let (p, q) = (down[0], down[*k]);
            down[1..*k].iter().all(|m| m.1 - p.1 - (q.1 - p.1) * (m.0 - p.0) / (q.0 - p.0) <= SAME)
        };
        Some([down[0], down[(1..down.len()).take_while(straight).last()?]])
    }
}

/// The upper convex hull of `points`, in order along the first number.
fn hull(mut points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    points.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for p in points {
        while let [.., a, b] = out[..] {
            if (b.0 - a.0) * (p.1 - a.1) < (b.1 - a.1) * (p.0 - a.0) {
                break;
            }
            out.pop();
        }
        out.push(p);
    }
    if let [a, b, ..] = out[..] && a.0 == b.0 {
        out.remove(0);
    }
    out
}
