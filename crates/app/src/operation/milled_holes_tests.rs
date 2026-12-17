//! #6483: the round holes a Bore or a Circular ahead opened, read from
//! its own cut moves, and their proof beside the drilled holes. Our own
//! fixtures.

use super::milled_holes::opened;
use super::predrilled_entry::proved_holes;
use crate::cl::{ArcMove, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::rest::{DrillAhead, MilledAhead};
use crate::stock_sim::Dexel;

fn arc(from: Point3, to: Point3, centre: Point2) -> Move {
    Move {
        rotary: None,
        kind: MoveKind::Feed,
        from,
        to,
        feed: Some(300.0),
        arc: Some(ArcMove::xy(centre, true)),
        axis: None,
    }
}

/// A helix of half turns of radius `r` about (`cx`, 0), from Z 25 down
/// to `tip`, then one flat turn at `tip`; `halves` half turns go down.
fn helix(cx: f64, r: f64, tip: f64, halves: usize) -> Vec<Move> {
    let c = Point2::new(cx, 0.0);
    let at = |k: usize, z: f64| Point3::new(if k % 2 == 0 { cx + r } else { cx - r }, 0.0, z);
    let step = (25.0 - tip) / halves as f64;
    let mut out: Vec<Move> = (0..halves)
        .map(|k| {
            arc(
                at(k, 25.0 - step * k as f64),
                at(k + 1, 25.0 - step * (k + 1) as f64),
                c,
            )
        })
        .collect();
    out.push(arc(at(halves, tip), at(halves + 1, tip), c));
    out.push(arc(at(halves + 1, tip), at(halves + 2, tip), c));
    out
}

fn milled(tool_r: f64, moves: Vec<Move>) -> MilledAhead {
    MilledAhead {
        name: "B1".into(),
        flat: true,
        radius: tool_r,
        moves,
    }
}

/// A 40 x 40 block, top Z 25, cell 0.1, the disc of radius `r` about the
/// origin cut down to `z`.
fn grid(r: f64, z: f64) -> Dexel {
    let mut d = match Dexel::block(-20.0, -20.0, 20.0, 20.0, 25.0, 0.1) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.x.hypot(c.y) <= r
                && let Some(k) = d.col(c)
            {
                d.lower(k, z);
            }
        }
    }
    d
}

#[test]
fn a_helix_reads_as_a_hole_of_its_radius_plus_the_cutter() {
    let holes = opened(&[milled(3.0, helix(0.0, 1.6, 5.0, 8))]);
    assert_eq!(holes.len(), 1);
    assert!((holes[0].radius - 4.6).abs() < 1e-9, "{}", holes[0].radius);
    assert!(holes[0].at.x.abs() < 1e-9 && holes[0].at.y.abs() < 1e-9);
    assert!((holes[0].tip - 5.0).abs() < 1e-9, "{}", holes[0].tip);
}

#[test]
fn one_closed_circle_is_a_full_turn() {
    let p = Point3::new(1.6, 0.0, 5.0);
    let holes = opened(&[milled(3.0, vec![arc(p, p, Point2::new(0.0, 0.0))])]);
    assert_eq!(holes.len(), 1);
    assert!((holes[0].radius - 4.6).abs() < 1e-9);
}

#[test]
fn a_part_circle_a_rapid_and_a_straight_cut_are_no_hole() {
    let half = arc(
        Point3::new(1.6, 0.0, 5.0),
        Point3::new(-1.6, 0.0, 5.0),
        Point2::new(0.0, 0.0),
    );
    let mut rapid = helix(0.0, 1.6, 5.0, 4);
    for m in &mut rapid {
        m.kind = MoveKind::Rapid;
    }
    let line = Move { arc: None, ..half };
    assert!(opened(&[milled(3.0, vec![half])]).is_empty(), "half a turn");
    assert!(
        opened(&[milled(3.0, rapid)]).is_empty(),
        "rapids cut nothing"
    );
    assert!(
        opened(&[milled(3.0, vec![line])]).is_empty(),
        "a straight cut"
    );
}

#[test]
fn the_outermost_circle_must_be_whole_and_each_centre_is_its_own_hole() {
    // Inner full turns and an outer half turn: the outer rim is not whole.
    let mut m = helix(0.0, 1.0, 5.0, 4);
    m.push(arc(
        Point3::new(2.0, 0.0, 5.0),
        Point3::new(-2.0, 0.0, 5.0),
        Point2::new(0.0, 0.0),
    ));
    assert!(opened(&[milled(3.0, m)]).is_empty());
    let mut two = helix(0.0, 1.6, 5.0, 4);
    two.extend(helix(10.0, 1.0, 7.0, 4));
    let holes = opened(&[milled(3.0, two)]);
    assert_eq!(holes.len(), 2);
    assert!(
        (holes[1].at.x - 10.0).abs() < 1e-9
            && (holes[1].radius - 4.0).abs() < 1e-9
            && (holes[1].tip - 7.0).abs() < 1e-9
    );
}

#[test]
fn a_milled_hole_that_the_stock_proves_open_is_handed_over_to_the_stock_depth() {
    let g = grid(4.6, 5.0);
    let (holes, notes) = proved_holes(
        &[],
        &[milled(3.0, helix(0.0, 1.6, 5.0, 8))],
        4.0,
        Some(&g),
        false,
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("the milled hole at (0.000, 0.000) is 9.200 mm across"))
            && !notes.iter().any(|n| n.contains("not used")),
        "{notes:?}"
    );
    assert_eq!(holes.len(), 1);
    assert!(
        (holes[0].floor - 5.0).abs() < 1e-9,
        "a flat cutter has no point cone: {}",
        holes[0].floor
    );
}

#[test]
fn a_milled_hole_is_not_air_until_the_stock_proves_it() {
    // The moves say D9.2, the stock holds only a D6 hole: not open.
    let g = grid(3.0, 5.0);
    let (holes, _) = proved_holes(
        &[],
        &[milled(3.0, helix(0.0, 1.6, 5.0, 8))],
        4.0,
        Some(&g),
        false,
    );
    assert_eq!(holes.len(), 1);
    assert!(
        (holes[0].floor - 25.0).abs() < 1e-9,
        "the standing stock is the floor: {}",
        holes[0].floor
    );
    let (holes, notes) = proved_holes(
        &[],
        &[milled(3.0, helix(0.0, 1.6, 5.0, 8))],
        4.0,
        None,
        false,
    );
    assert!(holes.is_empty());
    assert!(
        notes
            .iter()
            .any(|n| n.contains("the milled hole at (0.000, 0.000) cannot be proved open")),
        "{notes:?}"
    );
}

#[test]
fn a_narrow_milled_hole_is_named_by_its_width() {
    let g = grid(4.0, 5.0);
    let (holes, notes) = proved_holes(
        &[],
        &[milled(3.0, helix(0.0, 1.0, 5.0, 8))],
        4.0,
        Some(&g),
        false,
    );
    assert!(holes.is_empty());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0]
            .contains("the milled hole at (0.000, 0.000) is 8.000 mm across - under the 8.200 mm"),
        "{notes:?}"
    );
}

#[test]
fn a_pilot_under_a_proved_milled_hole_is_not_named() {
    let o = |z| Point3::new(0.0, 0.0, z);
    let pilot = DrillAhead {
        radius: 1.5,
        cone: Some(0.6),
        moves: vec![Move {
            rotary: None,
            kind: MoveKind::Feed,
            from: o(26.0),
            to: o(3.0),
            feed: Some(80.0),
            arc: None,
            axis: None,
        }],
    };
    let g = grid(4.6, 5.0);
    let bore = [milled(3.0, helix(0.0, 1.6, 5.0, 8))];
    let (holes, notes) = proved_holes(std::slice::from_ref(&pilot), &bore, 4.0, Some(&g), false);
    assert_eq!(holes.len(), 1);
    assert!(
        notes
            .iter()
            .any(|n| n.contains("the milled hole at (0.000, 0.000) is 9.200 mm across"))
            && !notes.iter().any(|n| n.contains("not used")),
        "the wider hole serves the centre: {notes:?}"
    );
    // Without the bore the pilot is named, as before.
    let (holes, notes) = proved_holes(&[pilot], &[], 4.0, Some(&g), false);
    assert!(holes.is_empty());
    assert!(
        notes
            .iter()
            .any(|n| n.contains("the drilled hole at (0.000, 0.000) is 3.000 mm across")),
        "{notes:?}"
    );
}

#[test]
fn the_rim_needs_distinct_angles_even_across_the_zero_ray() {
    let c = Point2::new(0.0, 0.0);
    let at = |deg: f64| {
        let a = deg.to_radians();
        Point3::new(1.6 * a.cos(), 1.6 * a.sin(), 5.0)
    };
    let half = arc(at(60.0), at(-120.0), c);
    let other = arc(at(-120.0), at(60.0), c);
    let overlap = arc(at(90.0), at(-90.0), c);
    let reverse = Move {
        arc: Some(ArcMove::xy(c, false)),
        ..other
    };
    for duplicate in [half, overlap, reverse] {
        let op = milled(3.0, vec![half, duplicate]);
        assert!(opened(std::slice::from_ref(&op)).is_empty());
        // Even a completely clear stock grid cannot replace a missing rim.
        let (holes, notes) = proved_holes(&[], &[op], 4.0, Some(&grid(5.0, 5.0)), false);
        assert!(holes.is_empty());
        assert!(notes.iter().any(|n| n.contains("full circle")), "{notes:?}");
    }
    for moves in [
        vec![other, half],
        vec![overlap, half, other],
        vec![reverse, other],
    ] {
        assert_eq!(opened(&[milled(3.0, moves)]).len(), 1);
    }
}

#[test]
fn neither_the_stock_nor_the_bore_alone_can_prove_the_available_depth() {
    for (stock_z, tip) in [(12.0, 5.0), (5.0, 12.0)] {
        let op = milled(3.0, helix(0.0, 1.6, tip, 8));
        let (holes, _) = proved_holes(&[], &[op], 4.0, Some(&grid(4.6, stock_z)), false);
        assert_eq!(holes.len(), 1);
        assert!((holes[0].floor - 12.0).abs() < 1e-9);
    }
}

#[test]
fn an_ineligible_cutter_is_named_even_on_an_open_column() {
    let mut op = milled(3.0, helix(0.0, 1.6, 5.0, 8));
    op.flat = false;
    let (holes, notes) = proved_holes(&[], &[op], 4.0, Some(&grid(4.6, 5.0)), false);
    assert!(holes.is_empty());
    assert!(
        notes
            .iter()
            .any(|n| n.contains("B1") && n.contains("not a flat end mill")),
        "{notes:?}"
    );
}

#[test]
fn a_deeper_partial_lap_does_not_extend_a_complete_shallow_rim() {
    let mut moves = helix(0.0, 1.6, 14.0, 8);
    moves.push(arc(
        Point3::new(1.6, 0.0, 5.0),
        Point3::new(-1.6, 0.0, 5.0),
        Point2::new(0.0, 0.0),
    ));
    let op = milled(3.0, moves);
    let rim = opened(std::slice::from_ref(&op));
    assert_eq!(rim.len(), 1);
    assert_eq!(rim[0].tip, 14.0);
    // A deeper open grid does not certify the missing half of the rim.
    let (holes, _) = proved_holes(&[], &[op], 4.0, Some(&grid(4.6, 5.0)), false);
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0].floor, 14.0);
}

#[test]
fn ambiguous_rounded_generation_coordinates_never_pick_a_setup_label_by_order() {
    use super::predrilled_entry::setup_notes;
    use super::wcs_yaw::WcsYaw;
    use crate::links::Approach;

    // Both X positions print as 2.000, but after a 45 degree turn
    // their Setup coordinates print as 1.414 and 1.415 respectively.
    for pair in [[1.99951, 2.00049], [2.00049, 1.99951]] {
        let ops = pair.map(|x| milled(3.0, helix(x, 1.6, 5.0, 4)));
        let mut notes = ["entry: the milled hole at (2.000, 0.000) is 9.200 mm across".to_string()];
        let yaw = WcsYaw {
            origin: [0.0, 0.0],
            yaw_rad: std::f64::consts::FRAC_PI_4,
        };
        setup_notes(&mut notes, yaw, &[], &ops, &Approach::DEFAULT);
        assert!(notes[0].contains("unresolved Setup position"), "{notes:?}");
        assert!(notes[0].contains("9.200 mm across"), "{notes:?}");
    }
}
