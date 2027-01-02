//! #10472: 2D Contour, Inside, entry Arc with lead-in None beside a "Do not
//! touch" item: `center_avoid.contains(e2)` used the half-open ray rule, so a
//! start on the upper or right edge of the bore was treated as wall-side and
//! plunged straight into stock on each level with no note (and refused a
//! non-centre-cutting tool), while the lower and left edges entered with arcs.
//! The same check sits in `contour_avoid_piece.rs:364` for a clipped ring's
//! first open piece.
//!
//! Gate map (#10472): covers camcraft_motion::machining2d
//! (contour_avoid_emit, contour_avoid_piece).
//! Provenance: the input of issue #10472, our own test; no vendor material.

use std::f64::consts::FRAC_PI_2;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AVOID_VERIFY_TOL, AvoidItem, AvoidSpec, Cutter, avoid_hits};

const TOOL_D: f64 = 6.0;
const TOOL_R: f64 = TOOL_D * 0.5;
const TOP_Z: f64 = 20.0;
const BOTTOM_Z: f64 = 12.0;
const STEPDOWN: f64 = 2.0;
const RETRACT_Z: f64 = 30.0;
const CLEARANCE_Z: f64 = 40.0;

fn rounded_rect(hx: f64, hy: f64, r: f64) -> Region {
    let segs = 16usize;
    let corners = [
        (hx - r, hy - r, 0.0),
        (-hx + r, hy - r, FRAC_PI_2),
        (-hx + r, -hy + r, 2.0 * FRAC_PI_2),
        (hx - r, -hy + r, 3.0 * FRAC_PI_2),
    ];
    let mut pts = Vec::with_capacity(corners.len() * (segs + 1));
    for (cx, cy, a0) in corners {
        for i in 0..=segs {
            let a = a0 + FRAC_PI_2 * (i as f64 / segs as f64);
            pts.push(Point2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a, b, c, d| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [
        quad(4, 5, 7, 6),
        quad(0, 2, 3, 1),
        quad(0, 1, 5, 4),
        quad(2, 6, 7, 3),
        quad(1, 3, 7, 5),
        quad(2, 0, 4, 6),
    ]
    .concat()
}

fn avoid_box(label: &str, min: [f64; 3], max: [f64; 3], clearance: f64) -> AvoidSpec {
    let cutter = Cutter::flat(&ToolGeom {
        radius: TOOL_R,
        nose_radius: 0.0,
        flute_len: 40.0,
        shank_radius: TOOL_R,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    });
    AvoidSpec {
        items: vec![AvoidItem {
            label: label.into(),
            tris: box_facets(min, max),
            edges: vec![],
        }],
        cutter,
        clearance,
    }
}

fn params(start: Option<(f64, f64)>, center_cutting: bool) -> ContourParams {
    let mut links = Links::PLANAR;
    links.approach.center_cutting = center_cutting;
    let picks = PathPicks {
        start: start.map(|(x, y)| PathPick::xy(Point2::new(x, y))).into_iter().collect(),
        exit: Vec::new(),
        tabs: Vec::new(),
    };
    ContourParams {
        tool_diameter: TOOL_D,
        stock_to_leave: 0.0,
        clearance_z: CLEARANCE_Z,
        retract_z: RETRACT_Z,
        top_z: TOP_Z,
        bottom_z: BOTTOM_Z,
        stepdown: STEPDOWN,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: false,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 1.5,
        entry: Entry3D::Arc,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links,
        picks,
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Descending entry arcs (moves with an arc whose Z drops).
fn entry_arc_count(path: &Toolpath) -> usize {
    path.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.arc.is_some() && m.to.z < m.from.z - 1e-9)
        .count()
}

/// Pure vertical plunge moves (no XY travel, descending below `TOP_Z`).
fn stock_plunge_count(path: &Toolpath) -> usize {
    path.moves
        .iter()
        .filter(|m| {
            m.kind != MoveKind::Rapid
                && m.arc.is_none()
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-6
                && m.to.z < m.from.z - 1e-9
                && m.to.z < TOP_Z - 1e-9
        })
        .count()
}

#[test]
fn four_edges_enter_with_arcs_beside_external_avoid_item() {
    let pocket = rounded_rect(50.0, 30.0, 8.0);
    let item = avoid_box("clamp", [-10.0, -60.0, 0.0], [10.0, -36.0, 24.0], 1.0);
    let edges = [
        ("upper", (0.0, 27.0)),
        ("right", (47.0, 0.0)),
        ("lower", (0.0, -27.0)),
        ("left", (-47.0, 0.0)),
    ];

    for (name, pt) in edges {
        let p_cc = params(Some(pt), true);
        let plain = contour(&pocket, &p_cc).unwrap_or_else(|e| panic!("{name} plain: {e}"));
        let avoided = contour_avoid(&pocket, &p_cc, &item)
            .unwrap_or_else(|e| panic!("{name} avoid: {e}"));
        let hits = avoid_hits(&avoided, &item, AVOID_VERIFY_TOL).expect("verify");
        assert!(hits.is_empty(), "{name}: avoid hits: {hits:?}");

        assert_eq!(
            entry_arc_count(&avoided),
            entry_arc_count(&plain),
            "{name}: arc count mismatch vs no-item path (plain={}, avoid={}, plunges={}, notes={:?})",
            entry_arc_count(&plain),
            entry_arc_count(&avoided),
            stock_plunge_count(&avoided),
            avoided.notes
        );
        assert_eq!(
            stock_plunge_count(&avoided),
            stock_plunge_count(&plain),
            "{name}: unexpected stock plunge (plain={}, avoid={}, notes={:?})",
            stock_plunge_count(&plain),
            stock_plunge_count(&avoided),
            avoided.notes
        );

        let p_ncc = params(Some(pt), false);
        let plain_ncc = contour(&pocket, &p_ncc);
        let avoided_ncc = contour_avoid(&pocket, &p_ncc, &item);
        assert_eq!(
            avoided_ncc.is_ok(),
            plain_ncc.is_ok(),
            "{name}: non-centre-cutting result mismatch: plain={:?} avoid={:?}",
            plain_ncc.as_ref().err(),
            avoided_ncc.as_ref().err()
        );
        if let (Ok(pn), Ok(an)) = (plain_ncc, avoided_ncc) {
            let hits = avoid_hits(&an, &item, AVOID_VERIFY_TOL).expect("verify");
            assert!(hits.is_empty(), "{name} non-cc: avoid hits: {hits:?}");
            assert_eq!(
                entry_arc_count(&an),
                entry_arc_count(&pn),
                "{name} non-cc: arc count mismatch (plain={}, avoid={})",
                entry_arc_count(&pn),
                entry_arc_count(&an)
            );
            assert_eq!(
                stock_plunge_count(&an),
                0,
                "{name} non-cc: plunged into stock"
            );
        }
    }
}

#[test]
fn blocked_start_on_upper_and_right_edges_stays_refused() {
    let pocket = rounded_rect(50.0, 30.0, 8.0);
    for (name, pt, min, max) in [
        ("upper", (0.0, 27.0), [-4.0, 20.0, 0.0], [4.0, 35.0, 24.0]),
        ("right", (47.0, 0.0), [40.0, -4.0, 0.0], [55.0, 4.0, 24.0]),
    ] {
        let item = avoid_box("clamp", min, max, 1.0);
        let err = contour_avoid(&pocket, &params(Some(pt), true), &item)
            .expect_err(&format!("{name}: blocked start must be refused"));
        let msg = err.to_string();
        assert!(
            msg.contains("blocked") && msg.contains("clamp"),
            "{name}: unexpected refusal message: {msg}"
        );

        // Unpicked contour clipped by the same box stays clear of it.
        let unpicked = contour_avoid(&pocket, &params(None, true), &item)
            .unwrap_or_else(|e| panic!("{name} unpicked: {e}"));
        let hits = avoid_hits(&unpicked, &item, AVOID_VERIFY_TOL).expect("verify");
        assert!(hits.is_empty(), "{name} unpicked: avoid hits: {hits:?}");
    }
}

#[test]
fn clipped_open_piece_on_all_four_edges_takes_bore_side_consistently() {
    let pocket = rounded_rect(50.0, 30.0, 8.0);
    // Conventional (`climb: false`) inside pocket walks CW. Each box crosses
    // one wall so the clipped open piece begins on that edge (moving along it).
    let cases = [
        ("upper", [-8.0, 22.0, 0.0], [-2.0, 35.0, 24.0]),
        ("right", [42.0, 2.0, 0.0], [55.0, 8.0, 24.0]),
        ("lower", [2.0, -35.0, 0.0], [8.0, -22.0, 24.0]),
        ("left", [-55.0, -8.0, 0.0], [-42.0, -2.0, 24.0]),
    ];

    for (name, min, max) in cases {
        let item = avoid_box("clamp", min, max, 1.0);
        // Arc entry with Lead::None: the clamp sits right behind the piece start
        // along the tangent, so the bore-side arc cannot fit. Every edge must
        // enter the bore-side branch identically: name the stand-in dive on the
        // floor (never a silent wall-side graze), and refuse non-centre-cutting
        // with the same bore-side reason.
        let mut p_arc = params(None, true);
        p_arc.bottom_z = TOP_Z - STEPDOWN; // single level: first_entry hits push_open_piece directly
        let arc_path = contour_avoid(&pocket, &p_arc, &item)
            .unwrap_or_else(|e| panic!("{name} clipped arc: {e}"));
        let hits = avoid_hits(&arc_path, &item, AVOID_VERIFY_TOL).expect("verify");
        assert!(hits.is_empty(), "{name} clipped arc: avoid hits: {hits:?}");
        assert!(
            arc_path.notes.iter().any(|n| n.contains("arc's lead room is blocked") || n.contains("axial dive on the floor")),
            "{name} clipped arc: expected named bore-side stand-in note (not silent wall-side graze), got notes={:?}",
            arc_path.notes
        );

        let mut p_arc_ncc = p_arc.clone();
        p_arc_ncc.links.approach.center_cutting = false;
        let arc_ncc_err = contour_avoid(&pocket, &p_arc_ncc, &item)
            .expect_err(&format!("{name} clipped arc non-cc must refuse"));
        assert!(
            arc_ncc_err.to_string().contains("on the bore side"),
            "{name} clipped arc non-cc: expected bore-side refusal, got: {arc_ncc_err}"
        );

        // Helix entry with Lead::None: the pocket core has plenty of room clear
        // of the wall clamp, so every edge must enter with a helical descent and
        // zero straight plunges into stock.
        let mut p_helix = params(None, true);
        p_helix.bottom_z = TOP_Z - STEPDOWN;
        p_helix.entry = Entry3D::Helix;
        let helix_path = contour_avoid(&pocket, &p_helix, &item)
            .unwrap_or_else(|e| panic!("{name} clipped helix: {e}"));
        let hits = avoid_hits(&helix_path, &item, AVOID_VERIFY_TOL).expect("verify");
        assert!(hits.is_empty(), "{name} clipped helix: avoid hits: {hits:?}");
        assert!(
            entry_arc_count(&helix_path) >= 1 && stock_plunge_count(&helix_path) == 0,
            "{name} clipped helix: expected helical entry with zero stock plunge, got arcs={}, plunges={}, notes={:?}",
            entry_arc_count(&helix_path),
            stock_plunge_count(&helix_path),
            helix_path.notes
        );

        let mut p_helix_ncc = p_helix.clone();
        p_helix_ncc.links.approach.center_cutting = false;
        let helix_ncc = contour_avoid(&pocket, &p_helix_ncc, &item)
            .unwrap_or_else(|e| panic!("{name} clipped helix non-cc should post: {e}"));
        let hits = avoid_hits(&helix_ncc, &item, AVOID_VERIFY_TOL).expect("verify");
        assert!(hits.is_empty(), "{name} clipped helix non-cc: avoid hits: {hits:?}");
    }
}
