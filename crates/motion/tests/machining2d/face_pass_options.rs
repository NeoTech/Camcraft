//! #9902: Face one-way passes, direction angle, and stepover overrun.
//! Gate map (#9902): covers motion::machining2d (face, face_raster, face_rows, face_turn, face_flat, face_v2).
//! Provenance: our own tests over the Face generator; no vendor material consulted.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{
    Band, FaceHoles, FaceParams, FaceV2Job, air_lead_for, face, face_flat_rest, face_led, face_picked, face_v2,
};
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::plunge_law::Solid;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])
        .expect("loop"),
    ])
    .expect("region")
}

fn base() -> FaceParams {
    FaceParams {
        tool_diameter: 10.0,
        edge_over: [0.0; 2],
        stepover: 6.0,
        clearance_z: 15.0,
        cut_z: 0.0,
        top_z: None,
        stepdown: None,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        one_way: false,
        direction_angle: 0.0,
        stepover_overrun: 0.0,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::Lift,
        stock_top: None,
    }
}

#[test]
fn one_way_cuts_every_row_in_same_direction_and_lifts_between_rows() {
    let region = rect(0.0, 0.0, 60.0, 36.0);
    for angle in [0.0_f64, 33.0, 90.0, 180.0] {
        for climb in [true, false] {
            let p = FaceParams { climb, one_way: true, direction_angle: angle, ..base() };
            let path = face(&region, &p).expect("one-way face");
            let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
            assert!(feeds.len() >= 4, "angle={angle} climb={climb}: expected >=4 rows, got {}", feeds.len());
            let (rad_s, rad_c) = angle.to_radians().sin_cos();
            for m in &feeds {
                let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
                let len = dx.hypot(dy);
                assert!(len > 1.0, "angle={angle}: zero-length feed");
                let along = (dx * rad_c + dy * rad_s) / len;
                assert!((along - 1.0).abs() < 1e-4, "angle={angle} climb={climb}: cut along +angle: along={along}");
            }
            // Verify actual cut sense on every row after row 0: under M3 CW spindle,
            // uncut metal lies in the step direction `step = next.from - prev.from`.
            // Cross product `travel x step < 0` means uncut metal on RIGHT (climb);
            // `travel x step > 0` means uncut metal on LEFT (conventional).
            for pair in feeds.windows(2) {
                let (tx, ty) = (pair[1].to.x - pair[1].from.x, pair[1].to.y - pair[1].from.y);
                let (sx, sy) = (pair[1].from.x - pair[0].from.x, pair[1].from.y - pair[0].from.y);
                let cross = tx * sy - ty * sx;
                if climb {
                    assert!(cross < -1.0, "angle={angle}: climb must keep uncut metal on right (cross={cross})");
                } else {
                    assert!(cross > 1.0, "angle={angle}: conventional must keep uncut metal on left (cross={cross})");
                }
            }
            let plunges = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
            assert_eq!(plunges, feeds.len(), "each one-way row enters via a plunge");
            assert!(
                !path.notes.iter().any(|n| n.contains("holes")),
                "hole-free one-way face must not emit a holes note: {:?}",
                path.notes
            );
        }
    }
}

#[test]
fn one_way_staged_levels_and_air_lead_apply_to_every_row() {
    let region = rect(0.0, 0.0, 40.0, 24.0);
    let p = FaceParams {
        one_way: true,
        top_z: Some(2.0),
        stepdown: Some(1.0),
        ..base()
    };
    let path = face_led(&region, &p, 4.0).expect("staged one-way with lead");
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(feeds.len() >= 6, "3 levels x >=2 rows: {}", feeds.len());
    // Tool radius is 5.0, lead is 4.0 => every climb row starts at lo.x - 5.0 - 4.0 = -9.0.
    for m in &feeds {
        assert!((m.from.x - (-9.0)).abs() < 1e-6, "lead must extend every one-way row: {m:?}");
        assert!((m.to.x - 45.0).abs() < 1e-6, "row ends at hi.x + r: {m:?}");
    }
}

#[test]
fn one_way_picks_and_blend_turns_refusal() {
    let region = rect(0.0, 0.0, 50.0, 30.0);
    // Refuses combining one_way and blend_turns by name.
    let err = face(&region, &FaceParams { one_way: true, blend_turns: true, ..base() })
        .expect_err("one-way + blend_turns must refuse");
    assert!(err.to_string().contains("One-way"), "{err}");

    // Start/exit picks in one-way mode must preserve the requested climb/conventional sense.
    // Climb corners: (lo.x, hi.y) -> +X stepping -Y, and (hi.x, lo.y) -> -X stepping +Y.
    // Conventional corners: (lo.x, lo.y) -> +X stepping +Y, and (hi.x, hi.y) -> -X stepping -Y.
    let corners = [
        (Point2::new(1.0, 29.0), Point2::new(49.0, 1.0), true),
        (Point2::new(49.0, 1.0), Point2::new(1.0, 29.0), true),
        (Point2::new(1.0, 1.0), Point2::new(49.0, 29.0), false),
        (Point2::new(49.0, 29.0), Point2::new(1.0, 1.0), false),
    ];
    for (start_pt, exit_pt, is_climb_corner) in corners {
        for climb in [true, false] {
            let p = FaceParams { climb, one_way: true, ..base() };
            let start_only = PathPicks { start: vec![PathPick::xy(start_pt)], exit: Vec::new(), tabs: Vec::new() };
            let both = PathPicks { start: vec![PathPick::xy(start_pt)], exit: vec![PathPick::xy(exit_pt)], tabs: Vec::new() };
            if climb == is_climb_corner {
                assert!(face_picked(&region, &p, 0.0, None, None, &start_only).is_ok());
                assert!(face_picked(&region, &p, 0.0, None, None, &both).is_ok());
            } else {
                let err = face_picked(&region, &p, 0.0, None, None, &start_only)
                    .expect_err("sense-mismatched one-way start corner must refuse");
                assert!(err.to_string().contains("one-way"), "{err}");
            }
        }
    }

    // Start at low-X + exit at low-X is impossible for one-way and refuses by name.
    let bad_picks = PathPicks {
        start: vec![PathPick::xy(Point2::new(1.0, 29.0))],
        exit: vec![PathPick::xy(Point2::new(1.0, 1.0))],
        tabs: Vec::new(),
    };
    let err = face_picked(&region, &FaceParams { one_way: true, ..base() }, 0.0, None, None, &bad_picks)
        .expect_err("same-side exit on one-way must refuse");
    assert!(err.to_string().contains("one-way"), "{err}");

    // Single-row face (60x5 with 10 mm tool): full-width cut has both senses, so all 4 start corners succeed.
    let thin = rect(0.0, 0.0, 60.0, 5.0);
    for pt in [Point2::new(1.0, 1.0), Point2::new(1.0, 4.0), Point2::new(59.0, 1.0), Point2::new(59.0, 4.0)] {
        let pk = PathPicks { start: vec![PathPick::xy(pt)], exit: Vec::new(), tabs: Vec::new() };
        assert!(face_picked(&thin, &FaceParams { one_way: true, ..base() }, 0.0, None, None, &pk).is_ok(), "{pt:?}");
    }
}

#[test]
fn direction_angle_rotates_passes_and_arcs_cleanly() {
    let region = rect(-25.0, -15.0, 25.0, 15.0);
    // 0 degrees matches default byte-for-byte.
    let p0 = base();
    assert_eq!(face(&region, &p0).expect("0 deg").moves, face(&region, &FaceParams { direction_angle: 0.0, ..p0 }).expect("explicit 0").moves);

    for angle in [45.0_f64, 90.0, 135.0, 180.0, 270.0] {
        let rad = angle.to_radians();
        let (ux, uy) = (rad.cos(), rad.sin());
        let p = FaceParams { one_way: true, direction_angle: angle, ..base() };
        let path = face(&region, &p).expect("angled one-way face");
        let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
        assert!(feeds.len() >= 3, "{angle}°: expected multiple rows, got {}", feeds.len());
        for m in &feeds {
            let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
            let len = dx.hypot(dy);
            assert!(len > 1.0, "{angle}°: zero-length feed");
            let along = (dx * ux + dy * uy) / len;
            let across = (-dx * uy + dy * ux) / len;
            assert!((along - 1.0).abs() < 1e-4, "{angle}°: feed must align with +angle: along={along}, {m:?}");
            assert!(across.abs() < 1e-4, "{angle}°: feed has perpendicular drift: across={across}, {m:?}");
        }
    }

    // Blended turns under 45° and 90° keep valid circular arcs.
    for angle in [45.0, 90.0] {
        let p = FaceParams { blend_turns: true, direction_angle: angle, ..base() };
        let path = face(&region, &p).expect("angled blended face");
        let arcs: Vec<_> = path.moves.iter().filter(|m| m.arc.is_some()).collect();
        assert!(!arcs.is_empty(), "{angle}°: expected blended arcs");
        for m in arcs {
            let c = m.arc.expect("arc").center;
            let r0 = (m.from.x - c.x).hypot(m.from.y - c.y);
            let r1 = (m.to.x - c.x).hypot(m.to.y - c.y);
            assert!((r0 - r1).abs() < 2e-3, "{angle}°: arc radii must match after rotation: r0={r0}, r1={r1}");
        }
    }

    for bad in [-0.001, -90.0, 360.0, 720.0, f64::NAN, f64::INFINITY] {
        let err = face(&region, &FaceParams { direction_angle: bad, ..base() }).expect_err("invalid angle must refuse");
        assert!(!err.to_string().is_empty(), "{bad}");
    }
}

#[test]
fn stepover_overrun_shifts_outer_rows_and_refuses_negative() {
    let region = rect(0.0, 0.0, 50.0, 30.0);
    let p = FaceParams { stepover_overrun: 2.5, ..base() };
    let path = face(&region, &p).expect("overrun face");
    let ys: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.y - m.to.y).abs() < 1e-9)
        .map(|m| m.from.y)
        .collect();
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // r = 5.0, overrun = 2.5 => first_y = 0 - 2.5 + 5.0 = 2.5, last_y = 30 + 2.5 - 5.0 = 27.5.
    assert!((min_y - 2.5).abs() < 1e-6, "min_y={min_y}");
    assert!((max_y - 27.5).abs() < 1e-6, "max_y={max_y}");

    // Narrow band (8 mm < 10 mm tool) with 2.0 mm overrun splits into 2 rows covering [-2, 10].
    let narrow = rect(0.0, 0.0, 40.0, 8.0);
    let pn = FaceParams { stepover_overrun: 2.0, ..base() };
    let path_n = face(&narrow, &pn).expect("narrow overrun");
    let n_rows: Vec<f64> = path_n
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.y - m.to.y).abs() < 1e-9)
        .map(|m| m.from.y)
        .collect();
    assert_eq!(n_rows.len(), 2, "overrun widens 8mm band to 12mm (>10mm tool): {n_rows:?}");
    assert!((n_rows[0] - 3.0).abs() < 1e-6 && (n_rows[1] - 5.0).abs() < 1e-6, "{n_rows:?}");

    // Flat rest respects rotated frame too.
    let rest = face_flat_rest(&region, &FaceParams { direction_angle: 90.0, stepover_overrun: 1.5, ..base() }, None, 8.0)
        .expect("flat rest");
    assert_eq!(rest.edges, [0.0, 0.0], "1.5mm overrun clears 1.0mm bull-nose corner radius on both edges");

    for bad in [-0.01, -5.0, f64::NAN, f64::INFINITY] {
        assert!(face(&region, &FaceParams { stepover_overrun: bad, ..base() }).is_err(), "{bad}");
    }
}

#[test]
fn automatic_corners_for_respects_one_way_and_angle() {
    let region = rect(0.0, 0.0, 40.0, 20.0);
    // 20 mm / 10 mm tool / 10 mm stepover => 2 rows (even).
    let (s_serp, e_serp) = FaceParams::automatic_corners_for(&region, 10.0, 10.0, [0.0; 2], 0.0, true, false, 0.0).expect("serp");
    let (s_one, e_one) = FaceParams::automatic_corners_for(&region, 10.0, 10.0, [0.0; 2], 0.0, true, true, 0.0).expect("one-way");
    assert!((s_serp.x - 0.0).abs() < 1e-9 && (e_serp.x - 0.0).abs() < 1e-9, "2-row serpentine exits on start side");
    // Climb one-way cuts +X stepping high-Y -> low-Y: starts (0, 20), exits (40, 0).
    assert!((s_one.x - 0.0).abs() < 1e-9 && (s_one.y - 20.0).abs() < 1e-9, "s_one={s_one:?}");
    assert!((e_one.x - 40.0).abs() < 1e-9 && (e_one.y - 0.0).abs() < 1e-9, "e_one={e_one:?}");

    // At 90 degrees, climb one-way runs +Y stepping +X: starts (0, 0) and exits (40, 20).
    let (s90, e90) = FaceParams::automatic_corners_for(&region, 10.0, 10.0, [0.0; 2], 0.0, true, true, 90.0).expect("90 deg");
    assert!((s90.x - 0.0).abs() < 1e-6 && (s90.y - 0.0).abs() < 1e-6, "s90={s90:?}");
    assert!((e90.x - 40.0).abs() < 1e-6 && (e90.y - 20.0).abs() < 1e-6, "e90={e90:?}");

    // Non-zero stepover_overrun widens the band from 2 rows (even) to 3 rows (odd),
    // flipping serpentine exit from low X to high X while one-way keeps high X.
    let (s_serp_ov, e_serp_ov) =
        FaceParams::automatic_corners_for(&region, 10.0, 10.0, [0.0; 2], 2.0, true, false, 0.0).expect("serp overrun");
    let (_, e_one_ov) =
        FaceParams::automatic_corners_for(&region, 10.0, 10.0, [0.0; 2], 2.0, true, true, 0.0).expect("one overrun");
    assert!((s_serp_ov.x - 0.0).abs() < 1e-9 && (e_serp_ov.x - 40.0).abs() < 1e-9, "3-row serpentine exits high X");
    assert!((e_one_ov.x - 40.0).abs() < 1e-9, "one-way exits high X regardless of overrun parity");
}

#[test]
fn air_lead_for_one_way_refuses_exclude_beside_later_row() {
    // Inner patch X 0..40, Y -40..40 on a wider stock box X -100..100, Y -60..60.
    // Climb one-way starts at high Y (+32.5) and steps down toward -Y (-32.5).
    // Place an exclude zone beside a LATER row only (Y -40..-10, X -50..-35).
    let patch = rect(0.0, -40.0, 40.0, 40.0);
    let stock_fp = rect(-100.0, -60.0, 100.0, 60.0);
    let solid = Solid { top: 5.0, footprint: Some(&stock_fp) };
    let p = FaceParams { tool_diameter: 25.0, stepover: 15.0, one_way: true, cut_z: 0.0, ..base() };
    let path = face(&patch, &p).expect("one-way inner patch");
    let exclude = rect(-50.0, -40.0, -35.0, -10.0);
    let err = air_lead_for(&path, 12.5, &solid, &[("an exclude boundary", &exclude)], true)
        .expect_err("later one-way row crossing exclude boundary must refuse");
    assert!(err.contains("exclude boundary"), "{err}");
    // With no exclude zone, air_lead_for finds a valid stock-clearing run-on.
    assert!(air_lead_for(&path, 12.5, &solid, &[], true).expect("clear").is_some());
}

#[test]
fn one_way_with_hole_and_keep_out_lifts_and_keeps_direction() {
    use camcraft_motion::machining2d::{FaceHoles, FaceKeep, face_picked};
    use camcraft_motion::path_picks::PathPicks;

    // 60x40 plate with a 12x12 central hole (CW winding).
    let outer = Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(60.0, 0.0),
        Point2::new(60.0, 40.0),
        Point2::new(0.0, 40.0),
    ])
    .expect("outer");
    let hole = Loop::new(vec![
        Point2::new(24.0, 14.0),
        Point2::new(24.0, 26.0),
        Point2::new(36.0, 26.0),
        Point2::new(36.0, 14.0),
    ])
    .expect("hole");
    let region = Region::new(vec![outer, hole]).expect("holed region");

    let p = FaceParams { one_way: true, holes: FaceHoles::Lift, ..base() };
    let path = face(&region, &p).expect("one-way holed face");
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(feeds.len() >= 6, "hole splits middle rows into extra pieces: {}", feeds.len());
    for m in &feeds {
        assert!(m.to.x > m.from.x, "every piece runs +X in climb one-way: {m:?}");
    }
    assert!(path.notes.iter().any(|n| n.contains("lifted over")), "hole lift emits note: {:?}", path.notes);

    // A FaceKeep keep-out covering an entire middle row leaves no piece on that row;
    // the next non-empty row must still lift to clearance and cut in +X.
    let solid_rect = rect(0.0, 0.0, 60.0, 40.0);
    let ko = rect(-10.0, 12.0, 70.0, 28.0);
    let keep_at = |_z: f64| Ok(ko.clone());
    let keep = FaceKeep { names: "clamp".into(), at: &keep_at };
    let path_k = face_picked(&solid_rect, &FaceParams { one_way: true, ..base() }, 0.0, None, Some(&keep), &PathPicks::default())
        .expect("one-way with keep-out");
    let k_feeds: Vec<_> = path_k.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(k_feeds.len() >= 2, "must cut rows before and after keep-out");
    for m in &k_feeds {
        assert!(m.to.x > m.from.x, "keep-out split pieces still run +X: {m:?}");
        assert!(m.from.y <= 12.0 + 1e-6 || m.from.y >= 28.0 - 1e-6, "no cut inside keep-out: {m:?}");
    }
    assert!(
        path_k.moves.iter().any(|m| m.kind == MoveKind::Rapid && (m.to.z - p.clearance_z).abs() < 1e-6),
        "must lift to clearance across skipped keep-out rows"
    );
}

#[test]
fn one_way_angle_and_overrun_combined_on_non_rectangle() {
    // Right-triangle non-rectangle with all three #9902 options active together.
    let tri = Region::new(vec![Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(50.0, 0.0),
        Point2::new(15.0, 35.0),
    ])
    .expect("tri")])
    .expect("region");
    let angle = 30.0_f64;
    let p = FaceParams { one_way: true, direction_angle: angle, stepover_overrun: 1.5, ..base() };
    let path = face(&tri, &p).expect("combined options on triangle");
    let (s, c) = angle.to_radians().sin_cos();
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(feeds.len() >= 3, "expected multiple rows across triangle");
    for m in &feeds {
        let dx = m.to.x - m.from.x;
        let dy = m.to.y - m.from.y;
        let len = dx.hypot(dy);
        assert!(len > 1.0);
        let along = (dx * c + dy * s) / len;
        let across = (-dx * s + dy * c) / len;
        assert!((along - 1.0).abs() < 1e-4, "every row runs along +30°: along={along}");
        assert!(across.abs() < 1e-4, "no perpendicular drift: across={across}");
    }
    let retracts = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.to.z - p.clearance_z).abs() < 1e-6 && m.from.z < p.clearance_z - 1e-6)
        .count();
    assert_eq!(retracts, feeds.len(), "one clearance lift after every one-way row");
}

#[test]
fn face_v2_refuses_one_way_angle_and_overrun_by_name() {
    let job = FaceV2Job {
        stock: [0.0, 0.0, 40.0, 30.0],
        stock_bottom: -10.0,
        flat_width: 10.0,
        lead_height: None,
        flute: Some(Band { name: "flute".into(), lo: 0.0, hi: 20.0, r: 5.0 }),
        bands: &[],
        obstacles: &[],
    };
    let p = FaceParams { stock_top: Some(2.0), ..base() };
    assert!(face_v2(&FaceParams { one_way: true, ..p }, &job).expect_err("one_way").to_string().contains("One-way"));
    assert!(face_v2(&FaceParams { direction_angle: 45.0, ..p }, &job).expect_err("angle").to_string().contains("Direction angle"));
    assert!(face_v2(&FaceParams { stepover_overrun: 1.0, ..p }, &job).expect_err("overrun").to_string().contains("Stepover overrun"));
}
