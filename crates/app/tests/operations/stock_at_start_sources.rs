//! #7370: a 2D Contour on a sketch contour, an open boundary or an open run
//! reads the stock along its plan too. Stock at a corner of the plan's box,
//! where the tool does not go, keeps no level at Top. Provenance: our own
//! synthetic parts (a round boss, a half disc) and drawings.

use super::*;
use camcraft_app::commands::{DxfOptions, EditOperationParams, ImportDxf};
use camcraft_app::geometry::Triangle;
use camcraft_app::operation::{AreaControls, ChainSide, CornerStyle, FeatureSel, GeoSel, OpenBoundary};

const CIRCLE: &str = "0\nCIRCLE\n8\ncut\n10\n0\n20\n0\n40\n30\n";
/// A half circle of radius 33, open.
const ARC: &str = "0\nARC\n8\ncut\n10\n0\n20\n0\n40\n33\n50\n0\n51\n180\n";

fn dxf(world: &World, history: &mut History, body: &str) {
    let text = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n"
    );
    let options = DxfOptions { name: Some("drawn".into()), ..Default::default() };
    let cmd = ImportDxf::from_bytes(world, None, "drawn.dxf", text.as_bytes(), &options);
    history.execute(world, cmd.expect("import"));
}

/// The drawn circle by its layer, or the drawn open chain by itself.
fn drawn(world: &World, open: bool) -> SrcRef {
    let feature = if open {
        let (_, sketch) = camcraft_app::sketch::find(world, "drawn").expect("sketch");
        FeatureSel::SketchChain(sketch.data.chains().by_layer("cut")[0].id())
    } else {
        FeatureSel::SketchLayer("cut".into())
    };
    SrcRef::Selection(vec![GeoSel { entity: "drawn".into(), feature }])
}

/// The Contour of the issue on a drawing, past a band of one tool diameter
/// plus `leave` beside the round boss. An open chain is cut on its line.
fn on_drawing(body: &str, leave: f64, mut params: OpParams) -> ClPath {
    let (world, mut history) = banded(round_boss(), leave);
    dxf(&world, &mut history, body);
    let open = body.contains("ARC");
    if let (true, OpParams::Contour { side, .. }) = (open, &mut params) {
        *side = Side::Auto;
    }
    let source = drawn(&world, open);
    run(&world, &mut history, "Lead", source, params)
}

fn plain() -> OpParams {
    ring_params(0.0, Lead::None, Link::Auto)
}

fn with_entry(mut params: OpParams, to: Entry3D) -> OpParams {
    if let OpParams::Contour { entry, .. } = &mut params {
        *entry = to;
    }
    params
}

/// The input of the issue with its ring drawn as a sketch contour, then with
/// a lead-in under each listed entry and level link.
#[test]
fn a_sketch_ring_in_the_cleared_band_has_no_air_level_at_top() {
    let path = on_drawing(CIRCLE, 4.0, plain());
    assert_eq!(levels(&path), vec![36.0], "{:?}", path.notes);
    for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
        for level in [Link::Auto, Link::KeepDown, Link::Clearance] {
            let path = on_drawing(CIRCLE, 4.0, with_entry(ring_params(0.0, Lead::Linear { length: 5.0 }, level), entry));
            assert_eq!(levels(&path), vec![36.0], "{entry:?} {level:?}: {:?}", path.notes);
            let first = path.moves.iter().find(|m| m.kind == MoveKind::Feed && m.from.z == 36.0 && m.to.z == 36.0
                && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6).expect("a first cut on Z36");
            assert!(first.from.x.hypot(first.from.y) > 33.1, "{entry:?} {level:?}: the cut starts on the lead: {first:?}");
        }
    }
}

#[test]
fn an_open_sketch_run_in_the_cleared_band_has_no_air_level_at_top() {
    let path = on_drawing(ARC, 4.0, plain());
    assert_eq!(levels(&path), vec![36.0], "{:?}", path.notes);
}

/// The band ends at R36.75. A run of R35 takes the tool to R38, and a 14 mm
/// lead of the ring goes past the band too. Stock stands under both.
#[test]
fn stock_under_a_drawn_run_or_its_lead_keeps_the_top_level() {
    let wide = ARC.replace("40\n33\n", "40\n35\n");
    let run = on_drawing(&wide, 0.75, plain());
    assert_eq!(levels(&run), vec![36.5, 36.0], "{:?}", run.notes);
    let short = on_drawing(CIRCLE, 0.75, plain());
    assert_eq!(levels(&short), vec![36.0], "the ring alone stays in the band: {:?}", short.notes);
    let lead = on_drawing(CIRCLE, 0.75, ring_params(0.0, Lead::Linear { length: 14.0 }, Link::Auto));
    assert_eq!(levels(&lead), vec![36.5, 36.0], "{:?}", lead.notes);
}

/// One setting, changed, with its name.
type Change = (&'static str, fn(&mut OpParams));

/// Each setting that stays off keeps the read over the box, so the level at
/// Top stays: a stated transition, an Arc entry, a level link that is listed
/// with a wide tolerance, a ring cut from inside, and a plan that goes deeper
/// under Top than the tool radius (3 mm) or than one stepdown.
#[test]
fn a_setting_that_is_not_listed_for_a_drawing_keeps_the_box_read() {
    let changed: [Change; 6] = [
        ("transition", |p| if let OpParams::Contour { links, .. } = p { links.transition = Some(Entry3D::Plunge) }),
        ("Arc entry", |p| if let OpParams::Contour { entry, .. } = p { *entry = Entry3D::Arc }),
        ("tolerance", |p| if let OpParams::Contour { tolerance, .. } = p { *tolerance = 0.05 }),
        ("Inside", |p| if let OpParams::Contour { side, stock_to_leave, .. } = p { (*side, *stock_to_leave) = (Side::Inside, 0.0) }),
        ("deeper than the radius", |p| if let OpParams::Contour { bottom_z, .. } = p { *bottom_z = Height::fixed(33.0) }),
        ("deeper than a stepdown", |p| if let OpParams::Contour { stepdown, .. } = p { *stepdown = 0.4 }),
    ];
    for (name, change) in changed {
        let mut params = plain();
        change(&mut params);
        let path = on_drawing(CIRCLE, 4.0, params);
        assert_eq!(levels(&path).first(), Some(&36.5), "{name}: {:?} {:?}", levels(&path), path.notes);
    }
}

/// A half disc: its arc is one open chain of the top rim.
fn half_disc() -> Mesh {
    let mut pts: Vec<(f64, f64)> = (0..=48)
        .map(|i| {
            let a = std::f64::consts::PI * f64::from(i) / 48.0;
            (30.0 * a.cos(), 30.0 * a.sin() - 10.0)
        })
        .collect();
    pts.dedup();
    let at = |i: usize, z: f64| Point3::new(pts[i].0, pts[i].1, z);
    let mut facets = Vec::new();
    for i in 1..pts.len() - 1 {
        facets.push(Triangle::new(at(0, 36.0), at(i, 36.0), at(i + 1, 36.0)));
        facets.push(Triangle::new(at(0, 0.0), at(i + 1, 0.0), at(i, 0.0)));
    }
    for i in 0..pts.len() {
        let j = (i + 1) % pts.len();
        facets.push(Triangle::new(at(i, 0.0), at(j, 0.0), at(j, 36.0)));
        facets.push(Triangle::new(at(i, 0.0), at(j, 36.0), at(i, 36.0)));
    }
    Mesh::from_facets(facets)
}

fn arc_rim(world: &World) -> GeoSel {
    let e = model::find_by_name(world, "part").expect("model");
    let f = model::features_of(world, &e).expect("features");
    let chain = camcraft_app::geometry::feature::chains(&f)
        .into_iter()
        .find(|c| {
            let p = camcraft_app::geometry::feature::chain_points(&f, c);
            p.len() > 10 && p.iter().all(|q| (q[2] - 36.0).abs() < 1e-9) && p.first() != p.last()
        })
        .expect("the arc of the rim");
    GeoSel { entity: "part".into(), feature: FeatureSel::Chain(chain.id) }
}

#[test]
fn an_open_model_run_in_the_cleared_band_has_no_air_level_at_top() {
    let (world, mut history) = banded(half_disc(), 4.0);
    let source = SrcRef::Selection(vec![arc_rim(&world)]);
    let path = run(&world, &mut history, "Lead", source, plain());
    assert_eq!(levels(&path), vec![36.0], "{:?}", path.notes);
}

#[test]
fn an_open_boundary_in_the_cleared_band_has_no_air_level_at_top() {
    let (world, mut history) = banded(half_disc(), 4.0);
    let open = OpenBoundary { picks: vec![arc_rim(&world)], side: ChainSide::Outside };
    let source = pocket_source(&world);
    history.execute(&world, CreateOperation::new(&world, "Lead", TOOL, source, plain()).expect("create"));
    for (extension, expected) in [(0.0, vec![36.0]), (12.0, vec![36.5, 36.0])] {
        let area = AreaControls { open: Some(open.clone()), extension, ..Default::default() };
        let edit = EditOperationParams::with_area(&world, "Lead", plain(), area).expect("area");
        history.execute(&world, edit);
        history.execute(&world, GenerateOperation::new(&world, "Lead").expect("generate"));
        let op = model::find_by_name(&world, "Lead").expect("operation");
        let path = model::toolpath_of(&world, &op).expect("path").path;
        assert_eq!(levels(&path), expected, "extension {extension}: {:?}", path.notes);
    }
    let mitred = AreaControls { open: Some(open), corner: CornerStyle::Sharp, ..Default::default() };
    assert_eq!(levels_under(&world, &mut history, "Lead", mitred), vec![36.5, 36.0], "a second area control");
}

/// Generate `name` again under `area`, and read its levels.
fn levels_under(world: &World, history: &mut History, name: &str, area: AreaControls) -> Vec<f64> {
    let edit = EditOperationParams::with_area(world, name, plain(), area).expect("area");
    history.execute(world, edit);
    history.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let op = model::find_by_name(world, name).expect("operation");
    levels(&model::toolpath_of(world, &op).expect("path").path)
}

/// A corner style alone changes no move of these plans, but it is an area
/// control: the read over the box stands.
#[test]
fn an_area_control_keeps_the_box_read_for_a_drawing_and_an_open_run() {
    let mitre = AreaControls { corner: CornerStyle::Sharp, ..Default::default() };
    let (world, mut history) = banded(round_boss(), 4.0);
    dxf(&world, &mut history, CIRCLE);
    history.execute(&world, CreateOperation::new(&world, "Lead", TOOL, drawn(&world, false), plain()).expect("create"));
    assert_eq!(levels_under(&world, &mut history, "Lead", AreaControls::default()), vec![36.0]);
    assert_eq!(levels_under(&world, &mut history, "Lead", mitre.clone()), vec![36.5, 36.0]);

    let (world, mut history) = banded(half_disc(), 4.0);
    let SrcRef::Selection(mut picks) = pocket_source(&world) else { panic!("a selection") };
    picks.push(arc_rim(&world));
    history.execute(&world, CreateOperation::new(&world, "Lead", TOOL, SrcRef::Selection(picks), plain()).expect("create"));
    assert_eq!(levels_under(&world, &mut history, "Lead", AreaControls::default()), vec![36.0]);
    assert_eq!(levels_under(&world, &mut history, "Lead", mitre), vec![36.5, 36.0]);
}

/// Side Auto cuts the inner of two drawn rings from its inside. Both rings
/// stay in cleared stock, and the box of the outer one holds a corner with
/// stock: the level at Top stays, because no sweep covers a ring cut so.
#[test]
fn a_drawn_ring_cut_from_inside_keeps_the_box_read() {
    let rings_of = |body: &str| {
        let (world, mut history) = banded(round_boss(), 4.0);
        run(&world, &mut history, "Ring3", pocket_source(&world), ring_params(8.0, Lead::None, Link::Clearance));
        dxf(&world, &mut history, body);
        let mut params = plain();
        if let OpParams::Contour { side, .. } = &mut params {
            *side = Side::Auto;
        }
        let source = drawn(&world, false);
        levels(&run(&world, &mut history, "Lead", source, params))
    };
    let outer = CIRCLE.replace("40\n30\n", "40\n37\n");
    assert_eq!(rings_of(&outer), vec![36.0], "the outer ring alone is clear");
    let both = format!("{outer}{}", CIRCLE.replace("40\n30\n", "40\n36\n"));
    assert_eq!(rings_of(&both), vec![36.5, 36.0]);
}
