//! Tests of the part bound of the 3D Finish hop ceiling (#8922): a lowered
//! hop rides over the bound that the verify law's traverse re-read keeps
//! its conviction on. Our own fixtures.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::finishing3d::{FinishPattern, GapLink};
use crate::geometry::Point3 as P;
use crate::verify::{Mode, Traverse, Warning};

/// A 0.25 grid faced to 10 from a raw top of 16.
fn faced_to_10() -> Dexel {
    let mut d = Dexel::block(-205.0, -5.0, 205.0, 5.0, 16.0, 0.25).expect("block");
    d.cut_chord(
        P::new(-300.0, -100.0, 10.0),
        P::new(-300.0, 100.0, 10.0),
        600.0,
    );
    d
}

/// A flat strip at Z8 that ends 0.8 mm beside the hop's trace (Y0), and one
/// long facet that climbs from there to Z40, a hundred mm off.
fn strip_and_long_facet() -> Vec<Triangle> {
    let (a, b, c, d) = (
        P::new(-210.0, -6.0, 8.0),
        P::new(210.0, -6.0, 8.0),
        P::new(210.0, 0.8, 8.0),
        P::new(-210.0, 0.8, 8.0),
    );
    vec![
        Triangle::new(a, b, c),
        Triangle::new(a, c, d),
        Triangle::new(d, c, P::new(0.0, 100.0, 40.0)),
    ]
}

/// Two short cuts at Z8 joined by a 400 mm hop at the clearance plane.
fn two_cuts() -> Toolpath {
    let mv = |kind, x0: f64, z0, x1: f64, z1| Move {
        rotary: None,
        kind,
        from: P::new(x0, 0.0, z0),
        to: P::new(x1, 0.0, z1),
        feed: (kind != MoveKind::Rapid).then_some(300.0),
        arc: None,
        axis: None,
    };
    Toolpath {
        moves: vec![
            mv(MoveKind::Rapid, -201.0, 47.0, -201.0, 47.0),
            mv(MoveKind::Plunge, -201.0, 47.0, -201.0, 8.0),
            mv(MoveKind::Feed, -201.0, 8.0, -200.0, 8.0),
            mv(MoveKind::Feed, -200.0, 8.0, -200.0, 47.0),
            mv(MoveKind::Rapid, -200.0, 47.0, 200.0, 47.0),
            mv(MoveKind::Plunge, 200.0, 47.0, 200.0, 8.0),
            mv(MoveKind::Feed, 200.0, 8.0, 201.0, 8.0),
            mv(MoveKind::Rapid, 201.0, 8.0, 201.0, 47.0),
        ],
        ..Default::default()
    }
}

fn params() -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: Some(0.5),
        tool_diameter: 2.0,
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: 47.0,
        retract_z: None,
        top_z: 16.0,
        bottom_z: 8.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

/// The height of each lateral rapid of `path`, and the convictions that the
/// verify law's re-read keeps on them.
fn judged(path: &Toolpath, dex: &Dexel, part: &[Triangle]) -> (Vec<f64>, Vec<Warning>) {
    let lateral = |m: &Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 1.0;
    let hops: Vec<usize> = (0..path.moves.len())
        .filter(|&at| lateral(&path.moves[at]))
        .collect();
    let mut warns = hops
        .iter()
        .map(|&at| Warning::RapidInStock { at })
        .collect();
    let tr = Traverse {
        part,
        tool_r: 1.0,
        clearance_z: 47.0,
        z_tol: 1e-3,
        excess: 0.0,
        under_plane: true,
        bands: &[],
    };
    crate::verify::acquit_traverses_by_prior(
        path,
        Mode::Area,
        &Columns::of_grid(dex),
        &tr,
        &mut warns,
    );
    (hops.iter().map(|&at| path.moves[at].to.z).collect(), warns)
}

/// The true part under the tool stays near Z8, and the stock at Z10. A hop
/// lowered over these two alone is convicted, because the verify law reads
/// the long facet at its highest vertex. With the part bound the hop is
/// lowered too, but only to 1 mm over that vertex, and verify acquits it.
#[test]
fn a_hop_beside_a_long_facet_rides_over_the_part_bound_and_verify_acquits_it() {
    let (dex, part) = (faced_to_10(), strip_and_long_facet());
    let ceiling = || LinkCeiling::of_grid(Some(&dex), 1.0, 16.0);
    let (hops, warns) = judged(
        &ceiling().certify(two_cuts(), &part, &params(), None),
        &dex,
        &part,
    );
    assert_eq!(
        (hops, warns.len()),
        (vec![11.0], 1),
        "the stock alone gives a hop that verify convicts"
    );
    let (hops, warns) = judged(
        &ceiling()
            .judged_part(&part, 0.0)
            .certify(two_cuts(), &part, &params(), None),
        &dex,
        &part,
    );
    assert_eq!((hops, warns), (vec![41.0], vec![]));
}

/// The higher of the stock and the part is the ceiling. The model excess
/// widens the reach and lifts the bound, as in the re-read. A part height
/// that is not a number is no proof.
#[test]
fn the_ceiling_is_the_higher_of_the_stock_and_the_part_bound() {
    let (dex, part) = (faced_to_10(), strip_and_long_facet());
    let (a, b) = (Point2::new(-15.0, 0.0), Point2::new(15.0, 0.0));
    let swept = |part: &[Triangle], r: f64, excess: f64| {
        LinkCeiling::of_grid(Some(&dex), r, 16.0)
            .judged_part(part, excess)
            .swept(a, b)
    };
    assert_eq!(swept(&[], 1.0, 0.0), Some(10.0), "no part: the stock");
    assert_eq!(
        swept(&part[..2], 1.0, 0.0),
        Some(10.0),
        "a part under the stock changes nothing"
    );
    assert_eq!(swept(&part, 1.0, 0.0), Some(40.0));
    assert_eq!(
        swept(&part, 0.7, 0.0),
        Some(10.0),
        "the long facet is out of reach"
    );
    assert_eq!(
        swept(&part, 0.7, 0.2),
        Some(40.2),
        "the excess brings it into reach"
    );
    let bad = [Triangle::new(
        P::new(-5.0, -1.0, f64::NAN),
        P::new(5.0, -1.0, f64::NAN),
        P::new(0.0, 1.0, f64::NAN),
    )];
    assert_eq!(swept(&bad, 1.0, 0.0), None, "no proof");
    // With no prior grid the raw stock top is the ceiling, and the part still counts.
    assert_eq!(
        LinkCeiling::of_grid(None, 1.0, 16.0)
            .judged_part(&part, 0.0)
            .swept(a, b),
        Some(40.0)
    );
}

/// A cache from before this bound can hold a hop that verify convicts, so
/// it must read Stale once.
#[test]
fn a_finish_cache_from_before_the_part_bound_reads_stale() {
    let (mut now, mut before) = (
        std::hash::DefaultHasher::new(),
        std::hash::DefaultHasher::new(),
    );
    write(
        &super::super::seed_params(super::super::OpType::Finish3D.ordinal()),
        &mut now,
    );
    before.write(b"finish3d-links-retract-5837-descent-feed-8068");
    assert_ne!(now.finish(), before.finish());
}
