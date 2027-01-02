//! #8650: the rest leg of a 3D Pocket with `rest_rough` on a cube with a
//! step, after a larger rough, entered by plunge or by ramp. On some
//! stepdowns a feed of the rest leg crossed a later feed of the same leg
//! on one plane, at the inside corner of the step, and the post was held.
//!
//! Gate map (#8650): covers camcraft_motion::machining3d (rest leg,
//! entries, ladder), camcraft_app::operation (generate),
//! camcraft_sim::verify (crossing).
//!
//! Provenance: a made-up cube with a step and round edges, built as a grid
//! height field here (the shape of #8650's report). No vendor material.

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, ToolKind};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// Grid cell of the height field, mm, and its cells per side.
const CELL: f64 = 0.508;
const N: usize = 72;
/// The grid's low corner, mm: the cube sits in its middle.
const LO: f64 = -(N as f64) * CELL * 0.5;

/// A 30 mm cube about the origin, R3.125 on its edges, one open quadrant
/// (X > 0, Y > 0) 15 mm deep, its heights in steps of 0.25 mm; 0 outside.
fn cube(x: f64, y: f64) -> f64 {
    const R: f64 = 3.125;
    let edge = |ax: f64, ay: f64| {
        let (qx, qy) = (ax - (15.0 - R), ay - (15.0 - R));
        if qx > 0.0 && qy > 0.0 { R - qx.hypot(qy) } else { (15.0 - ax).min(15.0 - ay) }
    };
    let d = edge(x.abs(), y.abs());
    if d <= 0.0 {
        return 0.0;
    }
    let step = (-x).max(-y);
    let (top, d) = if step < 0.0 { (15.0, d) } else { (30.0, d.min(step)) };
    let drop = if d < R { R - (R * R - (R - d) * (R - d)).sqrt() } else { 0.0 };
    ((top - drop) / 0.25).round() * 0.25
}

/// The cell heights of [`cube`], row by row (`j * N + i`).
fn grid() -> (Vec<f64>, usize) {
    let mut g = vec![0.0; N * N];
    for j in 0..N {
        for i in 0..N {
            g[j * N + i] = cube(LO + (i as f64 + 0.5) * CELL, LO + (j as f64 + 0.5) * CELL);
        }
    }
    (g, N)
}

fn quad(f: &mut Vec<Triangle>, q: [(f64, f64, f64); 4]) {
    let p = |k: usize| Point3::new(q[k].0, q[k].1, q[k].2);
    f.push(Triangle::new(p(0), p(1), p(2)));
    f.push(Triangle::new(p(0), p(2), p(3)));
}

/// The closed solid of [`grid`]: a top and a floor quad per solid cell,
/// and walls between cells of different heights split at every 0.25 mm
/// level (no T-junction on a wall edge).
fn mesh() -> Mesh {
    let (g, n) = grid();
    let h = |i: isize, j: isize| if i < 0 || j < 0 || i >= n as isize || j >= n as isize { 0.0 } else { g[j as usize * n + i as usize] };
    let at = |k: usize| LO + k as f64 * CELL;
    let mut f = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let z = g[j * n + i];
            if z > 0.0 {
                let (x0, x1, y0, y1) = (at(i), at(i + 1), at(j), at(j + 1));
                quad(&mut f, [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]);
                quad(&mut f, [(x0, y0, 0.0), (x0, y1, 0.0), (x1, y1, 0.0), (x1, y0, 0.0)]);
            }
        }
    }
    let levels: Vec<f64> = (0..=120).map(|k| k as f64 * 0.25).collect();
    for j in 0..=n {
        for i in 0..=n {
            let (ii, jj) = (i as isize, j as isize);
            for w in levels.windows(2) {
                let (za, zb) = (w[0], w[1]);
                // The wall on x = at(i), between cells (i-1, j) and (i, j).
                if j < n {
                    let (lo, hi, x, y0, y1) = (h(ii - 1, jj), h(ii, jj), at(i), at(j), at(j + 1));
                    if lo <= za && hi >= zb {
                        quad(&mut f, [(x, y1, za), (x, y0, za), (x, y0, zb), (x, y1, zb)]);
                    } else if hi <= za && lo >= zb {
                        quad(&mut f, [(x, y0, za), (x, y1, za), (x, y1, zb), (x, y0, zb)]);
                    }
                }
                // The wall on y = at(j), between cells (i, j-1) and (i, j).
                if i < n {
                    let (lo, hi, y, x0, x1) = (h(ii, jj - 1), h(ii, jj), at(j), at(i), at(i + 1));
                    if lo <= za && hi >= zb {
                        quad(&mut f, [(x0, y, za), (x1, y, za), (x1, y, zb), (x0, y, zb)]);
                    } else if hi <= za && lo >= zb {
                        quad(&mut f, [(x1, y, za), (x0, y, za), (x0, y, zb), (x1, y, zb)]);
                    }
                }
            }
        }
    }
    Mesh::from_facets(f)
}

/// One case: the rough's strategy, tool and stepdown, then the rest op's
/// entry, tool and stepdown.
#[derive(Clone, Copy, Debug)]
struct Case {
    rough: PocketStrategy,
    rough_d: f64,
    rough_step: f64,
    entry: Entry3D,
    rest: PocketStrategy,
    rest_d: f64,
    rest_step: f64,
}

/// The report's case: offset-rings rough with a 12.7 mm end mill, then
/// the 6.35 mm offset-rings rest op.
fn report(entry: Entry3D, rough_step: f64, rest_step: f64) -> Case {
    let rings = PocketStrategy::OffsetRings;
    Case { rough: rings, rough_d: 12.7, rough_step, entry, rest: rings, rest_d: 6.35, rest_step }
}

fn pocket(strategy: PocketStrategy, d: f64, load: f64, stepdown: f64, leave: f64, entry: Entry3D, rest: bool) -> OpParams {
    OpParams::Pocket3D {
        pass_start: PassStart::default(),
        links: Links::ROUGH3D,
        stepover: load * d,
        stock_to_leave: leave,
        clearance_z: Height::fixed(45.0),
        retract_z: None,
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(12.0),
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry,
        helix_radius: 0.4 * d,
        rest_rough: rest,
        optimal_load: load,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// The stock to leave of the rest op, mm.
const REST_LEAVE: f64 = 0.15;

/// Generates the case's two ops; the rest op's toolpath and findings.
fn rest_of(c: Case) -> (Toolpath, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    for (name, base, d) in [("ROUGH", "EM-1200-2FL", c.rough_d), ("REST", "EM-0800-4FL", c.rest_d)] {
        let mut t = catalog().into_iter().find(|(n, _)| *n == base).map(|(_, t)| t).expect("catalog entry");
        (t.kind, t.diameter, t.corner_r, t.flute_len, t.shank_d, t.shank_len) = (ToolKind::EndMill, d, 0.0, 40.0, d, 30.0);
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    let stock = SetStock::new(&world, StockShape::Box { dx: 36.0, dy: 36.0, dz: 30.0 }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, ImportModel::from_mesh("CUBE", mesh()));
    let rough = pocket(c.rough, c.rough_d, 0.3, c.rough_step, 0.3, Entry3D::Helix, false);
    let rest = pocket(c.rest, c.rest_d, 0.2, c.rest_step, REST_LEAVE, c.entry, true);
    for (name, tool, params) in [("A rough", "ROUGH", rough), ("B rest", "REST", rest)] {
        let cmd = CreateOperation::new(&world, name, tool, SrcRef::Entity("CUBE".into()), params);
        h.execute(&world, cmd.expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    let e = model::find_by_name(&world, "B rest").expect("rest op");
    let tp = model::toolpath_of(&world, &e).expect("rest toolpath");
    (tp.path.clone(), tp.warnings.clone())
}

/// The findings that hold the post, each with its moves.
fn held(path: &Toolpath, w: &[Warning]) -> Vec<String> {
    let at = |i: usize| format!("{i}: {:?} -> {:?}", path.moves.get(i.wrapping_sub(1)).map(|m| m.to), path.moves.get(i));
    w.iter()
        .filter(|w| w.blocks_post())
        .map(|w| match w {
            Warning::Crossing { moves } => format!("{w:?} {:#?}", moves.iter().map(|&i| at(i)).collect::<Vec<_>>()),
            _ => format!("{w:?}"),
        })
        .collect()
}

fn posts(c: Case) {
    let (path, w) = rest_of(c);
    assert!(path.moves.len() > 1000, "{c:?}: the rest op cuts ({} moves)", path.moves.len());
    let held = held(&path, &w);
    assert!(held.is_empty(), "{c:?}: the post is held for {held:#?}");
}

#[test]
fn a_plunge_entry_rest_leg_never_crosses_itself_at_the_step_corner() {
    posts(report(Entry3D::Plunge, 4.5, 1.0));
}

#[test]
fn a_ramp_entry_rest_leg_never_crosses_itself_at_the_step_corner() {
    posts(report(Entry3D::Ramp, 3.0, 2.0));
}
