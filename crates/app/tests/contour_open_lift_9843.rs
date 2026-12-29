//! #9843: a 2D Contour on an open run (part edges, open sketch chain with or
//! without a side) with Retract or Keep down links lifts between levels above
//! stock standing over the retract plane (capped at clearance), so no
//! `RapidInStock` holds the post. When stock stands under the retract plane,
//! the rapid across stays at the retract plane.
//! Provenance: synthetic L-runs matching issue #9843; no vendor material.

mod area_support;

use area_support::*;
use camcraft_app::commands::{DxfOptions, GenerateOperation, ImportDxf};
use camcraft_app::links::Link;
use camcraft_app::posting;
use camcraft_app::verify::Warning;

const L_DXF: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
0\nLWPOLYLINE\n8\nopen_l\n90\n3\n70\n0\n\
10\n-20\n20\n20\n\
10\n20\n20\n20\n\
10\n20\n20\n-20\n\
0\nENDSEC\n0\nEOF\n";

fn open_params(level: Link, side: Side, retract: f64, clearance: f64) -> OpParams {
    let mut p = contour(10.0, 0.0, side);
    if let OpParams::Contour { stepdown, retract_z, clearance_z, links, .. } = &mut p {
        *stepdown = 4.0;
        *retract_z = Height::fixed(retract);
        *clearance_z = Height::fixed(clearance);
        links.level = level;
        links.approach.plunge_height = 2.0;
    }
    p
}

fn between_level_rapids(path: &Toolpath) -> Vec<f64> {
    let mut seen_feed = false;
    let mut zs = Vec::new();
    for m in &path.moves {
        if m.kind != MoveKind::Rapid {
            seen_feed = true;
            continue;
        }
        let lateral = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6;
        if seen_feed && lateral {
            zs.push(m.from.z.min(m.to.z));
        }
    }
    zs
}

fn set_stock_top(world: &World, h: &mut History, top: f64) {
    let shape = StockShape::Box { dx: 60.0, dy: 60.0, dz: top };
    h.execute(world, SetStock::new(world, shape, Location::default()).expect("stock"));
}

fn run_and_check(world: &World, h: &mut History, src: SrcRef, level: Link, side: Side, stock_top: f64, expected_z: f64) {
    set_stock_top(world, h, stock_top);
    let p = open_params(level, side, 12.0, 25.0);
    h.execute(world, CreateOperation::new(world, "C1", TOOL, src, p).expect("create"));
    h.execute(world, GenerateOperation::new(world, "C1").expect("generate"));
    let e = model::find_by_name(world, "C1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("toolpath");
    assert!(
        !tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
        "stock {stock_top} {level:?} {side:?}: unexpected RapidInStock: {:?}",
        tp.warnings
    );
    let zs = between_level_rapids(&tp.path);
    assert!(!zs.is_empty(), "stock {stock_top} {level:?} {side:?}: expected between-level lateral rapids");
    for z in zs {
        assert!((z - expected_z).abs() < 1e-6, "stock {stock_top} {level:?} {side:?}: expected rapid Z {expected_z}, got {z}");
    }
    posting::post_setup_unwritten(world).expect("program must post cleanly");
}

#[test]
fn open_part_edges_lift_above_stock_for_retract_and_keep_down() {
    for (stock_top, expected_z) in [(17.0, 19.0), (10.0, 12.0)] {
        for level in [Link::Retract, Link::KeepDown] {
            let world = block_world();
            let mut h = History::default();
            let mut picks = pick("part", rim_edge(&world, |q| (q[1] - 20.0).abs() < 1e-9));
            picks.extend(pick("part", rim_edge(&world, |q| (q[0] - 20.0).abs() < 1e-9)));
            run_and_check(&world, &mut h, SrcRef::Selection(picks), level, Side::Outside, stock_top, expected_z);
        }
    }
}

#[test]
fn open_sketch_chain_sided_and_centerline_lift_above_stock() {
    for (stock_top, expected_z) in [(17.0, 19.0), (10.0, 12.0)] {
        for level in [Link::Retract, Link::KeepDown] {
            for chain_side in [None, Some(ChainSide::Left), Some(ChainSide::Right)] {
                let world = new_world();
                let mut h = History::default();
                let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
                h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
                set_stock_top(&world, &mut h, stock_top);
                let dxf = ImportDxf::from_bytes(&world, None, "l.dxf", L_DXF, &DxfOptions::default()).expect("dxf");
                h.execute(&world, dxf);
                let (_, sk) = camcraft_app::sketch::find(&world, "l").expect("l sketch");
                let chain = sk.data.chains().by_layer("open_l")[0].id();
                let src = SrcRef::Selection(vec![GeoSel { entity: "l".into(), feature: FeatureSel::SketchChain(chain) }]);
                let mut p = open_params(level, Side::Auto, 12.0, 25.0);
                if let (Some(cs), OpParams::Contour { chain_overrides, .. }) = (chain_side, &mut p) {
                    chain_overrides.push(operation::ChainOverride { entity: "l".into(), chain, side: Some(cs), reverse: false });
                }
                h.execute(&world, CreateOperation::new(&world, "C1", TOOL, src, p).expect("create"));
                h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
                let e = model::find_by_name(&world, "C1").expect("op");
                let tp = model::toolpath_of(&world, &e).expect("toolpath");
                assert!(
                    !tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
                    "stock {stock_top} {level:?} {chain_side:?}: unexpected RapidInStock: {:?}",
                    tp.warnings
                );
                let zs = between_level_rapids(&tp.path);
                assert!(!zs.is_empty(), "stock {stock_top} {level:?} {chain_side:?}: expected between-level lateral rapids");
                for z in zs {
                    assert!((z - expected_z).abs() < 1e-6, "stock {stock_top} {level:?} {chain_side:?}: expected rapid Z {expected_z}, got {z}");
                }
                posting::post_setup_unwritten(&world).expect("program must post cleanly");
            }
        }
    }
}
