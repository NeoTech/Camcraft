//! The probe of the stock check (#2586): what one move meets in the stock
//! before it is cut. A rapid is read with the full disc, the shank and holder
//! bands over the flute with theirs, and a feed under a stopped spindle by
//! `stopped`.
//! Provenance: as `stock`; the band stack over the flute is the holder law
//! of the `verify` module.

use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::Stock;

use super::cutter::point_in_material;
use super::posed::Column;
use super::stock::disc_in_material;
use super::stopped::Cut;

/// Stock-distance reads allowed in one pass over a move, across both probes.
const MAX_DISC_READS: usize = 2_000_000;

/// What a move is read for.
#[derive(Clone, Copy)]
pub(super) enum ProbeMode {
    /// `point`: the cone of a drill that leaves straight up; else the full disc is read.
    Rapid { point: Option<f64> },
    /// A feed, plunge or arc watched for a stopped spindle (#7966), with the radius of the
    /// flat bottom of the tool (0 for a ball end).
    WatchedFeed { core: f64 },
    Other,
}

/// What one move meets in a stock: the first point of a rapid in
/// material, and the first band over the flute in material.
pub(super) struct Probe {
    pub rapid: Option<Point3>,
    pub band: Option<(&'static str, Point3)>,
    /// What a feed, plunge or arc does to the stock while the spindle is stopped (`stopped`).
    pub cut: Cut,
    pub exhausted: bool,
}

impl Probe {
    pub fn any(&self) -> bool {
        self.rapid.is_some() || self.band.is_some() || self.cut != Cut::Clear
    }

    /// `column` is `None` for the upright probe (an upright move on a stock that only upright
    /// moves have cut), else the column along the move's tool axis (#5120).
    pub fn run(
        st: &Stock, pts: &[Point3], mode: ProbeMode, r: f64, stack: Option<&[(&'static str, f64, f64)]>, z: [f64; 2],
        column: Option<Column>,
    ) -> Self {
        let cell = st.cell();
        let thr = cell.max(0.01);
        // The lowest plane that can show more than `thr` of material over
        // the stock bottom (the caller keeps the slab thicker than 2 thr).
        let floor = z[0] + (1.25 * thr).min(0.5 * (z[1] - z[0]));
        let mut reads = MAX_DISC_READS;
        // The body column from `off` to `top` over the tip `p`. Upright on a
        // stock that only upright moves have cut: the spanning flank of the
        // field cut removes material from above only, so the column meets
        // material where its lowest readable plane in the stock does. A
        // tip under the stock bottom does not hide the body above it.
        let mut in_material = |p: Point3, off: f64, radius: f64, top: f64, point: Option<f64>| {
            if let Some(c) = &column {
                return c.in_material(st, p, (off, top), (radius - cell).max(0.0), thr, &mut reads);
            }
            if let Some(cot) = point {
                return point_in_material(st, p, ((radius - cell).max(0.0), cot), top, z, floor, thr, &mut reads);
            }
            let (p, top) = (if off == 0.0 { p } else { Point3::new(p.x, p.y, p.z + off) }, p.z + top);
            if p.z > z[1] || top <= z[0] {
                return Ok(false);
            }
            let at = Point3::new(p.x, p.y, p.z.max(floor.min(top)));
            disc_in_material(st, at, (radius - cell).max(0.0), thr, &mut reads)
        };
        // The flute ends at the first band; with no stack it reaches up.
        let flute_top = stack.and_then(|s| s.first()).map_or(f64::INFINITY, |b| b.2);
        let mut hit = Self { rapid: None, band: None, cut: Cut::Clear, exhausted: false };
        let mut judge = || {
            if let ProbeMode::Rapid { point } = mode {
                for &p in pts {
                    if in_material(p, 0.0, r, flute_top, point)? {
                        hit.rapid = Some(p);
                        break;
                    }
                }
            } else if let ProbeMode::WatchedFeed { core } = mode {
                // Not the rapid's tolerance (one cell in from the rim, one cell deep): a thin
                // cut is a cut. The watched read has its own budget of the same size.
                let mut watch_reads = MAX_DISC_READS;
                hit.cut = super::stopped::judge(st, pts, r, core, flute_top, z, column.as_ref(), &mut watch_reads)?;
            }
            if let Some(stack) = stack {
                'points: for &p in pts {
                    for (i, &(name, radius, off)) in stack.iter().enumerate() {
                        let top = stack.get(i + 1).map_or(f64::INFINITY, |b| b.2);
                        if in_material(p, off, radius, top, None)? {
                            hit.band = Some((name, p));
                            break 'points;
                        }
                    }
                }
            }
            Ok::<(), ()>(())
        };
        hit.exhausted = judge().is_err();
        hit
    }
}
