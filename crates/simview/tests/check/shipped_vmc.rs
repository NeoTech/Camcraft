//! #9069: the shipped generic VMC with its URDF model and all its meshes,
//! loaded and posed as `camcraft-sim check --machine` does it: the column is
//! behind the work, each axis moves the tool the way that the program says,
//! the rails carry the table, and the real stops are judged.
//!
//! Gate map: covers camcraft-simview src/check; assets/machines/generic-vmc.
//!
//! Provenance: our own tests over our own machine (its README).

use camcraft_sim::machine_model::Body;
use camcraft_simview::check::inputs::{read_machine, MachineFile};

use super::{at, check, text, tmp};

const VMC: &str = "assets/machines/generic-vmc.mch";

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
