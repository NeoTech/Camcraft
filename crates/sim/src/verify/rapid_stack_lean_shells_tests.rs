//! #9746: separate closed outward shells in raw stock are each bounded by
//! their own facets in law (d7) and law (d6), instead of collapsing to the
//! highest body across the whole stock. An open shell still falls back to
//! `stock_top_z`.
//! Provenance: issue #9746.

use super::*;
use crate::verify::rapid_stack::{rapid_stack_hits, rapid_stack_suspects};

fn rect_loop(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .expect("loop")
}

/// Ball D6, flute 30, holder D44 x 25. Tilted 60 deg from upright, the
/// holder's lowest rim sits 30*cos(60) - 22*sin(60) = -4.053 mm below the tip.
fn ball_d6() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 3.0,
        flute_len: 30.0,
        shank_radius: 3.0,
        shank_len: 0.0,
        holder_radius: 22.0,
        holder_len: 25.0,
    }
}

fn multi_body_stock(rib_top: f64, far_block: Option<f64>, drop_one_facet: bool) -> (Vec<Triangle>, Region, f64) {
    let mut facets = Vec::new();
    let mut top = 25.0_f64.max(rib_top);
    let mut add = |x0: f64, y0: f64, x1: f64, y1: f64, z1: f64| {
        facets.extend(cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, z1)).facets.iter().copied());
        top = top.max(z1);
    };
    add(-40.0, -50.0, -20.0, 50.0, 25.0);
    add(20.0, -50.0, 40.0, 50.0, 25.0);
    add(-5.0, -50.0, 5.0, 50.0, rib_top);
    if let Some(z) = far_block {
        add(120.0, -50.0, 140.0, 50.0, z);
    }
    if drop_one_facet {
        facets.pop();
    }
    let outline = Region::new(vec![rect_loop(-50.0, -55.0, 150.0, 55.0)]).expect("region");
    (facets, outline, top)
}

#[test]
fn leaning_rapid_clears_rib_beside_taller_far_body_and_hits_tall_rib() {
    let t = ball_d6();
    // At Z38, lean 60 deg: holder low rim is at Z33.947 (over rib 32.8, under far block 35.5 and tall rib 36.0).
    let path = Toolpath::new(vec![go(MoveKind::Rapid, (-30.0, 0.0, 38.0), (30.0, 0.0, 38.0), lean(60.0))]);
    let run = |rib_top: f64, far_block: Option<f64>, open: bool| {
        let (solid, outline, top) = multi_body_stock(rib_top, far_block, open);
        let cx = VerifyContext {
            stock: Some(&outline),
            region: &outline,
            tool: &t,
            mode: Mode::Boundary,
            stock_top_z: top,
            clearance_z: 50.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            ..Default::default()
        };
        let stock = StandingStock { solid: Some(&solid), outline: Some(&outline), facets: Some(&solid), prior: None };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        w
    };

    assert_eq!(run(32.8, None, false), vec![], "rib 32.8 alone clears");
    assert_eq!(run(32.8, Some(35.5), false), vec![], "far block 35.5 100 mm away does not refuse the link");
    assert_eq!(run(36.0, Some(35.5), false), hit(0), "rib 36.0 hits the holder rim");
    assert_eq!(run(32.8, Some(35.5), true), hit(0), "an open shell still falls back to stock_top_z");
}

#[test]
fn law_d6_upright_rapid_clears_rib_beside_taller_far_body_and_hits_tall_rib() {
    // Holder starts at Z = tip + 12. With tip Z22, holder bottom is Z34 (over rib 32.8, under far block 35.5).
    let t = tool(44.0);
    let path = Toolpath::new(vec![go(MoveKind::Rapid, (-30.0, 0.0, 22.0), (30.0, 0.0, 22.0), None)]);
    let run = |rib_top: f64, far_block: Option<f64>| {
        let (solid, outline, top) = multi_body_stock(rib_top, far_block, false);
        let cx = VerifyContext {
            stock: Some(&outline),
            region: &outline,
            tool: &t,
            mode: Mode::Boundary,
            stock_top_z: top,
            clearance_z: 50.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            ..Default::default()
        };
        let stock = StandingStock { solid: Some(&solid), outline: Some(&outline), facets: Some(&solid), prior: None };
        let mut w = Vec::new();
        rapid_stack_hits(&path, &cx, &[], &rapid_stack_suspects(&path, &cx, Some(&solid)), &stock, &mut w);
        w
    };

    assert_eq!(run(32.8, Some(35.5)), vec![], "d6: far block 35.5 does not refuse the link");
    assert_eq!(run(36.0, Some(35.5)), hit(0), "d6: rib 36.0 hits the holder");
}
