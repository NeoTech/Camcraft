//! #10236: the contract of the carried top on the first level (`Z == top_z`).
//! With `Approach::material_top` at the stock over the region, each pass start
//! ramps from over that stock or is refused by name. `Approach::stock_top` is
//! the highest point of the part and the stock anywhere: a tall boss beside the
//! pocket raises it, and must not take a ramp or a helix away. The app decides
//! when the top is carried (`top_stock/fed_dive.rs`).
//!
//! Provenance: clean-room pocket fixture using public `camcraft_motion` APIs;
//! no vendor material consulted.
//!
//! Gate map (#10236): covers camcraft_motion::machining3d (reentry, descent,
//! level_ctx, params), camcraft_motion::plunge_law.

use camcraft_motion::approach::{Approach, CENTER_CUT_REFUSAL};
use camcraft_motion::cl::{Move, MoveKind};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d, pocket3d_prev};
use camcraft_motion::plunge_law::disc_cleared;
use camcraft_motion::stock_sim::{Columns, Dexel};

const STOCK_TOP: f64 = 7.7;
const TOP_Z: f64 = 6.0;
const CLEAR_Z: f64 = 27.7;

fn box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a: usize, b: usize, c: usize, d: usize| [
        Triangle::new(v(a), v(b), v(c)),
        Triangle::new(v(a), v(c), v(d)),
    ];
    [
        quad(4, 5, 7, 6),
        quad(0, 2, 3, 1),
        quad(0, 1, 5, 4),
        quad(2, 6, 7, 3),
        quad(1, 3, 7, 5),
        quad(2, 0, 4, 6),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Rectangular block up to `TOP_Z` (Z6.0) with two separated pockets down
/// to Z4.0 (`[-24, -4] x [-18, 18]` and `[4, 24] x [-18, 18]`) so Zigzag at
/// Z6.0 enters the first pocket by ramp and restarts inside Z6.0 in the second.
fn pocket_block() -> (Vec<Triangle>, Region) {
    let mut f = box_tris([-28.7, -24.5, 0.0], [28.7, 24.5, 4.0]);
    // Outer +Y / -Y walls and -X / +X / central dividing wall up to TOP_Z.
    f.extend(box_tris([-28.7, -24.5, 4.0], [-24.0, 24.5, TOP_Z]));
    f.extend(box_tris([-4.0, -24.5, 4.0], [4.0, 24.5, TOP_Z]));
    f.extend(box_tris([24.0, -24.5, 4.0], [28.7, 24.5, TOP_Z]));
    f.extend(box_tris([-25.0, -24.5, 4.0], [25.0, -18.0, TOP_Z]));
    f.extend(box_tris([-25.0, 18.0, 4.0], [25.0, 24.5, TOP_Z]));
    let fp = Region::new(vec![
        Loop::new(vec![
            Point2::new(-28.7, -24.5),
            Point2::new(28.7, -24.5),
            Point2::new(28.7, 24.5),
            Point2::new(-28.7, 24.5),
        ])
        .expect("footprint loop"),
    ])
    .expect("footprint region");
    (f, fp)
}

fn params(entry: Entry3D, center_cutting: bool, stock_top: Option<f64>) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach = Approach {
        ramp_angle: 3.0,
        plunge_height: 2.0,
        stock_top,
        material_top: Some(STOCK_TOP),
        center_cutting,
        ..Approach::DEFAULT
    };
    Pocket3DParams {
        pass_start: Default::default(),
        links,
        tool_diameter: 10.0,
        stepover: 4.55,
        stock_to_leave: 0.2,
        clearance_z: CLEAR_Z,
        top_z: TOP_Z,
        bottom_z: 4.0,
        stepdown: 2.9,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry,
        helix_radius: 4.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
    }
}

fn axial_plunges_into_stock(moves: &[Move], stock_top: f64, tool_r: f64) -> Vec<usize> {
    moves
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            m.kind == MoveKind::Plunge
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-6
                && m.to.z < m.from.z - 1e-6
                && m.to.z < stock_top - 1e-6
                && !disc_cleared(&moves[..*i], Point2::new(m.to.x, m.to.y), m.to.z, tool_r)
        })
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn a_pass_start_under_the_carried_top_ramps_also_beside_a_tall_boss() {
    let (facets, fp) = pocket_block();
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        for highest in [STOCK_TOP, 15.0] {
            let p = params(entry, true, Some(highest));
            let t = pocket3d(&facets, &fp, &p).expect("pocket generates");
            let plunges = axial_plunges_into_stock(&t.moves, STOCK_TOP, p.tool_diameter * 0.5);
            assert!(plunges.is_empty(), "{entry:?} Z{highest}: {plunges:?} notes={:?}", t.notes);
            assert!(!t.notes.iter().any(|n| n.contains("plunged there")), "{entry:?} Z{highest}: {:?}", t.notes);
        }
    }
}

#[test]
fn non_centre_cutting_tool_under_overstanding_stock_never_plunges_into_solid() {
    let (facets, fp) = pocket_block();
    for (entry, sweep) in [(Entry3D::Ramp, 0.0), (Entry3D::Plunge, 0.0), (Entry3D::Arc, 15.0)] {
        let mut p = params(entry, false, Some(STOCK_TOP));
        p.links.approach.arc_sweep = sweep;
        match pocket3d(&facets, &fp, &p) {
            Ok(t) => {
                let plunges = axial_plunges_into_stock(&t.moves, STOCK_TOP, p.tool_diameter * 0.5);
                assert!(
                    plunges.is_empty(),
                    "{entry:?}: non-centre-cutting tool plunged into Z{STOCK_TOP} stock: plunges={:?} notes={:?}",
                    plunges.iter().map(|&i| &t.moves[i]).collect::<Vec<_>>(),
                    t.notes
                );
            }
            Err(GenError::Invalid(msg) | GenError::Ghosted { msg, .. }) => {
                assert!(
                    msg.contains(CENTER_CUT_REFUSAL),
                    "{entry:?}: unexpected refusal: {msg}"
                );
            }
            Err(e) => panic!("{entry:?}: unexpected error: {e:?}"),
        }
    }
}

#[test]
fn cleared_prior_stock_mask_keeps_pass_restart_in_air() {
    let (facets, fp) = pocket_block();
    let mut dex = Dexel::block(-29.0, -25.0, 29.0, 25.0, STOCK_TOP, 0.25)
        .expect("stock grid");
    // Prior Face cleared both pockets down to TOP_Z while leaving the walls taller.
    for iy in 0..dex.ny {
        for ix in 0..dex.nx {
            let c = dex.center(ix, iy);
            if c.x.abs() >= 3.5 && c.x.abs() <= 24.5 && c.y.abs() <= 19.0 {
                dex.lower(ix + iy * dex.nx, TOP_Z);
            }
        }
    }
    let cols = Columns::of_grid(&dex);
    let p = params(Entry3D::Ramp, false, Some(STOCK_TOP));
    let t = pocket3d_prev(&facets, &fp, &p, Some(&cols)).expect("prior-cleared pocket generates");
    assert!(
        !t.notes.iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL)),
        "cleared mask must not be refused: {:?}",
        t.notes
    );
}
