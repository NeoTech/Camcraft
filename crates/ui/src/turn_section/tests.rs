//! Provenance: synthetic sections through the simulator's own field stock.
//! Gate map: covers ui::turn_section.

use super::*;
use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::geometry::Point3;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::{Backend, FIELD_BAND, SdfField, SdfTool, Stock};

fn view(stock: Stock) -> FieldView {
    FieldView { cell: stock.cell(), stock, target: None, target_note: None, tol: 0.01, packed: None }
}

fn cylinder() -> FieldView {
    let bar = StockShape::Cylinder { diameter: 12.0, height: 8.0 };
    view(Stock::from_shape(Backend::Field { band: FIELD_BAND }, &bar, 0.25).expect("round blank"))
}

fn plunge(view: &mut FieldView, x: f64, radius: f64, z: f64) {
    let Stock::Field(f) = &mut view.stock else { panic!("expected a field") };
    let path = Move {
        from: Point3::new(x, 0.0, 9.0),
        to: Point3::new(x, 0.0, z),
        kind: MoveKind::Feed,
        feed: Some(100.0),
        arc: None,
        rotary: None,
        axis: None,
    };
    f.subtract(&path, &SdfTool::Flat { r: radius, flank: 15.0 }, 0.01).expect("cut");
}

fn solid(s: &Section, z: f64, r: f64) -> bool {
    s.spans.iter().any(|p| p.z[0] <= z && z < p.z[1] && p.radial[0] <= r && r < p.radial[1])
}

#[test]
fn section_cache_keys_on_the_publication_plane_and_center() {
    use std::sync::Arc;
    let mut samples = crate::play_inspect::Samples::default();
    let blank = Arc::new(cylinder());
    let a = samples.get(&blank, [0.; 2], Meridian::X).unwrap();
    let b = samples.get(&blank, [0.; 2], Meridian::X).unwrap();
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(samples.builds, 1);
    samples.get(&blank, [0.; 2], Meridian::Y).unwrap();
    samples.get(&blank, [0., 1.], Meridian::Y).unwrap();
    let mut cut = cylinder();
    plunge(&mut cut, 0., 2., -1.);
    let step = samples.get(&Arc::new(cut), [0., 1.], Meridian::Y).unwrap();
    assert_eq!(samples.builds, 4);
    assert!(!solid(&step, 3., -1.));
}

#[test]
fn the_bore_and_its_step_appear_in_both_halves_at_the_current_cut() {
    let mut v = cylinder();
    let first = sample(&v, [0.0; 2], Meridian::X).expect("blank");
    assert_eq!(first.z, [0.0, 8.0]);
    assert_eq!(first.radial, [-6.0, 6.0]);
    assert_eq!((first.cell_mm, first.pitch_mm), (0.25, 0.25));
    assert!(solid(&first, 3.0, 0.0));
    plunge(&mut v, 0.0, 1.5, -1.0);
    let drilled = sample(&v, [0.0; 2], Meridian::X).expect("bore");
    assert!(!solid(&drilled, 3.0, 0.0));
    assert!(solid(&drilled, 6.0, 2.0));
    plunge(&mut v, 0.0, 3.0, 4.0);
    for plane in [Meridian::X, Meridian::Y] {
        let stepped = sample(&v, [0.0; 2], plane).expect("stepped bore");
        for side in [-1.0, 1.0] {
            assert!(solid(&stepped, 2.0, side * 2.0));
            assert!(!solid(&stepped, 6.0, side * 2.0));
            assert!(solid(&stepped, 6.0, side * 4.0));
        }
        assert_eq!(stepped, sample(&v, [0.0; 2], plane).expect("deterministic"));
    }
}

#[test]
fn a_local_pocket_is_neither_mirrored_nor_revolved_into_the_other_section() {
    let mut v = cylinder();
    plunge(&mut v, 3.0, 1.0, 4.0);
    let x = sample(&v, [0.0; 2], Meridian::X).expect("XZ");
    let y = sample(&v, [0.0; 2], Meridian::Y).expect("YZ");
    assert!(!solid(&x, 6.0, 3.0));
    assert!(solid(&x, 6.0, -3.0));
    assert!(solid(&x, 2.0, 3.0));
    assert!(solid(&y, 6.0, 3.0));
    let shifted = sample(&v, [3.0, 0.0], Meridian::Y).expect("YZ through the pocket");
    assert!(!solid(&shifted, 6.0, 0.0));
    assert!(solid(&shifted, 6.0, 2.0));
}

#[test]
fn world_z_and_offset_spindle_keep_their_sign_and_blank_limits() {
    let f = SdfField::from_box(Point3::new(6.0, 2.0, -8.0), Point3::new(12.0, 6.0, 1.0), 0.25, FIELD_BAND).expect("box");
    let v = view(Stock::Field(f));
    let x = sample(&v, [8.0, 4.0], Meridian::X).expect("offset axis");
    assert_eq!(x.z, [-8.0, 1.0]);
    assert_eq!(x.radial, [-4.0, 4.0]);
    assert_eq!(x.spans, [Span { z: [-8.0, 1.0], radial: [-2.0, 4.0] }]);
    let empty = sample(&v, [8.0, -4.0], Meridian::X).expect("outside the blank");
    assert!(empty.spans.is_empty());
}

#[test]
fn invalid_axes_cells_or_a_top_only_stock_cannot_supply_a_slice() {
    let mut v = cylinder();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(sample(&v, [bad, 0.0], Meridian::Y).is_none());
        assert!(sample(&v, [0.0, bad], Meridian::Y).is_none());
    }
    v.cell = 0.0;
    assert!(sample(&v, [0.0; 2], Meridian::X).is_none());
    let blank = StockShape::Box { dx: 4.0, dy: 2.0, dz: 1.0 };
    let columns = view(Stock::from_shape(Backend::Column, &blank, 0.25).expect("columns"));
    assert!(sample(&columns, [0.0; 2], Meridian::Y).is_none());
}

#[test]
fn clipped_edges_preserve_a_partial_cell_on_each_side_of_world_zero() {
    assert_eq!(edges([-1.3, 0.2], 0.5).expect("valid"), [-1.3, -1.0, -0.5, 0.0, 0.2]);
    assert!(edges([-1e9, 1e9], 0.5).is_none());
    assert!(edges([0.0, 1.0], 0.0).is_none());
    assert!(edges([5.0, 5.0], 0.2).is_none());
}

#[test]
fn long_stock_discloses_the_coarser_sample_pitch_without_moving_its_ends() {
    let f = SdfField::from_box(Point3::new(-1.0, -1.0, -60.0), Point3::new(1.0, 1.0, 4.0), 0.125, FIELD_BAND).expect("long box");
    let s = sample(&view(Stock::Field(f)), [0.0; 2], Meridian::Y).expect("coarsened");
    assert_eq!((s.cell_mm, s.pitch_mm), (0.125, 0.375));
    assert_eq!(s.spans, [Span { z: [-60.0, 4.0], radial: [-1.0, 1.0] }]);
    assert!(edges(s.z, s.pitch_mm).expect("samples").len() <= SIDE + 3);
}
