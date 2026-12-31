//! Multi-chain DXF sketch wear-compensation limit pins (#9911):
//! 1. Two close sided open chains tighten the stated wear limit against each other.
//! 2. A closed outer loop with a rib loop beside its G41 lead straight tightens
//!    the stated wear limit both when grouped naturally and when ungrouped.
//!
//! Gate map (M4.4): covers app::operation (contour_sketch, contour_sketch_open),
//! motion::machining2d (contour_comp_wear_gap, contour_comp_wear_bvh).
//! Provenance: synthetic ASCII DXF geometry; RS-274 / ISO 6983 G41/G42.

use super::*;
use camcraft_app::geo2d::Point2;
use camcraft_app::path_picks::PathPick;

fn wear_limit_notes(notes: &[String]) -> Vec<f64> {
    notes
        .iter()
        .filter(|n| n.contains("wear compensation: leads, stands, wall gaps, and arcs hold up to"))
        .map(|n| {
            n.split("hold up to ")
                .nth(1)
                .and_then(|s| s.split(" mm").next())
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or_else(|| panic!("malformed wear note: {n}"))
        })
        .collect()
}

fn dxf_wrap(entities: &str) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n"
    )
}

#[test]
fn two_close_open_dxf_chains_tighten_stated_wear_limit() {
    // SHOULD-FIX 1 (#9911): y = 80 (X10..60, Left -> Y = 83.0) and a second chain 6.2 mm above
    // at y = 86.2 (X30..40, Left -> Y = 89.2), 6 mm mill, Wear, Arc 1.0, ext 1.0.
    // Chain 1's ride passes 3.200 mm below Chain 2 (free gap 0.200 mm -> max safe D = 0.100 mm,
    // note ~0.097 mm, NOT 0.997 mm). Moving Chain 2 to y = 88.2 restores ~0.997 mm.
    for (tag, y2, expect_lo, expect_hi) in [
        ("close-6.2mm", 86.2, 0.090, 0.100),
        ("wide-8.2mm", 88.2, 0.990, 1.000),
    ] {
        let ents = format!(
            "0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n10\n20\n80\n10\n60\n20\n80\n\
             0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n30\n20\n{y2}\n10\n40\n20\n{y2}\n"
        );
        let dir = tmp_dir(&format!("wear-open-pair-{tag}"));
        let world = new_world();
        let mut history = History::default();
        let shape = StockShape::Box { dx: 120.0, dy: 120.0, dz: 20.0 };
        run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "stock");
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("6 mm tool");
        run(&world, &mut history, AddTool::new(&world, "EM6", tool), "tool");
        let dxf = write_dxf(&dir, "pair.dxf", &dxf_wrap(&ents));
        run(&world, &mut history, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()), "import");
        let (_, sk) = sketch::find(&world, "pair").expect("sketch");
        let mut chains: Vec<(ChainId, f64)> = sk
            .data
            .chains()
            .all()
            .map(|c| {
                let y = c.sample(0.1).first().map(|p| p.y).unwrap_or(0.0);
                (c.id(), y)
            })
            .collect();
        chains.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(chains.len(), 2, "{tag}: expected 2 chains");

        let mut params = stock_contour_params();
        if let OpParams::Contour { top_z, bottom_z, stepdown, lead, links, chain_overrides, .. } = &mut params {
            *top_z = Height::fixed(20.0);
            *bottom_z = Height::fixed(18.0);
            *stepdown = 2.0;
            *lead = Lead::Arc { radius: 1.0 };
            links.approach.ext_in = 1.0;
            links.approach.ext_out = 1.0;
            links.approach.compensation = Compensation::Wear;
            *chain_overrides = vec![
                ChainOverride { entity: "pair".into(), chain: chains[0].0, side: Some(ChainSide::Left), reverse: false },
                ChainOverride { entity: "pair".into(), chain: chains[1].0, side: Some(ChainSide::Left), reverse: false },
            ];
        }
        let picks: Vec<GeoSel> = chains
            .iter()
            .map(|&(chain, _)| GeoSel { entity: "pair".into(), feature: FeatureSel::SketchChain(chain) })
            .collect();
        run(&world, &mut history, CreateOperation::new(&world, "Pair", "EM6", SrcRef::Selection(picks), params), "create");
        run(&world, &mut history, GenerateOperation::new(&world, "Pair"), "gen");
        let op_e = model::find_by_name(&world, "Pair").expect("op");
        let cache = model::toolpath_of(&world, &op_e).expect("cache");
        let lims = wear_limit_notes(&cache.path.notes);
        assert_eq!(lims.len(), 1, "{tag}: expected 1 unified wear-limit note: {:?}", cache.path.notes);
        assert!((expect_lo..=expect_hi).contains(&lims[0]), "{tag}: expected [{expect_lo}, {expect_hi}], got {}", lims[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn closed_dxf_outside_loop_with_rib_beside_lead_tightens_wear_limit() {
    // BLOCKER DXF app pin (#9911):
    // 1. Grouped natural loops: 60 x 40 outer loop (X20..80, Y30..70) + 10 x 1.5 rib loop
    //    (X54.03..64.03, Y24.5..26.0) beside the picked (50, 30) Arc 1.0 ext 3.0 G41 straight -> ~0.057 mm.
    // 2. Ungrouped loops (per-chain Outside override): two 20 x 20 blocks 6.5 mm apart with a 6 mm
    //    mill -> cross-chain tightening drops wear limit from ~0.997 mm to ~0.247 mm.
    let rib_ents = "\
        0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n20\n20\n30\n10\n80\n20\n30\n10\n80\n20\n70\n10\n20\n20\n70\n\
        0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n54.03\n20\n24.5\n10\n64.03\n20\n24.5\n10\n64.03\n20\n26.0\n10\n54.03\n20\n26.0\n";
    let pair_ents = "\
        0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n20\n20\n30\n10\n40\n20\n30\n10\n40\n20\n50\n10\n20\n20\n50\n\
        0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n46.5\n20\n30\n10\n66.5\n20\n30\n10\n66.5\n20\n50\n10\n46.5\n20\n50\n";
    for (tag, ents, force_ungrouped, pick_start, lo, hi) in [
        ("grouped-rib", rib_ents, false, Some(Point2::new(50.0, 30.0)), 0.045, 0.065),
        ("ungrouped-6.5mm", pair_ents, true, None, 0.240, 0.250),
    ] {
        let dir = tmp_dir(&format!("wear-closed-{tag}"));
        let world = new_world();
        let mut history = History::default();
        let shape = StockShape::Box { dx: 120.0, dy: 100.0, dz: 20.0 };
        run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "stock");
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("6 mm tool");
        run(&world, &mut history, AddTool::new(&world, "EM6", tool), "tool");
        let dxf = write_dxf(&dir, "rib.dxf", &dxf_wrap(ents));
        run(&world, &mut history, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()), "import");
        let (_, sk) = sketch::find(&world, "rib").expect("sketch");
        let chains: Vec<ChainId> = sk.data.chains().all().map(|c| c.id()).collect();
        assert_eq!(chains.len(), 2, "{tag}: expected 2 closed chains");

        let mut params = stock_contour_params();
        if let OpParams::Contour { top_z, bottom_z, stepdown, lead, links, picks, chain_overrides, .. } = &mut params {
            *top_z = Height::fixed(20.0);
            *bottom_z = Height::fixed(18.0);
            *stepdown = 2.0;
            *lead = Lead::Arc { radius: 1.0 };
            links.approach.ext_in = 3.0;
            links.approach.ext_out = 3.0;
            links.approach.compensation = Compensation::Wear;
            if let Some(pt) = pick_start {
                picks.start = vec![PathPick::xy(pt)];
            }
            if force_ungrouped {
                *chain_overrides = vec![ChainOverride {
                    entity: "rib".into(),
                    chain: chains[0],
                    side: Some(ChainSide::Outside),
                    reverse: false,
                }];
            }
        }
        let sel_picks: Vec<GeoSel> = chains
            .iter()
            .map(|&chain| GeoSel { entity: "rib".into(), feature: FeatureSel::SketchChain(chain) })
            .collect();
        run(&world, &mut history, CreateOperation::new(&world, "RibOp", "EM6", SrcRef::Selection(sel_picks), params), "create");
        run(&world, &mut history, GenerateOperation::new(&world, "RibOp"), "gen");
        let op_e = model::find_by_name(&world, "RibOp").expect("op");
        let cache = model::toolpath_of(&world, &op_e).expect("cache");
        let lims = wear_limit_notes(&cache.path.notes);
        assert_eq!(lims.len(), 1, "{tag}: expected 1 wear-limit note: {:?}", cache.path.notes);
        assert!((lo..=hi).contains(&lims[0]), "{tag}: expected wear limit in [{lo}, {hi}], got {}", lims[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
