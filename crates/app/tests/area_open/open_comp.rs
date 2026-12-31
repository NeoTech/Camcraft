//! #5433: Open boundary contours and picked open 3D edge runs with
//! Control and Wear cutter compensation (G41/G42).
//!
//! Gate map: covers app::operation (contour_open, generate),
//! motion::machining2d (contour_chain, contour_comp_open,
//! contour_run_side), app::posting.
//! Provenance: synthetic block geometry and RS-274 G41/G42/G40.

use super::area_support::*;
use camcraft_app::cl::CompSide;
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::Lead;

fn comp_contour(top: f64, bot: f64, lead: Lead, ext: f64, comp: Compensation) -> OpParams {
    let mut p = contour(top, bot, Side::Auto);
    if let OpParams::Contour { lead: l, links, .. } = &mut p {
        *l = lead;
        *links = Links {
            approach: Approach {
                compensation: comp,
                ext_in: ext,
                ext_out: ext,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        };
    }
    p
}

#[test]
fn open_boundary_contour_supports_wear_and_control_and_refuses_centerline() {
    let world = block_world();
    let top = top_face(&world, "part", 10.0);
    let north = rim_edge(&world, |q| (q[1] - 20.0).abs() < 1e-9);
    let area = AreaControls {
        extension: 2.0,
        open: Some(OpenBoundary { picks: pick("part", north.clone()), side: ChainSide::Outside }),
        ..Default::default()
    };

    for comp in [Compensation::Wear, Compensation::Control] {
        for (lead, ext) in [
            (Lead::Perpendicular { length: R }, 0.0),
            (Lead::Linear { length: R }, 0.0),
            (Lead::Arc { radius: 4.0 }, R),
        ] {
            let (t, warns) = run(&world, &op(sel("part", top.clone()), comp_contour(10.0, 5.0, lead, ext, comp), area.clone()))
                .expect("compensated open boundary");
            assert_eq!(warns, 0, "{comp:?} {lead:?}: {:?}", t.notes);
            assert!(!t.comps.is_empty(), "{comp:?} {lead:?}: expected spans");
            assert!(t.comps.iter().all(|c| c.is_sane(&t.moves) && c.side == CompSide::Left && c.wear == (comp == Compensation::Wear)));
        }
    }

    // Containment::On with zero offset sits on the boundary centerline and refuses comp.
    let on_area = AreaControls {
        containment: Some(Containment::On),
        open: Some(OpenBoundary { picks: pick("part", north), side: ChainSide::Outside }),
        ..Default::default()
    };
    let err = run(&world, &op(sel("part", top), comp_contour(10.0, 5.0, Lead::Perpendicular { length: 5.0 }, 0.0, Compensation::Wear), on_area))
        .expect_err("on-centerline open boundary refuses comp");
    assert!(err.contains("needs an offset open boundary"), "{err}");
}

#[test]
fn picked_open_3d_edge_run_supports_wear_and_control_compensation() {
    let world = block_world();
    let north = rim_edge(&world, |q| (q[1] - 20.0).abs() < 1e-9);
    for comp in [Compensation::Wear, Compensation::Control] {
        for (lead, ext) in [
            (Lead::Perpendicular { length: R }, 0.0),
            (Lead::Linear { length: R }, 0.0),
            (Lead::Arc { radius: 4.0 }, R),
        ] {
            let (t, warns) = run(
                &world,
                &op(sel("part", north.clone()), comp_contour(10.0, 5.0, lead, ext, comp), AreaControls::default()),
            )
            .expect("picked open 3D edge run with comp");
            assert_eq!(warns, 0, "{comp:?} {lead:?}: {:?}", t.notes);
            assert!(!t.comps.is_empty());
            assert!(t.comps.iter().all(|c| c.is_sane(&t.moves) && c.side == CompSide::Left && c.wear == (comp == Compensation::Wear)));
        }
    }
}

#[test]
fn mixed_picked_closed_rings_and_open_run_unify_to_one_wear_limit_note() {
    // Kills generate.rs:982 (unify_wear_limit_notes across rings + open runs):
    // two 20 x 20 blocks 10.5 mm apart with a 10 mm mill yield closed-ring wear limit ~0.247 mm,
    // while a separate block's picked open edge yields ~0.997 mm. Both cut in one Wear Arc
    // operation must emit ONE single wear-limit note carrying the tighter ~0.247 mm bound.
    let mut facets = cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(-5.0, -5.0, 10.0)).facets.to_vec();
    facets.extend(cube(Point3::new(5.5, -25.0, 0.0), Point3::new(25.5, -5.0, 10.0)).facets.iter().cloned());
    facets.extend(cube(Point3::new(-15.0, 15.0, 0.0), Point3::new(15.0, 25.0, 10.0)).facets.iter().cloned());
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::Mesh::from_facets(facets)));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 10.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));

    let e = model::find_by_name(&world, "part").expect("part");
    let feats = model::features_of(&world, &e).expect("features");
    let mut picks: Vec<GeoSel> = feats
        .faces
        .iter()
        .filter(|face| face.normal[2] > 0.99)
        .filter(|face| {
            face.loops.iter().find(|l| l.kind == feature::LoopKind::Outer).is_some_and(|l| {
                let pts: Vec<[f64; 3]> = l.verts.iter().filter_map(|&v| feats.verts.get(v as usize).copied()).collect();
                !pts.is_empty() && pts.iter().all(|p| (p[2] - 10.0).abs() < 1e-6 && p[1] < 0.0)
            })
        })
        .map(|face| GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) })
        .collect();
    assert_eq!(picks.len(), 2, "two close block top faces");
    let open_edge = feature::chains(&feats)
        .into_iter()
        .find(|c| {
            !c.closed && {
                let pts = feature::chain_points(&feats, c);
                pts.len() >= 2 && pts.iter().all(|q| (q[2] - 10.0).abs() < 1e-6 && (q[1] - 25.0).abs() < 1e-6)
            }
        })
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .expect("north rim edge of third block");
    picks.push(open_edge);

    let mut p = comp_contour(10.0, 5.0, Lead::Arc { radius: 1.0 }, 1.0, Compensation::Wear);
    if let OpParams::Contour { side, .. } = &mut p {
        *side = Side::Outside;
    }
    let (t, warns) = run(&world, &op(SrcRef::Selection(picks), p, AreaControls::default()))
        .expect("mixed closed rings + open run with wear arc leads");
    assert_eq!(warns, 0, "{:?}", t.notes);
    let wear_notes: Vec<&String> = t
        .notes
        .iter()
        .filter(|n| n.contains("wear compensation: leads, stands, wall gaps, and arcs hold up to"))
        .collect();
    assert_eq!(wear_notes.len(), 1, "must unify closed + open wear limits into 1 note: {:?}", t.notes);
    let lim: f64 = wear_notes[0]
        .split("hold up to ")
        .nth(1)
        .and_then(|s| s.split(" mm").next())
        .and_then(|s| s.parse().ok())
        .expect("wear limit value");
    assert!((0.240..=0.250).contains(&lim), "tighter 10.5 mm block gap (~0.247 mm) must win over 0.997 mm open run, got {lim}");
}
