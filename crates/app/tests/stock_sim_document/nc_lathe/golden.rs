//! Provenance: CamCraft's recorded turning programs and the insert control points in its two lathe posts.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::stock_sim::{Backend, LatheAxis, LatheProfile, Stock, FIELD_BAND};
use camcraft_app::stock_view::subdivide;

use super::*;

const FANUC_BUSHING: &str =
    include_str!("../../../../../examples/catalog/turning/bushing/bushing.nc");
const FANUC_TAPER: &str =
    include_str!("../../../../../examples/catalog/turning/taper-finish/taper-finish.nc");
const FANUC_GROOVE: &str =
    include_str!("../../../../../examples/catalog/turning/groove-part-off/groove-part-off.nc");
const FANUC_CONE_THREAD: &str =
    include_str!("../../../../../examples/catalog/turning/cone-thread/cone-thread.nc");
const TORMACH_TOOL_CHANGE: &str =
    include_str!("../../../../post/tests/recorded/golden/tormach-lathe/tool_change.nc");

/// The reference reads only the manually calculated feed points below.
/// It shares neither the parser nor the simulation plan with playback.
fn direct_bar(diameter: f64, height: f64, cell: f64) -> Stock {
    let bar = stock_mesh(&StockShape::Cylinder { diameter, height }).expect("bar mesh");
    Stock::from_facets(Backend::Field { band: FIELD_BAND }, &subdivide(&bar, cell), cell)
        .expect("direct field stock")
}

fn cut(stock: &mut Stock, profile: LatheProfile, points: &[(f64, f64)]) {
    let tip = |(r, z)| Point3::new(r, 0.0, z);
    let moves: Vec<_> = points.windows(2).map(|p| {
        Move::new(MoveKind::Feed, tip(p[0]), tip(p[1]), Some(100.0))
    }).collect();
    stock.simulate_lathe_profile(&moves, &profile, &LatheAxis::Z).expect("direct cut");
}

/// Each probe lies clear of the boundary. A missed cut cannot pass by
/// matching the unchanged stock at all probes.
fn parity(view: &FieldView, direct: &Stock, samples: &[(f64, f64, bool)]) -> f64 {
    let mut worst = 0.0_f64;
    for &(r, z, removed) in samples {
        for (x, y) in QUADRANTS {
            let p = Point3::new(r * x, r * y, z);
            let expected = direct.distance(p);
            let actual = view.stock.distance(p);
            let err = (actual - expected).abs();
            assert!(err <= FIELD_VERDICT_EPS, "at {p:?}: {actual} vs {expected}, error {err}");
            assert!(if removed { actual > 0.0 } else { actual < 0.0 }, "at {p:?}: {actual}, removed={removed}");
            worst = worst.max(err);
        }
    }
    worst
}

#[test]
fn golden_fanuc_bushing_simulation_and_playback_match_the_bore_and_form_tool() {
    let world = bar_world(25.0, 70.0, &["BR-1000", "FG-0600-04"], lathe_machine());
    let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(30.0, 0.0, 75.0));
    let report = simulate_nc_text(&world, FANUC_BUSHING, &parse, &sim_opts()).expect("bushing");
    assert!(report.sections.len() >= 2, "{:?}", report.sections);
    // This blank is solid. The boring approach and retraction cross
    // material where the original job had a pilot bore.
    let hits: Vec<_> = report.findings.iter().map(|f| (f.line, f.kind)).collect();
    println!("Fanuc bushing rapids: {hits:?}");
    assert_eq!(hits, [14, 20, 21, 30, 33, 36].map(|line| (line, NcFindingKind::RapidInStock)));
    assert!(!report.is_clean());
    let view = play(&world, FANUC_BUSHING, &parse);
    let mut direct = direct_bar(25.0, 70.0, view.cell);
    // bushing.nc lines 14-19. Orientation 3 puts the touched-off point
    // at (+0.4, -0.4) from the nose centre, with X in diameter units.
    cut(&mut direct, LatheProfile::Nose { radius: 0.4 }, &[
        (4.8, 58.0), (5.598, 58.0), (5.589, 46.4), (5.588, 46.0), (5.588, 45.6), (5.589, 42.0),
    ]);
    // Lines 30-31. A form tool runs on the centre of its width.
    cut(&mut direct, LatheProfile::Form { width: 4.0, crown: 6.0, height: 8.0 },
        &[(10.05, 30.0), (8.023, 30.0)]);
    let worst = parity(&view, &direct, &[
        (5.5, 10.0, false), (9.0, 10.0, false), (11.0, 10.0, false),
        (5.5, 30.0, false), (9.0, 30.0, true), (10.0, 30.0, true), (11.0, 30.0, true),
        (5.5, 48.0, true), (9.0, 48.0, false), (11.0, 48.0, false),
        (5.5, 56.0, true), (9.0, 56.0, false), (11.0, 56.0, false),
    ]);
    println!("Fanuc bushing: 52 probes, max distance error {worst} mm, cell {} mm", view.cell);
}

#[test]
fn golden_tormach_tool_change_simulation_and_playback_match_face_and_thread_envelope() {
    // X12.1 clears this 12 mm bar. A 1 mm facing allowance is within the
    // 1.6 mm nose diameter, so the pass leaves no disconnected cap.
    let world = bar_world(12.0, 16.0, &["TN-1600-0R8", "TD-0866-60"], lathe_machine());
    let parse = parse_opts(Dialect::tormach_lathe(), Point3::new(30.0, 0.0, 25.0));
    let report = simulate_nc_text(&world, TORMACH_TOOL_CHANGE, &parse, &sim_opts()).expect("tool change");
    assert!(report.sections.len() >= 2, "{:?}", report.sections);
    assert!(report.notes.iter().any(|s| s.to_lowercase().contains("thread")), "{:?}", report.notes);
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    let finding = &report.findings[0];
    assert_eq!((finding.kind, finding.line), (NcFindingKind::RapidNotJudged, 7));
    let view = play(&world, TORMACH_TOOL_CHANGE, &parse);
    let mut direct = direct_bar(12.0, 16.0, view.cell);
    // tool_change.nc lines 11-12. Orientation 2 offsets both coordinates
    // by -0.8 mm from the centre. Lines 24-27 use the V profile directly.
    cut(&mut direct, LatheProfile::Nose { radius: 0.8 }, &[(12.8, 15.8), (0.8, 15.8)]);
    cut(&mut direct, LatheProfile::Thread { width: 0.866, angle: 60.0, height: 8.0 },
        &[(6.05, 14.0), (5.6, 14.0), (5.6, 8.0), (6.05, 8.0)]);
    let worst = parity(&view, &direct, &[
        (4.0, 15.5, true), (4.0, 14.5, false), (4.0, 5.0, false),
        (5.8, 11.0, true), (5.2, 11.0, false), (5.8, 5.0, false),
    ]);
    let top = view.stock.top(4.0, 4.0);
    assert!((top - 15.0).abs() <= FIELD_VERDICT_EPS, "face at {top}");
    println!("Tormach tool change: 24 probes, max distance error {worst} mm, face Z{top} mm");
}

#[test]
fn fanuc_catalog_taper_parting_and_thread_passes_reach_the_field() {
    // The two parity tests above use full bars. Here we run each entire
    // file on a small cylinder of material inside the original bar so
    // the field clips its work to the cut of interest. Only the stock
    // moves. The program start, G54 and spindle axis stay in place.
    struct Sample {
        name: &'static str,
        nc: &'static str,
        tools: &'static [&'static str],
        start_z: f64,
        centre_r: f64,
        diameter: f64,
        bottom: f64,
        uncut_top: f64,
        retained_z: f64,
        removed_z: f64,
        counts: (usize, usize),
    }
    for sample in [
        // Lines 16–19. The taper narrows towards the face. At Z36 the
        // inside of r8.4..9.2 remains. At Z55 the nose clears that band.
        Sample {
            name: "taper-finish", nc: FANUC_TAPER, tools: &["TN-1600-0R8"],
            start_z: 72.0, centre_r: 8.8, diameter: 0.8, bottom: 32.0, uncut_top: 58.0,
            retained_z: 36.0, removed_z: 55.0, counts: (2, 12),
        },
        // Lines 14–35. The 3 mm blade reaches r11 at Z35..38, through
        // r11.4..12.6. The sample also crosses the parting pass at Z12.
        Sample {
            name: "groove-part-off", nc: FANUC_GROOVE, tools: &["GT-0300"],
            start_z: 100.0, centre_r: 12.0, diameter: 1.2, bottom: 11.0, uncut_top: 37.0,
            retained_z: 33.0, removed_z: 36.0, counts: (2, 77),
        },
        // Lines 487–492 and 541–623. The finished r5 wall leaves
        // r4.25..4.85 intact until G32 reaches r4.08 at Z63.9..77.4.
        // This sample also spans the neck and the Z12 parting pass.
        Sample {
            name: "cone-thread", nc: FANUC_CONE_THREAD, tools: &["TN-1600-0R8", "GT-0300", "TD-1200-60"],
            start_z: 89.0, centre_r: 4.55, diameter: 0.6, bottom: 11.0, uncut_top: 75.0,
            retained_z: 55.0, removed_z: 70.0, counts: (5, 643),
        },
    ] {
        let name = sample.name;
        let location = Location { pos: Point3::new(sample.centre_r, 0.0, sample.bottom), ..Location::default() };
        let height = sample.uncut_top - sample.bottom;
        let world = bar_world_at(sample.diameter, height, sample.tools, lathe_machine(), location);
        let parse = parse_opts(Dialect::fanuc_lathe(), Point3::new(35.0, 0.0, sample.start_z));
        let rep = simulate_nc_text(&world, sample.nc, &parse, &sim_opts())
            .unwrap_or_else(|e| panic!("{name} failed: {e}"));
        assert!(!rep.sections.is_empty(), "{name}: no sections");
        assert!(rep.stock.max_top_z_mm.is_some(), "{name}: no stock summary");
        let moves: usize = rep.sections.iter().map(|s| s.moves).sum();
        assert_eq!((rep.sections.len(), moves), sample.counts, "{name}");
        let top = rep.stock.max_top_z_mm.expect("remaining stock");
        assert!(sample.retained_z < top && top < sample.removed_z, "{name}: remaining top Z{top}");
        println!("Fanuc {name}: {} sections, {moves} moves, top Z{} to Z{top} mm", rep.sections.len(), sample.uncut_top);
    }
}
