//! #9979: a section that can not be sliced refuses the path, and names the same plane, with each number of threads - our own fixtures.
//!
//! Gate map (#9979): covers camcraft_sim::verify (engine, sample_batch, plane_scan, rest, rest_fork, island_cache).

use super::super::engine::verify;
use super::*;

const THREADS: [usize; 4] = [1, 2, 3, 8];

fn boxed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Vec<Triangle> {
    cube(Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2)).facets.to_vec()
}

/// A boss (X and Y 40..60) from `z0` to `z1`. Its wall at Y 40 has a slit, `low`
/// wide at the bottom and closed at the top. The slicer welds the narrow end, so
/// the low planes can not be sliced and the others can.
fn slit_boss(z0: f64, z1: f64, low: f64) -> Vec<Triangle> {
    let mut f = boxed((40.0, 40.0, z0), (60.0, 60.0, z1));
    f.retain(|t| ![t.a, t.b, t.c].iter().all(|p| p.y == 40.0));
    let p = |x: f64, z: f64| Point3::new(x, 40.0, z);
    f.push(Triangle::new(p(40.0, z0), p(60.0 - low, z0), p(40.0, z1)));
    f.push(Triangle::new(p(60.0, z0), p(60.0, z1), p(40.0, z1)));
    f
}

fn fails(model: &[Triangle], z: f64) -> bool {
    crate::geometry::slice::material_above_of(model, &[], z).is_err()
}

/// The refusal of the whole verifier with `threads` threads.
fn refusal(model: &[Triangle], moves: &[Move], tool: &ToolGeom, top: f64, threads: usize) -> Option<(usize, f64)> {
    let region = square(0.0, 0.0, 100.0, 100.0);
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        model: Some(model),
        tool,
        mode: Mode::Envelope,
        stock_top_z: top,
        clearance_z: top + 10.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    };
    let path = Toolpath { moves: moves.to_vec(), ..Toolpath::default() };
    let _threads = crate::threads::Scope::install(threads);
    verify(&path, &cx).iter().find_map(|w| match w {
        Warning::SectionUnjudged { at, z_mm } => Some((*at, *z_mm)),
        _ => None,
    })
}

/// Cuts at Z 19 over the whole plate, then a short ramp near its corner to each of
/// `zs`. With the tool of [`long`] no band meets anything, so no disc is settled
/// and each sample under the shank reads its column.
fn after_a_clear_cut(zs: impl Iterator<Item = f64>) -> Vec<Move> {
    let row = |k: usize| if k.is_multiple_of(4) || k % 4 == 3 { 0.0 } else { 100.0 };
    let mut points: Vec<Point3> = (0..42).map(|k| Point3::new(row(k), 5.0 * (k / 2) as f64, 19.0)).collect();
    points.extend(zs.enumerate().map(|(k, z)| Point3::new(95.0 + 0.01 * k as f64, 95.0, z)));
    points.windows(2).map(|w| Move::new(MoveKind::Feed, w[0], w[1], Some(500.0))).collect()
}

fn long() -> ToolGeom {
    ToolGeom { flute_len: 25.0, shank_radius: 120.0, shank_len: 60.0, holder_radius: 130.0, ..tool() }
}

/// 195 cut planes, of which one can not be sliced: the lowest one of the slab of
/// the boss. The first 32 planes are under that slab, and no column asks for it.
#[test]
fn the_lowest_plane_of_a_slab_that_fails_is_refused_with_each_number_of_threads() {
    let mut model = boxed((0.0, 0.0, -2.0), (100.0, 100.0, 2.0));
    model.extend(boxed((30.0, 30.0, 2.0), (70.0, 70.0, 3.0)));
    model.extend(slit_boss(3.0, 4.0, 3e-6));
    let up = |a: f64, b: f64, n: usize| (0..n).map(move |k| a + (b - a) * k as f64 / n as f64);
    let zs: Vec<f64> = up(-1.0, 1.95, 60).chain(up(2.05, 2.95, 30)).chain([3.02]).chain(up(3.7, 3.95, 24)).chain(up(4.1, 18.0, 20)).collect();
    assert_eq!(zs.iter().filter(|&&z| fails(&model, z)).copied().collect::<Vec<_>>(), [3.02]);
    let moves = after_a_clear_cut(zs.into_iter());
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..20 {
        for threads in THREADS {
            *seen.entry((threads, format!("{:?}", refusal(&model, &moves, &long(), 60.0, threads)))).or_insert(0) += 1;
        }
    }
    let good = THREADS.map(|threads| ((threads, format!("{:?}", Some((131, 3.02)))), 20));
    assert_eq!(seen, good.into_iter().collect());
}

/// Each cut plane can be sliced. One ramp goes up through planes of the slab that
/// can not, and a view meets them. The read of one thread is then the answer: for
/// it the section of the slab stands for them, so nothing is refused.
#[test]
fn a_ramp_through_failing_planes_is_not_refused_when_one_thread_reads_it() {
    let mut model = boxed((0.0, 0.0, -2.0), (100.0, 100.0, 2.0));
    model.extend(slit_boss(2.0, 4.0, 3e-6));
    let over = (0..80).map(|k| 4.1 + 0.1 * k as f64);
    let mut moves = after_a_clear_cut([3.7, 3.72, 3.75].into_iter().chain(over));
    let at = |x: f64, z: f64| Point3::new(x, 1.0, z);
    moves.push(Move::new(MoveKind::Feed, at(1.0, 19.0), at(1.0, 1.0), Some(500.0)));
    let mut ramp = moves.clone();
    ramp.push(Move::new(MoveKind::Feed, at(1.0, 1.0), at(30.0, 3.8), Some(500.0)));
    assert!(ramp.iter().all(|m| !fails(&model, m.from.z) && !fails(&model, m.to.z)) && fails(&model, 2.1));
    for threads in THREADS {
        assert_eq!(refusal(&model, &moves, &long(), 60.0, threads), None, "{threads} threads");
        assert_eq!(crate::threads::last_scan(), threads, "no ramp: one read");
        assert_eq!(refusal(&model, &ramp, &long(), 60.0, threads), None, "{threads} threads, the ramp");
        assert_eq!(crate::threads::last_scan(), 1, "the ramp: one thread reads again");
    }
}

/// The plate and the boss with the slit, and a rest model of `moves` over them.
fn on_the_slit(moves: Vec<Move>, read: impl FnOnce(&Rest, &VerifyContext, &Toolpath)) {
    let mut model = boxed((0.0, 0.0, -2.0), (100.0, 100.0, 2.0));
    model.extend(slit_boss(2.0, 4.0, 3e-6));
    assert!(fails(&model, 2.1) && !fails(&model, 3.7) && !fails(&model, 3.8));
    let (region, tool) = (square(0.0, 0.0, 100.0, 100.0), long());
    let cx = VerifyContext { region: &region, stock: Some(&region), model: Some(&model), tool: &tool, mode: Mode::Envelope, stock_top_z: 60.0, ..Default::default() };
    let path = Toolpath { moves, ..Toolpath::default() };
    read(&Rest::new(&path, &cx, 0.01, &[]), &cx, &path);
}

/// Each view knows by itself that a section is the one of a slab, also when
/// another view made it. So the read of a cut plane is exact in each of them.
#[test]
fn a_view_does_not_take_the_slab_section_of_another_one_as_exact() {
    on_the_slit(after_a_clear_cut([2.1, 3.7, 3.8].into_iter()), |rest, cx, _| {
        let f = cx.model.expect("a model");
        let (a, b) = (rest.fork(), rest.fork());
        assert!(a.island_slice(f, 3.7, 0).is_some() && a.island_slice(f, 2.1, 1).is_some());
        assert!(a.failed_slice().is_none(), "the section of the slab stands for Z 2.1 in a column");
        assert!(b.reach_slice(f, 2.1, 1).is_none());
        assert_eq!(b.failed_slice(), Some((1, 2.1)));
        assert!(a.reach_slice(f, 2.1, 1).is_none() && a.law_failed());
    });
}

/// A slab that can not be sliced before the threads start is noted, so nothing
/// that they read counts.
#[test]
fn a_slab_that_fails_before_the_threads_start_is_noted() {
    on_the_slit(after_a_clear_cut([2.1, 3.7].into_iter()), |rest, cx, _| {
        let view = rest.fork();
        view.slice_slabs(cx.model.expect("a model"), &[(2.1f64.to_bits(), 7), (3.7f64.to_bits(), 8)]);
        assert_eq!((view.failed_slice(), view.law_failed()), (Some((7, 2.1)), true));
        assert_eq!((rest.failed_slice(), rest.law_failed()), (None, false));
    });
}

/// The tip of a ramp in work is at a plane that the path does not cut at. Its
/// section fails or not whatever the slab has. For one thread alone the section of
/// the slab stands for it, as before #9979.
#[test]
fn a_plane_between_the_cuts_has_its_own_section_in_a_view() {
    on_the_slit(after_a_clear_cut([3.7, 3.8].into_iter()), |rest, cx, _| {
        let (f, view) = (cx.model.expect("a model"), rest.fork());
        view.slice_slabs(f, &[(3.7f64.to_bits(), 0)]);
        assert!(view.island_slice(f, 2.1, 4).is_none());
        assert_eq!(view.failed_slice(), Some((4, 2.1)));
        rest.forget_sections();
        assert!(rest.island_slice(f, 3.7, 0).is_some() && rest.island_slice(f, 2.1, 4).is_some());
        assert!(rest.failed_slice().is_none());
    });
}

/// A ramp from Z 1 to Z 5 with its tip at Z 2.1. Its disc is settled, by a later
/// plane on another thread. One thread alone reads it before that plane and
/// meets the failed section, so a view asks for that section too.
#[test]
fn a_settled_disc_still_asks_the_planes_of_its_ramp_in_a_view() {
    use crate::verify::band_read::Slot;
    use crate::verify::disc_index::{Disc, DiscIndex};
    use crate::verify::sample_batch::plane_scan::{PartArea, PlaneScan, band_hits::{BandHits, SweepHits}};
    use crate::verify::slice_index::IndexedSlice;
    let feed = |a: (f64, f64, f64), b: (f64, f64, f64)| Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(500.0));
    let moves = vec![feed((0.0, 0.0, 19.0), (1.0, 1.0, 19.0)), feed((1.0, 1.0, 1.0), (30.0, 1.0, 5.0))];
    on_the_slit(moves, |rest, cx, path| {
        let tip = Point2::new(10.0, 1.0);
        let (upto, partial) = crate::verify::reach_points::reach_cut(&path.moves[1], 1, tip, 2.1);
        let failed = |rest: &Rest, settled: bool| {
            let disc = Disc { pc: tip, rad: 20.0, r2: 400.0, tip, kerf2: 9.0, h0: 27.1, mov: 1, group: 0, slot: 0, upto, partial };
            let groups = [vec![(25.0, 20.0, 60.0)], Vec::new()];
            let part = PartArea { region: IndexedSlice::new(cx.region.clone()), edge_is_part: true, deepest: None };
            let hits = BandHits::new(2, [1, 0]);
            if settled {
                hits.raise(1, 0, 0, Slot::Part);
            }
            let scan = PlaneScan { path, cx, groups: &groups, r: 3.0, kerf_tol: 0.01, grow: 0.0, part: &part, turns: &[], hits, sweeps: SweepHits::new(2) };
            scan.run(rest, &mut DiscIndex::new(vec![disc], 5.0), 1, &mut ReachStats::default());
            rest.failed_slice()
        };
        assert_eq!(failed(&rest.fork(), false), Some((1, 2.1)));
        assert_eq!(failed(&rest.fork(), true), Some((1, 2.1)), "settled, in a view");
        rest.forget_sections();
        assert_eq!(failed(rest, true), None, "settled, one thread alone");
    });
}
