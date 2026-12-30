//! Law (c), one cut plane of samples at a time (#5625) - the same uniform-grid range search as `sample_grid` (de Berg et al., "Computational Geometry"), inverted onto the path's discs so that plane can be dropped.

#[path = "plane_scan.rs"]
pub(super) mod plane_scan;
use plane_scan::band_hits::{BandHits, SweepHits};
use plane_scan::{PartArea, PlaneScan, planes};
use super::disc_index::{Disc, DiscIndex};
use super::reach::ReachStats;
use super::reach_points::{reach_cut, reach_points, reach_step};
use super::rest::Rest;
use super::slice_index::IndexedSlice;
use super::types::{Mode, VerifyContext, Warning};
use super::upright::is_upright;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;

/// One band's upright or leaning column, after the skip the law names.
pub(super) struct Column {
    pub(super) offx: f64,
    pub(super) offy: f64,
    pub(super) r_band: f64,
    pub(super) lo: f64,
    pub(super) dip: f64,
}

/// Index every plane's own boundary samples, one plane at a time, and
/// report the same shank and sweep warnings as one pooled grid.
///
/// The verdict of a band is a max over samples (part outranks stock
/// outranks clean). A sample's plane is not an input. Order and a
/// repeated sample cannot move the max, so a grid that holds one plane
/// and is dropped before the next plane convicts exactly the moves the
/// single grid convicted. The sweep (c3) reads the same batches. Its
/// stock filter waits until every plane has reported, because a move
/// is skipped only when law (c) has already named the part.
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    rest: &Rest,
    chord_tol: f64,
    acquit_ceiling: Option<f64>,
    warns: &mut Vec<Warning>,
    stats: &mut ReachStats,
) {
    let r = cx.tool.radius;
    let (kerf_tol, grow) = (cx.tightened(cx.gouge_tol), cx.band_growth());
    let (deepest_move, z_deepest) = path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind != MoveKind::Rapid)
        .fold((0usize, f64::INFINITY), |(bi, bz), (i, m)| {
            let z = m.from.z.min(m.to.z);
            if z < bz { (i, z) } else { (bi, bz) }
        });
    let judged = super::Cutter::judged(cx.tool, cx.cutter);
    let groups = [judged.shank_bands(), judged.holder_bands()];
    let bands: Vec<(f64, f64, f64)> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let radii = bands.iter().filter(|b| b.1 > 0.0 && b.2 > 0.0).map(|b| b.1);
    let (narrow, wide) = radii.fold((f64::INFINITY, 0.0f64), |(n, w), b| (n.min(b), w.max(b)));
    // The width moves the cost only, never a verdict (the same cell the
    // single grid used).
    let cell = (narrow / 2.0).max(wide / 8.0) + grow + 1e-9;
    let step = reach_step(r, &bands, chord_tol);
    let deepest = cx.model.filter(|_| z_deepest.is_finite()).and_then(|f| rest.island_slice(f, z_deepest, deepest_move));
    if rest.law_failed() {
        return;
    }
    // #7121: each walked column asks the part test once. Both regions answer
    // through the exact edge index (`IndexedSlice::contains` is
    // `Region::contains`, bit for bit): a query reads the edges near its Y.
    let part = PartArea { region: IndexedSlice::new(cx.region.clone()), edge_is_part: cx.mode != Mode::Engrave, deepest };
    let points: Vec<_> = path
        .moves
        .iter()
        .map(|m| {
            if m.kind == MoveKind::Rapid {
                Vec::new()
            } else {
                reach_points(m, chord_tol, step)
            }
        })
        .collect();
    let mut turns = super::sweep_batch::prepare_turns(path, &bands, r, grow, chord_tol);
    if turns.iter().all(Option::is_none) {
        turns.clear(); // no move turns: no plane walks the list
    }
    // One scan of all planes (`plane_scan`).
    let scan = |rest: &Rest, threads: usize| {
        let (hits, sweeps) = (BandHits::new(path.moves.len(), [groups[0].len(), groups[1].len()]), SweepHits::new(path.moves.len()));
        let scan = PlaneScan { path, cx, groups: &groups, r, kerf_tol, grow, part: &part, turns: &turns, hits, sweeps };
        let mut discs = DiscIndex::new(build_discs(path, &points, &groups, r, kerf_tol, grow, cx.stock_top_z), cell);
        let mut read = ReachStats::default();
        scan.run(rest, &mut discs, threads, &mut read);
        (scan, read)
    };
    // It reads through a view of `rest`. When the view met a failed section, its
    // sections go, and one thread reads again with what `rest` itself knows.
    let view = rest.fork();
    if let Some(facets) = cx.model {
        view.slice_slabs(facets, &planes(&view));
    }
    let mut done = scan(&view, crate::threads::current());
    if let Some((at, z)) = view.failed_slice() {
        rest.forget_sections();
        done = scan(rest, 1);
        // Whatever that read says, the job has a section that nobody can read.
        rest.note_failed(at, z);
    } else {
        rest.join(&view);
    }
    let (scan, read) = done;
    // #7121: a scan that a stop cut short names no finding. Its caller
    // refuses the whole job (`crate::stop::cut_short`).
    if crate::stop::cut_short() || rest.law_failed() {
        return;
    }
    *stats = read;
    let mut shanked = Vec::new();
    let mut shanked_part = Vec::new();
    super::sample_close::close_moves(
        path,
        cx,
        rest,
        &groups,
        r,
        kerf_tol,
        grow,
        acquit_ceiling,
        &points,
        &scan.hits,
        warns,
        &mut shanked,
        &mut shanked_part,
    );
    let columns = super::hidden_span::Columns::new(None);
    warns.extend(super::sweep_batch::finish_sweep_hits(
        path,
        &bands,
        r,
        (kerf_tol, grow),
        chord_tol,
        &shanked,
        &shanked_part,
        &scan.sweeps,
        &|q: Point2| rest.in_stock(q),
        &|q: Point2| rest.surface_steps(q),
        &|q: Point2| part.holds(q),
        &|bx, h, probes, heights, upto| {
            rest.hidden_in_cover(bx, h, probes, heights, upto, &columns)
        },
    ));
}

pub(super) fn band_column(
    lean: Option<[f64; 3]>,
    above: f64,
    band_r: f64,
    band_len: f64,
    tool_r: f64,
) -> Option<Column> {
    if band_len <= 0.0 || band_r <= 0.0 || (lean.is_none() && band_r <= tool_r) {
        return None;
    }
    let (offx, offy, r_band, lo, dip) = match lean {
        None => (0.0, 0.0, band_r, above, 0.0),
        Some(a) => {
            let col = super::tilt_band::lean(&a, above, band_r, band_len);
            (col.off.0, col.off.1, col.r, col.lo, col.dip)
        }
    };
    Some(Column {
        offx,
        offy,
        r_band,
        lo,
        dip,
    })
}

fn build_discs(
    path: &Toolpath,
    points: &[Vec<(Point2, f64)>],
    groups: &[Vec<(f64, f64, f64)>; 2],
    r: f64,
    kerf_tol: f64,
    grow: f64,
    stock_top: f64,
) -> Vec<Disc> {
    let mut discs = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let lean = m.axis.filter(|a| !is_upright(a));
        let kerf2 = (r + kerf_tol) * (r + kerf_tol);
        for (g, group) in groups.iter().enumerate() {
            for (slot, &(above, band_r, band_len)) in group.iter().enumerate() {
                let Some(col) = band_column(lean, above, band_r, band_len, r) else {
                    continue;
                };
                let rad = (col.r_band + grow + 1e-9).abs();
                let r2 = rad * rad;
                for &(p, z) in &points[i] {
                    let h0 = z + col.lo - col.dip;
                    if h0 >= stock_top {
                        continue;
                    }
                    let (upto, partial) = reach_cut(m, i, p, z);
                    discs.push(Disc {
                        pc: Point2::new(p.x + col.offx, p.y + col.offy),
                        rad,
                        r2,
                        tip: Point2::new(p.x, p.y),
                        kerf2,
                        h0,
                        mov: i,
                        group: g,
                        slot,
                        upto,
                        partial,
                    });
                }
            }
        }
    }
    discs
}
