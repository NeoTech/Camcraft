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

#[test]
fn open_outside_corner_dxf_keeps_full_wear_limit() {
    // SHOULD-FIX 1 (#9911): open chains rolling round 90 deg and 120 deg outside corners,
    // 6 mm mill, Wear, Arc 1.0, ext 1.0. Both polygonal chords (tol = 0.005) and fitted
    // corner arcs (tol = 0.01) keep ~0.997 mm (never 0.000 mm) on outside and inside sides.
    let corner90 = "0\nLWPOLYLINE\n8\n0\n90\n3\n70\n0\n10\n30\n20\n60\n10\n30\n20\n30\n10\n80\n20\n30\n";
    let corner120 = "0\nLWPOLYLINE\n8\n0\n90\n3\n70\n0\n10\n30\n20\n60\n10\n30\n20\n30\n10\n55.98\n20\n45\n";
    for (tag, ents, side, tol) in [
        ("outside-90-chords", corner90, ChainSide::Right, 0.005),
        ("outside-90-arc", corner90, ChainSide::Right, 0.01),
        ("inside-90", corner90, ChainSide::Left, 0.005),
        ("outside-120-chords", corner120, ChainSide::Right, 0.005),
        ("outside-120-arc", corner120, ChainSide::Right, 0.01),
    ] {
        let dir = tmp_dir(&format!("wear-open-corner-{tag}"));
        let world = new_world();
        let mut history = History::default();
        let shape = StockShape::Box { dx: 120.0, dy: 100.0, dz: 20.0 };
        run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "stock");
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("6 mm tool");
        run(&world, &mut history, AddTool::new(&world, "EM6", tool), "tool");
        let dxf = write_dxf(&dir, "corner.dxf", &dxf_wrap(ents));
        run(&world, &mut history, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()), "import");
        let (_, sk) = sketch::find(&world, "corner").expect("sketch");
        let chain = sk.data.chains().all().next().expect("open chain").id();
        let mut params = stock_contour_params();
        if let OpParams::Contour { top_z, bottom_z, stepdown, lead, tolerance, links, chain_overrides, .. } = &mut params {
            *top_z = Height::fixed(20.0);
            *bottom_z = Height::fixed(18.0);
            *stepdown = 2.0;
            *lead = Lead::Arc { radius: 1.0 };
            *tolerance = tol;
            links.approach.ext_in = 1.0;
            links.approach.ext_out = 1.0;
            links.approach.compensation = Compensation::Wear;
            *chain_overrides = vec![ChainOverride { entity: "corner".into(), chain, side: Some(side), reverse: false }];
        }
        let picks = vec![GeoSel { entity: "corner".into(), feature: FeatureSel::SketchChain(chain) }];
        run(&world, &mut history, CreateOperation::new(&world, "Corner", "EM6", SrcRef::Selection(picks), params), "create");
        run(&world, &mut history, GenerateOperation::new(&world, "Corner"), "gen");
        let op_e = model::find_by_name(&world, "Corner").expect("op");
        let cache = model::toolpath_of(&world, &op_e).expect("cache");
        let lims = wear_limit_notes(&cache.path.notes);
        assert_eq!(lims.len(), 1, "{tag}: expected 1 wear note: {:?}", cache.path.notes);
        assert!((0.990..=1.000).contains(&lims[0]), "{tag}: expected ~0.997 mm, got {}", lims[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn grouped_closed_dxf_tightens_against_open_wall_and_ungrouped_closed_unifies_notes() {
    // 1. Kills contour_sketch_open.rs:142 (grouped closed loops tightened against open walls):
    //    two naturally grouped 20 x 20 squares in a closed-only sketch (grp.dxf, Auto -> Outside,
    //    valid under #9675) plus a sided open chain in a second sketch (open.dxf) at y = 36.2
    //    (Left, +Y away from squares -> 0.997 mm). Tightening grouped closed loops against
    //    walls.open drops the unified limit to ~0.097 mm.
    let closed_ents = "\
        0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n10\n20\n10\n10\n30\n20\n10\n10\n30\n20\n30\n10\n10\n20\n30\n\
        0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n60\n20\n10\n10\n80\n20\n10\n10\n80\n20\n30\n10\n60\n20\n30\n";
    let open_ents = "0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n10\n20\n36.2\n10\n30\n20\n36.2\n";
    let dir = tmp_dir("wear-grp-closed-vs-open");
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 120.0, dy: 100.0, dz: 20.0 };
    run(&world, &mut history, SetStock::new(&world, shape.clone(), Location::default()), "stock");
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("6 mm tool");
    run(&world, &mut history, AddTool::new(&world, "EM6", tool.clone()), "tool");
    let dxf_c = write_dxf(&dir, "grp.dxf", &dxf_wrap(closed_ents));
    let dxf_o = write_dxf(&dir, "open.dxf", &dxf_wrap(open_ents));
    run(&world, &mut history, ImportDxf::new(&world, None, &dxf_c, &DxfOptions::default()), "import closed");
    run(&world, &mut history, ImportDxf::new(&world, None, &dxf_o, &DxfOptions::default()), "import open");
    let (_, sk_c) = sketch::find(&world, "grp").expect("closed sketch");
    let (_, sk_o) = sketch::find(&world, "open").expect("open sketch");
    let open_id = sk_o.data.chains().all().next().expect("open").id();
    let mut picks: Vec<GeoSel> = sk_c
        .data
        .chains()
        .all()
        .map(|c| GeoSel { entity: "grp".into(), feature: FeatureSel::SketchChain(c.id()) })
        .collect();
    picks.push(GeoSel { entity: "open".into(), feature: FeatureSel::SketchChain(open_id) });
    let mut params = stock_contour_params();
    if let OpParams::Contour { top_z, bottom_z, stepdown, lead, links, chain_overrides, .. } = &mut params {
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(18.0);
        *stepdown = 2.0;
        *lead = Lead::Arc { radius: 1.0 };
        links.approach.ext_in = 1.0;
        links.approach.ext_out = 1.0;
        links.approach.compensation = Compensation::Wear;
        *chain_overrides = vec![ChainOverride { entity: "open".into(), chain: open_id, side: Some(ChainSide::Left), reverse: false }];
    }
    run(&world, &mut history, CreateOperation::new(&world, "Grp", "EM6", SrcRef::Selection(picks), params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Grp"), "gen");
    let op_e = model::find_by_name(&world, "Grp").expect("op");
    let cache = model::toolpath_of(&world, &op_e).expect("cache");
    let lims = wear_limit_notes(&cache.path.notes);
    assert_eq!(lims.len(), 1, "grouped closed + open must unify to 1 note: {:?}", cache.path.notes);
    assert!((0.090..=0.100).contains(&lims[0]), "grouped closed loops must tighten against open chain to ~0.097 mm, got {}", lims[0]);
    let _ = std::fs::remove_dir_all(&dir);

    // 2. Kills contour_sketch_open.rs:149 (adopt_closed note unification with zero open chains):
    //    two ungrouped closed chains (20 x 20 Outside -> 0.397 mm; 7.5 mm bore Inside -> ~0.344 mm)
    //    with Arc 0.4, ext 0.4 must emit ONE unified wear-limit note carrying ~0.344 mm.
    let uni_ents = "\
        0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n10\n20\n10\n10\n30\n20\n10\n10\n30\n20\n30\n10\n10\n20\n30\n\
        0\nCIRCLE\n8\n0\n10\n80\n20\n30\n40\n3.75\n";
    let dir2 = tmp_dir("wear-ungrouped-closed-unify");
    let world2 = new_world();
    let mut history2 = History::default();
    run(&world2, &mut history2, SetStock::new(&world2, shape, Location::default()), "stock");
    run(&world2, &mut history2, AddTool::new(&world2, "EM6", tool), "tool");
    let dxf2 = write_dxf(&dir2, "uni.dxf", &dxf_wrap(uni_ents));
    run(&world2, &mut history2, ImportDxf::new(&world2, None, &dxf2, &DxfOptions::default()), "import");
    let (_, sk2) = sketch::find(&world2, "uni").expect("sketch");
    let mut closed: Vec<(ChainId, f64)> = sk2
        .data
        .chains()
        .all()
        .map(|c| (c.id(), c.sample(0.1).first().map(|p| p.x).unwrap_or(0.0)))
        .collect();
    closed.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(closed.len(), 2);
    let picks2: Vec<GeoSel> = closed
        .iter()
        .map(|&(id, _)| GeoSel { entity: "uni".into(), feature: FeatureSel::SketchChain(id) })
        .collect();
    let mut params2 = stock_contour_params();
    if let OpParams::Contour { top_z, bottom_z, stepdown, lead, links, chain_overrides, .. } = &mut params2 {
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(18.0);
        *stepdown = 2.0;
        *lead = Lead::Arc { radius: 0.4 };
        links.approach.ext_in = 0.4;
        links.approach.ext_out = 0.4;
        links.approach.compensation = Compensation::Wear;
        *chain_overrides = vec![
            ChainOverride { entity: "uni".into(), chain: closed[0].0, side: Some(ChainSide::Outside), reverse: false },
            ChainOverride { entity: "uni".into(), chain: closed[1].0, side: Some(ChainSide::Inside), reverse: false },
        ];
    }
    run(&world2, &mut history2, CreateOperation::new(&world2, "Uni", "EM6", SrcRef::Selection(picks2), params2), "create");
    run(&world2, &mut history2, GenerateOperation::new(&world2, "Uni"), "gen");
    let op_e2 = model::find_by_name(&world2, "Uni").expect("op");
    let cache2 = model::toolpath_of(&world2, &op_e2).expect("cache");
    let lims2 = wear_limit_notes(&cache2.path.notes);
    assert_eq!(lims2.len(), 1, "two ungrouped closed chains must unify to 1 note: {:?}", cache2.path.notes);
    assert!((0.330..=0.355).contains(&lims2[0]), "7.5 mm bore (~0.344 mm) must win over 0.397 mm square, got {}", lims2[0]);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn open_stair_chain_dxf_keeps_full_wear_limit_on_both_sides() {
    // SHOULD-FIX 2 (#9911): open stair chain (0,0)->(10,0)->(10,0.3)->(20,0.3)->(20,0.6)->(30,0.6),
    // 6 mm mill, Wear, both Left and Right sides, both Arc 0.4 ext 0.3 (~0.297) and Arc 1.5 ext 0.5 (~0.497).
    let stair = "0\nLWPOLYLINE\n8\n0\n90\n6\n70\n0\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n0.3\n10\n20\n20\n0.3\n10\n20\n20\n0.6\n10\n30\n20\n0.6\n";
    for (tag, side, rad, ext, lo, hi) in [
        ("left-0.3", ChainSide::Left, 0.4, 0.3, 0.290, 0.300),
        ("right-0.3", ChainSide::Right, 0.4, 0.3, 0.290, 0.300),
        ("left-0.5", ChainSide::Left, 1.5, 0.5, 0.490, 0.500),
        ("right-0.5", ChainSide::Right, 1.5, 0.5, 0.490, 0.500),
    ] {
        let dir = tmp_dir(&format!("wear-stair-{tag}"));
        let world = new_world();
        let mut history = History::default();
        let shape = StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 };
        run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "stock");
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("6 mm tool");
        run(&world, &mut history, AddTool::new(&world, "EM6", tool), "tool");
        let dxf = write_dxf(&dir, "stair.dxf", &dxf_wrap(stair));
        run(&world, &mut history, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()), "import");
        let (_, sk) = sketch::find(&world, "stair").expect("sketch");
        let chain = sk.data.chains().all().next().expect("stair chain").id();
        let mut params = stock_contour_params();
        if let OpParams::Contour { top_z, bottom_z, stepdown, lead, links, chain_overrides, .. } = &mut params {
            *top_z = Height::fixed(20.0);
            *bottom_z = Height::fixed(18.0);
            *stepdown = 2.0;
            *lead = Lead::Arc { radius: rad };
            links.approach.ext_in = ext;
            links.approach.ext_out = ext;
            links.approach.compensation = Compensation::Wear;
            *chain_overrides = vec![ChainOverride { entity: "stair".into(), chain, side: Some(side), reverse: false }];
        }
        let picks = vec![GeoSel { entity: "stair".into(), feature: FeatureSel::SketchChain(chain) }];
        run(&world, &mut history, CreateOperation::new(&world, "Stair", "EM6", SrcRef::Selection(picks), params), "create");
        run(&world, &mut history, GenerateOperation::new(&world, "Stair"), "gen");
        let op_e = model::find_by_name(&world, "Stair").expect("op");
        let cache = model::toolpath_of(&world, &op_e).expect("cache");
        let lims = wear_limit_notes(&cache.path.notes);
        assert_eq!(lims.len(), 1, "{tag}: expected 1 wear note: {:?}", cache.path.notes);
        assert!((lo..=hi).contains(&lims[0]), "{tag}: expected [{lo}, {hi}], got {}", lims[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
