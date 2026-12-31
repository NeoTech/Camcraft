//! #10235, the job of the issue, on the words that post: a 3D Pocket with
//! Offset shells went from Z 11.7 to Z 9.2 in 1.53 mm of XY through solid.
//! Now each such feed holds the ramp angle, over a line that no word before
//! it already cut that low.
//!
//! Provenance: the issue's pocket (99.7 x 66.4 mm, 10.2 mm deep), built here.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::links::{Link, Links};
use camcraft_app::machining2d::{PassStart, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, OpParams, OpType, SrcRef};
use camcraft_app::{posting, stock, tools, world};

const TOOL: &str = "EM-0600-4FL";

fn ring(x: f64, y: f64, z: f64) -> [Point3; 4] {
    [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(x, y)| Point3::new(x, y, z))
}

fn quad(v: [Point3; 4]) -> [Triangle; 2] {
    [Triangle::new(v[0], v[1], v[2]), Triangle::new(v[0], v[2], v[3])]
}

fn pocket_block() -> Mesh {
    let rings = [ring(62.0, 45.2, 0.0), ring(62.0, 45.2, 14.2), ring(49.85, 33.2, 14.2), ring(49.85, 33.2, 4.0)];
    let mut t: Vec<Triangle> = Vec::new();
    for w in rings.windows(2) {
        t.extend((0..4).flat_map(|k| quad([w[0][k], w[0][(k + 1) % 4], w[1][(k + 1) % 4], w[1][k]])));
    }
    t.extend(quad(rings[3]));
    t.extend(quad([rings[0][0], rings[0][3], rings[0][2], rings[0][1]]));
    Mesh::from_facets(t)
}

/// The program of the issue's job.
fn posted() -> String {
    let mut params = operation::seed_params(OpType::Pocket3D.ordinal());
    let OpParams::Pocket3D {
        strategy, entry, stock_to_leave, shell, helix_radius, pass_start, stepdown, optimal_load, feed, plunge_feed, climb, clearance_z,
        top_z, bottom_z, links, ..
    } = &mut params
    else {
        panic!("a 3D Pocket")
    };
    (*shell, *helix_radius, *pass_start, *stepdown, *climb) = (true, 1.0, PassStart::Outside, 2.5, true);
    (*strategy, *entry, *stock_to_leave) = (PocketStrategy::OffsetRings, Entry3D::Helix, 0.0);
    (*optimal_load, *feed, *plunge_feed) = (0.361_666_666_666_666_64, 800.0, 200.0);
    let fixed = operation::Height::fixed;
    (*clearance_z, *top_z, *bottom_z) = (fixed(34.2), fixed(14.2), fixed(4.0));
    *links = Links { level: Link::Retract, ..Links::ROUGH3D };
    links.approach.plunge_height = 0.0;

    let world = world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("p", pocket_block()));
    let block = stock::StockShape::Box { dx: 124.0, dy: 90.4, dz: 14.2 };
    h.execute(&world, SetStock::new(&world, block, Default::default()).expect("stock"));
    let tool = tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "P1", TOOL, SrcRef::Entity("p".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
    posting::post_setup_unwritten(&world).expect("the job posts").program
}

/// Each straight feed of the program: from, to.
fn feeds(nc: &str) -> Vec<([f64; 3], [f64; 3])> {
    let (mut at, mut mode, mut out) = ([0.0_f64; 3], 0, Vec::new());
    for line in nc.lines() {
        let line = line.split(['(', ';']).next().unwrap_or("");
        let mut to = at;
        for w in line.split_whitespace() {
            let (c, v) = w.split_at(1);
            let Ok(v) = v.parse::<f64>() else { continue };
            match c {
                "G" if [0.0, 1.0, 2.0, 3.0].contains(&v) => mode = v as i32,
                "X" => to[0] = v,
                "Y" => to[1] = v,
                "Z" => to[2] = v,
                _ => {}
            }
        }
        if mode == 1 && to != at {
            out.push((at, to));
        }
        at = to;
    }
    out
}

#[test]
fn the_issues_program_holds_the_ramp_angle_between_its_rings() {
    let nc = posted();
    let feeds = feeds(&nc);
    assert!(feeds.len() > 100, "the program is read: {} feeds", feeds.len());
    let near = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[1] - b[1]) < 2e-3;
    for (i, &(a, b)) in feeds.iter().enumerate() {
        let run = (b[0] - a[0]).hypot(b[1] - a[1]);
        if run < 1e-6 || (a[2] - b[2]).atan2(run).to_degrees() <= 3.05 {
            continue;
        }
        // Steeper than the ramp: only back over a line cut that low before.
        let cut = feeds[..i].iter().any(|&(p, q)| (near(p, a) && near(q, b) || near(p, b) && near(q, a)) && {
            let (za, zb) = if near(p, a) { (p[2], q[2]) } else { (q[2], p[2]) };
            za <= a[2] + 2e-3 && zb <= b[2] + 2e-3
        });
        assert!(cut, "feed {i} goes down into solid: {a:?} to {b:?}");
    }
    let tip = feeds.iter().filter(|(_, b)| near(*b, [43.595, -26.945, 0.0])).map(|(_, b)| b[2]).fold(f64::INFINITY, f64::min);
    assert!((tip - 4.0).abs() < 1e-6, "the ring of the issue is still cut to the floor: {tip}");
}
