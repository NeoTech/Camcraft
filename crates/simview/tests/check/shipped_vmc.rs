//! #9069: the shipped generic VMC with its URDF model and all its meshes,
//! loaded and posed as `camcraft-sim check --machine` does it: the column is
//! behind the work, each axis moves the tool the way that the program says,
//! the rails carry the table, and the real stops are judged. #9134: the A
//! unit of the 4-axis file is on the left, and its platter turns in place,
//! the way that the machine file states.
//!
//! Gate map: covers camcraft-simview src/check; assets/machines/generic-vmc.
//!
//! Provenance: our own tests over our own machine (its README).

use camcraft_sim::machine_model::Body;
use camcraft_simview::check::inputs::{read_machine, MachineFile};

use super::{at, check, text, tmp};

const VMC: &str = "assets/machines/generic-vmc.mch";
const VMC4: &str = "assets/machines/generic-vmc-4axis.mch";

/// The shipped machine `file`: it loads, and no body of it is left out.
fn machine(file: &str) -> MachineFile {
    let m = read_machine(&at(file)).unwrap_or_else(|e| panic!("{e}"));
    let notes = &m.urdf.as_ref().expect("a URDF model").model.notes;
    assert!(!notes.iter().any(|n| n.contains(".stl")), "{notes:?}");
    m
}

/// The bodies with the program axes at `xyz`.
fn posed(m: &MachineFile, xyz: [f64; 3]) -> Vec<Body> {
    let model = &m.urdf.as_ref().expect("a URDF model").model;
    model.pose(&[("X", xyz[0]), ("Y", xyz[1]), ("Z", xyz[2])]).expect("poses")
}

/// The box (low, high) of the mesh `n` of the link `part`.
fn mesh(bodies: &[Body], part: &str, n: usize) -> ([f64; 3], [f64; 3]) {
    let b = bodies.iter().filter(|b| b.part_id == part).nth(n).unwrap_or_else(|| panic!("{part} has no mesh {n}"));
    b.triangles.iter().flat_map(|t| [t.a, t.b, t.c]).fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(mut lo, mut hi), p| {
        for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            lo[i] = lo[i].min(v);
            hi[i] = hi[i].max(v);
        }
        (lo, hi)
    })
}

fn near(got: [f64; 3], want: [f64; 3]) {
    assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3), "{got:?}, not {want:?}");
}

#[test]
fn the_column_is_behind_the_work_and_each_axis_moves_as_the_program_says() {
    let m = machine(VMC);
    let zero = posed(&m, [0.0; 3]);
    assert_eq!(zero.iter().filter(|b| b.part_id != "zone").count(), 19, "all the meshes");
    let (column, spindle, table) = (mesh(&zero, "bed", 1), mesh(&zero, "spindle", 0), mesh(&zero, "table", 0));
    assert!(column.0[1] > spindle.1[1] && column.0[1] > table.1[1], "the column is at +Y: {column:?}, {spindle:?}, {table:?}");
    // The table goes the other way, so the tool goes to + on the work; the head goes with Z.
    let moved = posed(&m, [100.0, 50.0, -30.0]);
    let (t, s) = (mesh(&moved, "table", 0), mesh(&moved, "spindle", 0));
    near(t.0, [table.0[0] - 100.0, table.0[1] - 50.0, table.0[2]]);
    near(s.0, [spindle.0[0], spindle.0[1], spindle.0[2] - 30.0]);
    near(mesh(&moved, "bed", 1).0, column.0);
}

#[test]
fn the_rails_of_the_saddle_carry_the_table() {
    let bodies = posed(&machine(VMC), [0.0; 3]);
    let (saddle, table) = (mesh(&bodies, "saddle", 0), mesh(&bodies, "table", 0));
    for n in [1, 2] {
        let rail = mesh(&bodies, "saddle", n);
        assert!((rail.0[2] - saddle.1[2]).abs() < 1e-3 && (rail.1[2] - table.0[2]).abs() < 1e-3, "rail {n} is between the two: {rail:?}");
        for under in [&saddle, &table] {
            assert!(rail.0[1] >= under.0[1] && rail.1[1] <= under.1[1], "rail {n} is inside {under:?}: {rail:?}");
        }
    }
}

/// The bodies of the 4-axis machine with X, Y and Z at `xyz` and A at `a` degrees.
fn turned(m: &MachineFile, [x, y, z]: [f64; 3], a: f64) -> Vec<Body> {
    m.urdf.as_ref().expect("a URDF model").model.pose(&[("X", x), ("Y", y), ("Z", z), ("A", a)]).expect("poses")
}

/// The first corner of the platter mesh: it is not on the centerline.
fn rim(bodies: &[Body]) -> [f64; 3] {
    let p = bodies.iter().find(|b| b.part_id == "platter").expect("a platter").triangles[0].a;
    [p.x, p.y, p.z]
}

fn middle((lo, hi): ([f64; 3], [f64; 3])) -> [f64; 3] {
    [0, 1, 2].map(|i| 0.5 * (lo[i] + hi[i]))
}

#[test]
fn the_a_unit_is_on_the_left_and_its_platter_faces_the_work() {
    let m = machine(VMC4);
    let bodies = turned(&m, [0.0; 3], 0.0);
    assert_eq!(bodies.iter().filter(|b| b.part_id != "zone").count(), 22, "all the meshes");
    let (table, unit) = (mesh(&bodies, "table", 0), mesh(&bodies, "table", 1));
    let (platter, hub) = (mesh(&bodies, "platter", 0), mesh(&bodies, "platter", 1));
    near([unit.0[0], unit.0[2], 0.0], [table.0[0], table.1[2], 0.0]);
    assert!((platter.0[0] - unit.1[0]).abs() < 1e-3 && (hub.0[0] - platter.1[0]).abs() < 1e-3, "unit, platter and hub to +X: {unit:?}, {platter:?}, {hub:?}");
    // The two lengths of the machine file are those of the model.
    let file = std::fs::read_to_string(at(VMC4)).expect("the machine file");
    let stated = |key: &str| -> f64 {
        let rest = file.split(&format!("\"{key}\": ")).nth(1).unwrap_or_else(|| panic!("{key} is not stated"));
        rest.split([',', ' ', '}']).next().and_then(|n| n.parse().ok()).expect("a number")
    };
    let (nose, axis) = (mesh(&bodies, "spindle", 2).0[2], middle(platter)[2]);
    near([nose - axis, axis - table.1[2], 0.0], [stated("nose_to_axis"), stated("axis_to_table"), 0.0]);
    // The same machine as the 3-axis one.
    let three = posed(&machine(VMC), [0.0; 3]);
    for (part, n) in [("bed", 1), ("table", 0), ("spindle", 2)] {
        near(mesh(&bodies, part, n).0, mesh(&three, part, n).0);
    }
}

#[test]
fn the_platter_turns_in_place_the_way_that_the_machine_file_states() {
    let m = machine(VMC4);
    let at0 = turned(&m, [0.0; 3], 0.0);
    let (c, from) = (middle(mesh(&at0, "platter", 0)), rim(&at0));
    // `axis` turns the tool relative to the work, so the work turns the other way.
    let axis = m.tree.parts.iter().find(|p| p.name == "A").and_then(|p| p.axis).expect("the A axis");
    let sense = -axis[0];
    let (y, z) = (from[1] - c[1], from[2] - c[2]);
    assert!(y.hypot(z) > 50.0, "the point is on the rim: {from:?}");
    for (a, want) in [(90.0, [-sense * z, sense * y]), (180.0, [-y, -z]), (-90.0, [sense * z, -sense * y])] {
        let bodies = turned(&m, [0.0; 3], a);
        let platter = middle(mesh(&bodies, "platter", 0));
        // The rim has corners, so its box is a little different at each turn.
        assert!(platter.iter().zip(c).all(|(p, q)| (p - q).abs() < 0.5), "A{a} moves the platter from {c:?} to {platter:?}");
        near(rim(&bodies), [from[0], c[1] + want[0], c[2] + want[1]]);
        near(mesh(&bodies, "table", 1).0, mesh(&at0, "table", 1).0);
    }
}

#[test]
fn an_indexed_program_on_the_platter_is_inside_the_machine() {
    let nc = tmp("vmc-indexed.nc", "G21 G90 G54\nT1 M6\nS6000 M3\nG0 X100 Y0 Z80\nG0 A90\nG1 Z45 F150\nG1 X115 Y40 F600\nG0 Z80\nM5\nM30\n");
    let mch = at(VMC4);
    // The place of the README: program zero is on the hub face and on the centerline.
    let out = text(&check(&[
        &nc, "--dialect", "rs274", "--machine", &mch, "--indexed-a", "+X", "--wcs", "G54=-205,-104,-310", "--start", "100,0,80",
        "--stock", "0,-50,-50,120,50,50", "--tools", "T1=10:flute=30:holder=40x50",
    ]));
    assert!(out.contains("PASS        machine limits: ") && out.contains("PASS        mechanical limits: "), "{out}");
    assert!(!out.contains("FAIL "), "{out}");
    let bodies = turned(&machine(VMC4), [-205.0, -104.0, -310.0], 0.0);
    let (nose, hub) = (mesh(&bodies, "spindle", 2), mesh(&bodies, "platter", 1));
    // The nose is a mesh with flat faces, so the middle of its box is not exact.
    let (got, want) = ([middle(nose)[0], middle(nose)[1], nose.0[2]], [hub.1[0], middle(hub)[1], middle(hub)[2]]);
    assert!(got.iter().zip(want).all(|(p, q)| (p - q).abs() < 0.1), "{got:?}, not {want:?}");
}

/// The check of one rapid to `to`, with G54 at machine zero. Only X and Y: the check
/// puts the spindle nose at the tool tip until #9060, so a Z row would hold that fault.
fn stop(name: &str, to: [i32; 3]) -> String {
    let [x, y, z] = to;
    let nc = tmp(name, &format!("G21 G90 G54\nT1 M6\nS1000 M3\nG0 X{x} Y{y} Z{z}\nM30\n"));
    let mch = at(VMC);
    text(&check(&[&nc, "--dialect", "rs274", "--machine", &mch, "--stock", "-9,-9,-20,9,9,-8", "--tools", "T1=10:flute=30:holder=40x50", "--wcs", "G54=0,0,0"]))
}

#[test]
fn each_real_stop_of_the_shipped_machine_is_judged() {
    let cases = [
        ("X", [635, 0, -200], [636, 0, -200]),
        ("X", [-635, 0, -200], [-636, 0, -200]),
        ("Y", [0, 254, -200], [0, 255, -200]),
        ("Y", [0, -254, -200], [0, -255, -200]),
    ];
    for (n, (axis, last, past)) in cases.into_iter().enumerate() {
        let out = stop(&format!("vmc-stop-in-{n}.nc"), last);
        assert!(out.contains("PASS        mechanical limits: "), "{last:?}:\n{out}");
        let out = stop(&format!("vmc-stop-past-{n}.nc"), past);
        assert!(out.contains(&format!("FAIL        mechanical limits: line 4: axis {axis} ")), "{past:?}:\n{out}");
        assert!(!out.contains("the stroke is"), "the travel of the machine file holds {past:?}:\n{out}");
    }
}
