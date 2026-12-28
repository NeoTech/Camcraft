//! A new Face spaces its rows evenly over the band (#7910 walk): the ladder
//! snaps its last row to the edge and can leave a thin last gap; `evened`
//! lowers the stepover to the one gap that lays the same rows evenly. Off,
//! with one row, or with no gain it is the same parameters, to the byte.
//!
//! Gate map (#7910): covers camcraft_motion::machining2d (face_rows).

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{face_over, FaceHoles, FaceParams};

fn plate(hx: f64, hy: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-hx, -hy), Point2::new(hx, -hy), Point2::new(hx, hy), Point2::new(-hx, hy)]).expect("loop");
    Region::new(vec![l]).expect("region")
}

fn params(stepover: f64) -> FaceParams {
    FaceParams {
        tool_diameter: 6.0,
        edge_over: [0.0; 2],
        stepover,
        clearance_z: 5.0,
        cut_z: -2.0,
        top_z: None,
        stepdown: None,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::Lift,
        stock_top: None,
    }
}

/// The Y of each cutting row, in order, from the path.
fn rows(region: &Region, p: &FaceParams) -> Vec<f64> {
    let path = face_over(region, p, 0.0, None).expect("faced");
    let mut ys: Vec<f64> = Vec::new();
    for m in &path.moves {
        if m.kind == camcraft_motion::cl::MoveKind::Feed && (m.from.y - m.to.y).abs() < 1e-9 && ys.last().is_none_or(|y| (y - m.to.y).abs() > 1e-9) {
            ys.push(m.to.y);
        }
    }
    ys
}

#[test]
fn the_rows_are_even_and_the_count_stays() {
    // A 24 mm band under a 6 mm cutter: centres from -9 to 9; stepover 5 lays
    // -9, -4, 1, 6, 9 (a 3 mm last gap); even it lays five rows 4.5 apart.
    let region = plate(30.0, 12.0);
    let plain = rows(&region, &params(5.0));
    let even = rows(&region, &params(5.0).evened(&region, true));
    assert_eq!(plain.len(), even.len(), "{plain:?} / {even:?}");
    assert!(plain.windows(2).map(|w| w[1] - w[0]).fold(f64::MAX, f64::min) < 3.5, "the plain ladder has a thin last gap: {plain:?}");
    let gaps: Vec<f64> = even.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.iter().all(|g| (g - gaps[0]).abs() < 1e-9 && *g < 5.0), "{gaps:?}");
    assert!((even[0] + 9.0).abs() < 1e-9 && (even[even.len() - 1] - 9.0).abs() < 1e-9, "both ends stay at the edges: {even:?}");
}

#[test]
fn off_or_nothing_to_gain_is_the_same_parameters() {
    let region = plate(30.0, 12.0);
    assert_eq!(params(5.0).evened(&region, false), params(5.0));
    // Six rows at 3.6 exactly: nothing to even.
    let exact = params(3.6);
    assert!((exact.evened(&region, true).stepover - 3.6).abs() < 1e-9);
    // One row: the band is thinner than the tool.
    let thin = plate(30.0, 2.0);
    assert_eq!(params(5.0).evened(&thin, true), params(5.0));
}

#[test]
fn the_stepover_never_goes_up_and_a_bad_one_stays_refused() {
    let region = plate(30.0, 12.0);
    for step in [0.5, 1.0, 2.5, 4.0, 5.0, 5.9] {
        let even = params(step).evened(&region, true);
        assert!(even.stepover <= step + 1e-12, "{step}: {}", even.stepover);
    }
    let bad = params(f64::NAN);
    assert!(bad.evened(&region, true).stepover.is_nan());
    assert!(face_over(&region, &bad.evened(&region, true), 0.0, None).is_err());
}
