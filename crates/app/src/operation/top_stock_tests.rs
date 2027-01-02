use super::*;
use crate::geometry::{Point3, cube};

/// The tests' grids read through the seam, as production does.
fn prior_top_grid(region: &crate::geo2d::Region, dex: &super::Dexel) -> Option<f64> {
    crate::stock_sim::region_top(region, &crate::stock_sim::Columns::of_grid(dex))
}

fn patch(x0: f64, x1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(x0, 1.0),
            Point2::new(x1, 1.0),
            Point2::new(x1, 3.0),
            Point2::new(x0, 3.0),
        ])
        .expect("loop"),
    ])
    .expect("region")
}

#[test]
fn stock_top_is_local_and_disjoint_stock_is_silent() {
    let mut stock = cube(Point3::ZERO, Point3::new(5.0, 5.0, 4.0))
        .facets
        .to_vec();
    stock.extend(
        cube(Point3::new(10.0, 0.0, 0.0), Point3::new(15.0, 5.0, 20.0))
            .facets
            .iter()
            .copied(),
    );
    assert_eq!(raw_top(&patch(1.0, 3.0), &stock).expect("top"), Some(4.0));
    assert_eq!(
        raw_top(&patch(11.0, 13.0), &stock).expect("top"),
        Some(20.0)
    );
    assert_eq!(raw_top(&patch(6.0, 8.0), &stock).expect("top"), None);
}

#[test]
fn a_sloped_stock_cap_is_read_at_the_region_not_its_far_vertex() {
    let t = Triangle::new(
        Point3::ZERO,
        Point3::new(10.0, 0.0, 10.0),
        Point3::new(0.0, 10.0, 0.0),
    );
    let top = raw_top(&patch(1.0, 3.0), &[t])
        .expect("top")
        .expect("overlap");
    assert!((top - 3.0).abs() < 1e-6, "{top}");
}

#[test]
fn prior_credit_is_regional_and_partial_removal_keeps_the_highest_cell() {
    let mut dex = Dexel::block(0.0, 0.0, 20.0, 10.0, 10.0, 0.25).expect("grid");
    // A local pocket, not a globally faced block. Only this patch is clear.
    for iy in 0..dex.ny {
        for ix in 0..dex.nx {
            if dex.center(ix, iy).x < 8.0 {
                dex.lower(ix + iy * dex.nx, 5.0);
            }
        }
    }
    assert_eq!(prior_top_grid(&patch(2.0, 4.0), &dex), Some(5.0));
    assert_eq!(prior_top_grid(&patch(6.0, 10.0), &dex), Some(10.0));
    assert_eq!(prior_top_grid(&patch(30.0, 32.0), &dex), None);
}

#[test]
fn equal_or_higher_top_and_unknown_prior_are_handled_without_new_post_rules() {
    let stock = cube(Point3::ZERO, Point3::new(5.0, 5.0, 10.0)).facets;
    for top in [10.0, 12.0] {
        let mut path = Toolpath::new(Vec::new());
        note(
            &mut path,
            Some(top),
            &patch(1.0, 3.0),
            &stock,
            Some(&mut PriorCell::new(None)),
        );
        assert!(path.notes.is_empty());
    }
    let mut path = Toolpath::new(Vec::new());
    note(
        &mut path,
        Some(5.0),
        &patch(1.0, 3.0),
        &stock,
        Some(&mut PriorCell::new(None)),
    );
    assert_eq!(path.notes.len(), 1);
    assert!(path.notes[0].contains("Z10.000"));
}

#[test]
fn a_prior_with_no_finite_surface_is_unknown_not_clearance() {
    let mut dex = Dexel::block(0.0, 0.0, 5.0, 5.0, 10.0, 0.25).expect("grid");
    for k in 0..dex.nx * dex.ny {
        dex.lower(k, f64::NEG_INFINITY);
    }
    assert_eq!(prior_top_grid(&patch(1.0, 3.0), &dex), None);
}

/// #6555: both tops read the stock at the start through
/// `StockAtStart`, lowered by the grid the program ahead leaves.
#[test]
fn carried_and_remaining_tops_are_lowered_by_the_stock_at_start() {
    let stock = cube(Point3::ZERO, Point3::new(5.0, 5.0, 10.0)).facets.to_vec();
    let grid = || Dexel::block(0.0, 0.0, 5.0, 5.0, 7.0, 0.25).expect("grid");
    let mut cell = PriorCell::of_grids(Some(grid()), None);
    assert_eq!(carried(Some(5.0), &patch(1.0, 3.0), &stock, Some(&mut cell)), Some(7.0));
    assert_eq!(carried(Some(5.0), &patch(1.0, 3.0), &stock, None), Some(10.0));
    assert_eq!(remaining(&patch(1.0, 3.0), &stock, &mut cell), Some(7.0));
    let mut unknown = PriorCell::of_grids(None, None);
    assert_eq!(carried(Some(5.0), &patch(1.0, 3.0), &stock, Some(&mut unknown)), Some(10.0));
    assert_eq!(remaining(&patch(1.0, 3.0), &stock, &mut unknown), None);
}

#[test]
fn carried_over_reports_equal_steps_first_step() {
    use crate::operation::{Height, OpParams};
    let params = OpParams::Circular {
        center: Point2::new(0.0, 0.0), radius: 20.0, vault: true,
        pass_start: crate::machining2d::PassStart::Auto, stepover: 4.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0), retract_z: None, top_z: Height::fixed(20.0), bottom_z: Height::fixed(8.0),
        stepdown: 2.0, feed: 800.0, plunge_feed: 200.0, climb: true,
        entry: crate::machining3d::Entry3D::Plunge, helix_radius: 1.0,
        links: camcraft_motion::links::Links::PLANAR, tilt: None, picks: crate::path_picks::PathPicks::default(),
    };
    let equal = camcraft_motion::approach::Approach { stock_top: Some(23.0), equal_steps: true, ..Default::default() };
    let got_eq = carried_over(&params, Some(20.0), &equal);
    assert_eq!(got_eq, (Some(23.0), 1.5));
    let mut path_eq = Toolpath::new(Vec::new());
    carried_note(&mut path_eq, Some(20.0), got_eq);
    assert!(path_eq.notes[0].contains("the first level engages 1.500 mm"), "{:?}", path_eq.notes);
    let rem = camcraft_motion::approach::Approach { equal_steps: false, ..equal };
    let got_rem = carried_over(&params, Some(20.0), &rem);
    assert_eq!(got_rem, (Some(23.0), 2.0));
    let mut path_rem = Toolpath::new(Vec::new());
    carried_note(&mut path_rem, Some(20.0), got_rem);
    assert!(path_rem.notes[0].contains("the first level engages 2.000 mm"), "{:?}", path_rem.notes);
}
