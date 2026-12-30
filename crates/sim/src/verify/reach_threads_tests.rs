//! #9979: the scan of law (c) and (c3) gives the same findings, in the same order, with each number of threads - our own fixtures (those of `reach_tests`).
//!
//! Gate map (#9979): covers camcraft_sim::verify (reach, sample_batch, plane_scan, band_hits, rest_fork, island_cache), camcraft_sim::{threads, stop}.

use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const THREADS: [usize; 4] = [1, 2, 3, 8];

fn context<'a>(region: &'a Region, model: &'a [Triangle], tool: &'a ToolGeom, mode: Mode) -> VerifyContext<'a> {
    VerifyContext {
        region,
        stock: Some(region),
        model: Some(model),
        tool,
        mode,
        stock_top_z: 10.0,
        clearance_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    }
}

/// What one scan says, with `threads` threads and a section budget.
#[derive(Debug, PartialEq)]
struct Said {
    warns: Vec<Warning>,
    slices: usize,
    raw: (usize, usize),
    failed: Option<(usize, f64)>,
}

fn scan(model: &[Triangle], moves: &[Move], mode: Mode, threads: usize, budget: usize) -> (Said, ReachStats, usize) {
    let (region, tool) = (square(0.0, 0.0, 100.0, 100.0), tool());
    let cx = context(&region, model, &tool, mode);
    let path = Toolpath { moves: moves.to_vec(), ..Toolpath::default() };
    let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]).with_island_budget(budget);
    let _threads = crate::threads::Scope::install(threads);
    let mut warns = Vec::new();
    let s = band_reach_counted(&path, &cx, &rest, cx.gouge_tol, &mut warns);
    (Said { warns, slices: s.slices, raw: (s.max_raw, s.raw_sum), failed: rest.failed_slice() }, s, rest.sliced())
}

/// Leaning rings: each move turns the tool, so the sweep (c3) reads too.
fn posed() -> Vec<Move> {
    let mut posed = ramp_at(200, 36.0);
    for (k, m) in posed.iter_mut().enumerate() {
        m.axis = Some(if k % 2 == 0 { [0.2, 0.0, 1.0] } else { [0.0, 0.2, 1.0] });
    }
    posed
}

/// The paths of `indexed_band_reach_keeps_every_finding_of_the_pooled_scan`, the
/// ramps on the wall (one plane for each move) and a leaning ramp. Each number of
/// threads gives the findings of the pooled scan, in their order. The pooled scan
/// reads a leaning band as its column (#5645 reads the cylinder), so the leaning
/// ramp has one thread as its reference.
#[test]
fn each_number_of_threads_gives_the_same_findings_in_the_same_order() {
    let mut rings = levels(1.0);
    for (k, m) in rings.iter_mut().enumerate() {
        m.axis = Some(if k % 2 == 0 { [0.2, 0.0, 1.0] } else { [0.0, 0.2, 1.0] });
    }
    let jobs: Vec<(&str, Vec<Triangle>, Vec<Move>, Mode)> = vec![
        ("levels clear", model(), levels(3.0), Mode::Area),
        ("helix", model(), helix(), Mode::Area),
        ("ramp", model(), ramp(400), Mode::Area),
        ("boundary mode", model(), levels(3.0), Mode::Boundary),
        ("levels hit", model(), levels(1.0), Mode::Area),
        ("posed rings", model(), rings, Mode::Area),
        ("wall ramp", model(), ramp_at(500, 36.0), Mode::Area),
        ("stepped wall ramp", stepped_model(), ramp_at(500, 49.0), Mode::Area),
        ("posed ramp", model(), posed(), Mode::Area),
    ];
    for (name, model, moves, mode) in jobs {
        let (one, _, sliced) = scan(&model, &moves, mode, 1, usize::MAX);
        if name != "posed ramp" {
            let (pooled, _, _) = assert_same_on(name, model.clone(), moves.clone(), mode);
            assert_eq!(one.warns, pooled, "{name}: one thread");
        }
        assert!(2 * sliced > one.slices, "{name}: {sliced} sections counted for {} planes", one.slices);
        assert_eq!(one.warns.is_empty(), ["levels clear", "helix", "ramp", "boundary mode"].contains(&name), "{name}: {:?}", one.warns);
        for threads in THREADS {
            for budget in [usize::MAX, 400] {
                let (said, _, again) = scan(&model, &moves, mode, threads, budget);
                assert_eq!(said, one, "{name}: {threads} threads, budget {budget}");
                assert!(budget < usize::MAX || again == sliced, "{name}: {threads} threads sliced {again}, one {sliced}");
            }
            let several = one.slices > 40;
            assert_eq!(crate::threads::last_scan(), if several { threads } else { 1 }, "{name}: {} planes", one.slices);
        }
    }
}

/// One side of a boss is open from Z 5 up, so no plane there can be sliced. The
/// refusal names the plane and the move that one thread meets first.
#[test]
fn a_section_that_fails_is_named_the_same_with_each_number_of_threads() {
    let mut open = stepped_model();
    let side = open.iter().rposition(|t| t.normal().z.abs() < 0.5).expect("a side facet");
    open.remove(side);
    let (one, _, _) = scan(&open, &ramp_at(500, 36.0), Mode::Area, 1, usize::MAX);
    assert!(one.failed.is_some() && one.warns.is_empty(), "{one:?}");
    for threads in THREADS {
        for _ in 0..5 {
            let (said, _, _) = scan(&open, &ramp_at(500, 36.0), Mode::Area, threads, usize::MAX);
            assert_eq!((said.failed, said.warns), (one.failed, Vec::new()), "{threads} threads");
        }
    }
}

/// A plate with a boss, one wall of which has a slit: `low` wide at the bottom
/// and `top` at the top. The slicer welds where it is narrow, so in one prismatic
/// slab some planes can be sliced and some can not.
fn slit(low: f64, top: f64) -> Vec<Triangle> {
    let mut f = cube(Point3::new(0.0, 0.0, -2.0), Point3::new(100.0, 100.0, 0.0)).facets.to_vec();
    let boss = cube(Point3::new(40.0, 40.0, 0.0), Point3::new(60.0, 60.0, 10.0)).facets;
    f.extend(boss.iter().filter(|t| ![t.a, t.b, t.c].iter().all(|p| p.y == 40.0)).copied());
    let p = |x: f64, z: f64| Point3::new(x, 40.0, z);
    f.push(Triangle::new(p(40.0, 0.0), p(60.0 - low, 0.0), p(40.0, 10.0)));
    f.push(Triangle::new(p(60.0, 0.0), p(60.0, 10.0), p(40.0 + top, 10.0)));
    f
}

/// A flat cut at Z -1 near a corner of the plate, then one ramp to each of `zs`.
fn ramps_to(zs: impl Iterator<Item = f64>) -> Vec<Move> {
    let at = |(k, z): (usize, f64)| Point3::new(if k.is_multiple_of(2) { 3.0 } else { 97.0 }, 3.0 + 3.0 * (k / 2) as f64, z);
    let points: Vec<Point3> = [-1.0, -1.0].into_iter().chain(zs).enumerate().map(at).collect();
    points.windows(2).map(|w| Move::new(MoveKind::Feed, w[0], w[1], Some(500.0))).collect()
}

fn fails(model: &[Triangle], z: f64) -> bool {
    crate::geometry::slice::material_above_of(model, &[], z).is_err()
}

/// Z 3 and Z 5 can not be sliced, and the first section that the slab gets is one
/// of its good planes. That section stands for them in the reads of the columns,
/// but it is no proof that they can be read: the refusal names Z 3 with each
/// number of threads. The program before #9979 names it too.
#[test]
fn a_failed_plane_beside_good_ones_of_its_slab_is_refused_with_each_number_of_threads() {
    let model = slit(5e-3, 0.0);
    let top = |k: usize| 9.9992 + 0.00002 * k as f64;
    assert!(fails(&model, 3.0) && fails(&model, 5.0) && !(0..20).any(|k| fails(&model, top(k))));
    for (low, tops) in [(&[3.0][..], 20), (&[3.0, 5.0], 5), (&[3.0, 5.0], 12), (&[3.0, 5.0], 20)] {
        let moves = ramps_to(low.iter().copied().chain((0..tops).map(top)));
        for mode in [Mode::Envelope, Mode::Cone, Mode::Area, Mode::Boundary] {
            for threads in THREADS {
                let (said, _, _) = scan(&model, &moves, mode, threads, usize::MAX);
                assert_eq!((said.failed, said.warns), (Some((1, 3.0)), Vec::new()), "{mode:?}, {threads} threads, {low:?}, {tops}");
            }
        }
    }
}

/// The planes fail from the middle of a ramp up, so any of the threads can be the
/// one that meets the failed plane. The refusal is never lost.
#[test]
fn a_failed_plane_that_another_thread_meets_is_refused() {
    let (model, moves) = (slit(0.0, 3e-6), ramp_at(400, 36.0));
    let good = moves.iter().filter(|m| !fails(&model, m.to.z)).count();
    assert!(good > 2 * 32 && good < 350, "{good} planes can be sliced");
    let (one, _, _) = scan(&model, &moves, Mode::Envelope, 1, usize::MAX);
    assert!(one.failed.is_some_and(|(_, z)| fails(&model, z)), "{one:?}");
    for _ in 0..20 {
        let (said, _, _) = scan(&model, &moves, Mode::Envelope, 8, usize::MAX);
        assert_eq!((said.failed, said.warns), (one.failed, Vec::new()));
    }
}

/// After a refusal the later laws read the sections that they read before #9979:
/// the slab section that the scan made first is not there for them.
#[test]
fn a_refused_scan_leaves_no_slab_section_behind() {
    let model = slit(0.0, 5e-3);
    let moves = ramps_to([0.0001, 3.0, 5.0, 7.0].into_iter());
    assert!(!fails(&model, 0.0001) && fails(&model, 3.0));
    let (region, tool) = (square(0.0, 0.0, 100.0, 100.0), tool());
    let cx = context(&region, &model, &tool, Mode::Envelope);
    let path = Toolpath { moves, ..Toolpath::default() };
    for threads in THREADS {
        let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]);
        let _threads = crate::threads::Scope::install(threads);
        band_reach_counted(&path, &cx, &rest, cx.gouge_tol, &mut Vec::new());
        assert_eq!((rest.failed_slice(), rest.slabs_sliced()), (Some((2, 3.0)), 0), "{threads} threads");
    }
}

/// One scan of 6,001 planes with `threads` threads. When `after` sections are
/// kept, another thread sets the stop flag, and clears it after `clear`.
/// It gives the planes read (0 where the scan was cut short), the sections kept at the stop and at the end, and
/// whether there is a finding.
fn stopped(threads: usize, after: usize, clear: Option<std::time::Duration>) -> (usize, usize, usize, bool) {
    let (region, tool, model) = (square(0.0, 0.0, 100.0, 100.0), tool(), stepped_model());
    let cx = context(&region, &model, &tool, Mode::Area);
    let path = Toolpath { moves: ramp_at(6000, 36.0), ..Toolpath::default() };
    let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]);
    let watch = rest.fork();
    let flag = crate::stop::flag().expect("the test has a scope");
    let _threads = crate::threads::Scope::install(threads);
    let mut warns = Vec::new();
    let done = AtomicBool::new(false);
    let (slices, kept) = std::thread::scope(|s| {
        let done = &done;
        let stop = s.spawn(move || {
            while watch.sections_kept() < after && !done.load(Ordering::Relaxed) {
                std::thread::yield_now();
            }
            flag.store(true, Ordering::Relaxed);
            let kept = watch.sections_kept();
            if let Some(clear) = clear {
                std::thread::sleep(clear);
                flag.store(false, Ordering::Relaxed);
            }
            kept
        });
        let stats = band_reach_counted(&path, &cx, &rest, cx.gouge_tol, &mut warns);
        done.store(true, Ordering::Relaxed);
        (stats.slices, stop.join().expect("the stop"))
    });
    (slices, kept, rest.sections_kept(), !warns.is_empty())
}

/// A stop in the middle of the read: each thread ends at its next plane, the scan
/// names no finding, and the caller reads that the verdict is not complete, also
/// when the flag is clear again.
#[test]
fn a_stop_in_the_middle_ends_the_read_on_each_thread() {
    for threads in THREADS {
        let flag = Arc::new(AtomicBool::new(false));
        let _scope = crate::stop::Scope::install(Arc::clone(&flag));
        // In a round of 1,024 planes, which starts at plane 1,024.
        let (_, at, end, found) = stopped(threads, 1100, None);
        assert!(end <= at + 200, "{threads} threads: {at} sections at the stop, {end} at the end");
        flag.store(false, Ordering::Relaxed);
        assert!(crate::stop::cut_short(), "{threads} threads: the caller must refuse the job");
        assert!(!found, "{threads} threads: a scan that was cut short names no finding");
    }
}

/// A short stop: one of the threads can read it when this one does not. A scan
/// that left a plane out says so each time. On a busy computer nobody may read so
/// short a stop: then it gets longer until a scan reads it.
#[test]
fn a_stop_that_one_thread_reads_is_not_lost() {
    let (mut cut, mut micros) = (0, 20);
    for k in 0..30 {
        if k >= 12 {
            if cut > 0 {
                break;
            }
            micros *= 2;
        }
        let _scope = crate::stop::Scope::install(Arc::new(AtomicBool::new(false)));
        let (slices, _, _, _) = stopped(8, 1100, Some(std::time::Duration::from_micros(micros)));
        assert!(crate::stop::cut_short() || slices == 6001, "{slices} planes read of 6001, and no word of a stop");
        cut += usize::from(crate::stop::cut_short());
    }
    assert!(cut > 0, "no scan read the stop: the test shows nothing");
}

/// The section of a prismatic slab is made before the threads start: no thread
/// chooses its plane, and each reads the one section.
#[test]
fn the_section_of_a_slab_is_chosen_before_the_threads_start() {
    let (region, tool, model) = (square(0.0, 0.0, 100.0, 100.0), tool(), stepped_model());
    let cx = context(&region, &model, &tool, Mode::Area);
    let path = Toolpath { moves: ramp(300), ..Toolpath::default() };
    let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]);
    let zs: Vec<(u64, usize)> = path.moves.iter().map(|m| (m.to.z.to_bits(), 0)).collect();
    rest.slice_slabs(&model, &zs);
    assert_eq!(rest.sliced(), 2, "one section for each of the two blocks");
    let (a, b) = (rest.fork(), rest.fork());
    for &(z, _) in &zs {
        let read = |r: &Rest| r.island_slice(&model, f64::from_bits(z), 0).expect("a section");
        assert!(Arc::ptr_eq(&read(&a), &read(&b)));
    }
    assert_eq!((a.sliced(), b.sliced()), (0, 0), "a thread sliced a slab again");
    for threads in THREADS {
        let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]);
        let _threads = crate::threads::Scope::install(threads);
        band_reach_counted(&path, &cx, &rest, cx.gouge_tol, &mut Vec::new());
        assert_eq!(rest.slabs_sliced(), 2, "{threads} threads: the scan left a slab to its threads");
    }
}

/// The memo of the sweep starts again at its limit, so it does not grow with the
/// planes. The limit is small in the tests.
#[test]
fn the_memory_of_the_sweep_does_not_grow_with_the_planes() {
    let most = |n: usize| {
        let moves: Vec<Move> = ramp_at(n, 36.0)
            .into_iter()
            .enumerate()
            .map(|(k, m)| Move { axis: Some(if k % 2 == 0 { [0.2, 0.0, 1.0] } else { [0.0, 0.2, 1.0] }), ..m })
            .collect();
        let (_, stats, _) = scan(&model(), &moves, Mode::Area, 1, usize::MAX);
        assert!(stats.raw_sum > 8 * (128 + stats.max_raw), "{stats:?}");
        assert!(stats.max_memo > 0 && stats.max_memo <= 128 + stats.max_raw, "{stats:?}");
        stats.max_memo
    };
    assert!(most(400) <= 2 * most(100));
}
