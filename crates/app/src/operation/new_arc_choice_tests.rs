//! Pins of `new_arc_choice` (#8738): when a 2D Contour beside a "Do not touch" item runs
//! a second time without its new arcs, and which of the two answers it gives.
//! Provenance: our own fixture, the wall of issue #8664 as a hole in a plate.

use std::cell::Cell;
use std::fmt::Write as _;

use super::super::{collect_job, run_both, run_job};
use super::*;
use crate::cl::MoveKind;
use crate::commands::{GenerateOperation, History, ImportModel, SelectPost, SetSetupPost};
use crate::geometry::Point3;
use crate::operation::{OpStatus, status_of};
use crate::schema::PostRef;
use crate::{model, world::new_world};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

type P = [f64; 3];

/// The solid from `z0` to `z1` between two rings, point by point. A ring of one point
/// gives a full solid. The solid stands in the plane of `tilt`.
pub(super) fn between(out: &[[f64; 2]], hole: &[[f64; 2]], (z0, z1): (f64, f64), tilt: Option<Tilt>) -> String {
    let plane = tilt.map(|t| t.frame().expect("a plane"));
    let world = |[x, y, z]: P| plane.map_or([x, y, z], |f| { let q = f.to_world(Point3::new(x, y, z)); [q.x, q.y, q.z] });
    let mut s = String::from("solid part\n");
    let n = out.len();
    let at = |ring: &[[f64; 2]], k: usize, z: f64| { let [x, y] = ring[k % ring.len()]; [x, y, z] };
    let mut quad = |a: P, b: P, c: P, d: P| {
        for t in [[a, b, c], [a, c, d]].into_iter().filter(|[a, b, c]| a != b && b != c && c != a) {
            let v: String = t.iter().map(|&q| world(q)).map(|[x, y, z]| format!("vertex {x:.6} {y:.6} {z:.6}\n")).collect();
            write!(s, "facet normal 0 0 0\nouter loop\n{v}endloop\nendfacet\n").expect("text");
        }
    };
    for k in 0..n {
        quad(at(out, k, z0), at(out, k + 1, z0), at(out, k + 1, z1), at(out, k, z1));
        quad(at(hole, k + 1, z0), at(hole, k, z0), at(hole, k, z1), at(hole, k + 1, z1));
        quad(at(out, k, z1), at(out, k + 1, z1), at(hole, k + 1, z1), at(hole, k, z1));
        quad(at(hole, k, z0), at(hole, k + 1, z0), at(out, k + 1, z0), at(out, k, z0));
    }
    s + "endsolid part\n"
}

/// A 2D Contour of a plate with a hole 60 mm wide. The lower side of the hole bows out
/// with R40, in 200 facets that are 0.0004 mm deep. A box stands on that side. The mesh
/// has the known chord error `chord` (mm), and the contour the start point `start`.
fn job(tag: &str, chord: Option<f64>, start: Option<[f64; 2]>) -> GenJob {
    collected(&bench(tag, chord, start, None, &[]).0)
}

/// The job of the operation as the document is now.
fn collected(world: &World) -> GenJob {
    let op = model::operation_of(world, &model::find_by_name(world, "C").expect("the operation")).expect("the operation");
    collect_job(world, &op, "C").expect("a job")
}

/// The document of [`job`] in the last of `setups`, or of all contours of that plate in
/// the plane of `tilt`.
fn bench(tag: &str, chord: Option<f64>, start: Option<[f64; 2]>, tilt: Option<Tilt>, setups: &[&str]) -> (World, History) {
    let y = (40.0f64 * 40.0 - 30.0 * 30.0).sqrt();
    let (a0, a1) = ((-y).atan2(-30.0), (-y).atan2(30.0));
    let mut hole: Vec<[f64; 2]> = (0..=200).map(|k| a0 + (a1 - a0) * f64::from(k) / 200.0).map(|a| [40.0 * a.cos(), y + 40.0 * a.sin()]).collect();
    hole.extend([[30.0, 40.0], [0.0, 40.0], [-30.0, 40.0]]);
    // Seen from (0, 13), each point of the hole has one of the square round it.
    let out: Vec<[f64; 2]> = hole.iter().map(|[x, y]| (*x, y - 13.0)).map(|(x, y)| (x, y, 60.0 / x.abs().max(y.abs()))).map(|(x, y, k)| [k * x, 13.0 + k * y]).collect();
    let (world, mut h) = (new_world(), History::default());
    let box_of = [[-35.0, -17.0], [3.0, -17.0], [3.0, 5.0], [-35.0, 5.0]];
    for (name, chord, text) in [("part", chord, between(&out, &hole, (0.0, 10.0), tilt)), ("item", None, between(&box_of, &[[-16.0, -6.0]], (-5.0, 20.0), tilt))] {
        let file = std::env::temp_dir().join(format!("camcraft-8738-{}-{tag}-{name}.stl", std::process::id()));
        std::fs::write(&file, text).expect("the model");
        h.execute(&world, ImportModel::new(&file).expect("the model reads").renamed(name).with_fidelity(chord));
        let _ = std::fs::remove_file(&file);
    }
    let mut call = |name: &str, args: Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
        let reply: Value = serde_json::from_str(&crate::mcp::answer_live(&world, &mut h, None, &line).reply.expect("a reply")).expect("json");
        assert_eq!(reply["result"]["isError"].as_bool(), Some(false), "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    };
    for name in setups {
        call("add_setup", json!({ "name": name }));
    }
    call("set_stock", json!({ "from_model": "part" }));
    call("add_tool", json!({ "name": "t", "definition": { "kind": "end_mill", "diameter": 6.0, "corner_r": 0.0, "flutes": 2, "flute_len": 16.0, "shank_d": 6.0, "shank_len": 30.0, "holder_d": 28.0, "holder_len": 20.0, "rpm": 9000.0, "feed": 900.0, "material_group": "aluminum", "tool_material": "carbide" } }));
    let z = |z: f64| json!({ "reference": "fixed", "offset": z });
    call("add_operation", json!({ "kind": "2D Contour", "tool": "t", "source": "part", "name": "C", "params": {
        "stock_to_leave": 0.0, "stepdown": 5.0, "climb": false, "tolerance": 0.01, "tab_count": 0, "lead": "none", "entry": "plunge",
        "picks": { "start": start.into_iter().collect::<Vec<_>>() },
        "tilt": tilt.map(|t| json!({ "a_deg": t.a_deg, "b_deg": t.b_deg, "origin": t.origin })),
        "top_z": z(10.0), "bottom_z": z(0.0), "retract_z": z(12.0), "clearance_z": z(35.0) } }));
    // Only the hole: an arc round a corner of the outline is a gouge on such a mesh.
    let chains = call("list_features", json!({ "model": "part", "kinds": ["chains"], "limit": 100 }));
    let of_hole = |c: &&Value| c["bounds"]["min"][2] == json!(10.0) && c["bounds"]["max"][1].as_f64().is_some_and(|y| (0.0..=40.0).contains(&y)) && c["bounds"]["max"][0].as_f64().is_some_and(|x| x.abs() <= 30.0);
    let rim: Vec<Value> = chains["chains"].as_array().expect("chains").iter().filter(of_hole).map(|c| json!({ "model": "part", "id": c["id"] })).collect();
    if tilt.is_none() {
        call("set_operation_geometry", json!({ "operation": "C", "picks": rim }));
    }
    let faces = call("list_features", json!({ "model": "item", "kinds": ["faces"], "limit": 100 }));
    let picks: Vec<Value> = faces["faces"].as_array().expect("faces").iter().map(|f| json!({ "model": "item", "id": f["id"] })).collect();
    call("set_operation_do_not_touch", json!({ "operation": "C", "clearance": 1.0, "picks": picks }));
    (world, h)
}

/// `job` with no new arc in a path that it makes.
fn plain(job: &GenJob) -> GenJob {
    with(job.clone(), &NewArcs::none())
}

/// `job` as one whose arcs do not reach the machine.
fn chorded(job: &GenJob) -> GenJob {
    GenJob { chorded: true, ..job.clone() }
}

fn arcs(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.arc.is_some()).count()
}

fn gouges(found: &[Warning]) -> usize {
    found.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count()
}

#[test]
fn a_gouge_of_a_new_arc_gives_the_lines() {
    // The known error of the mesh is 0.0147 mm, 0.0097 mm over what the importer
    // promises. So the gouge allowance is 0.0003 mm, and the arcs are 0.0004 mm deep.
    let coarse = job("coarse", Some(0.0147), None);
    let (ours, found) = run_both(coarse.clone()).expect("a path");
    let lines = run_both(plain(&coarse)).expect("a path");
    assert!(gouges(&found) > 0, "control: the arcs are refused: {found:?}");
    assert!(gouges(&lines.1) == 0 && arcs(&lines.0) < arcs(&ours), "control: the lines are not: {:?}", lines.1);
    assert_eq!(run_job(coarse), Ok(lines));
    // With a fine mesh the arcs stay.
    let (path, found) = run_job(job("fine", None, None)).expect("a path");
    assert!(path.moves == ours.moves && gouges(&found) == 0, "{found:?}");
}

#[test]
fn a_start_point_on_a_new_arc_is_the_one_of_the_lines() {
    let one = job("start", None, Some([20.0, -5.0]));
    let lines = run_job(chorded(&one)).expect("a path");
    let (path, found) = run_job(one).expect("a path");
    assert!(arcs(&path) > arcs(&lines.0) && found == lines.1, "{found:?}");
    let downs = |t: &Toolpath| t.moves.iter().filter(|m| m.kind != MoveKind::Feed || m.from.z != m.to.z).copied().collect::<Vec<_>>();
    assert_eq!(downs(&path), downs(&lines.0));
    // The item opens the ring, so no plunge is at the point: an arc ends there.
    let at = path.moves.iter().filter(|m| m.arc.is_some()).map(|m| f64::hypot(m.to.x - 20.0, m.to.y + 5.0));
    assert!(at.fold(f64::INFINITY, f64::min) < 1.0, "{:?}", path.moves);
}

/// The answer of a job that gives what `says` makes of its path, and how often it ran.
/// `says` gets whether the path has its new arcs.
fn answer(job: &GenJob, says: impl Fn(bool, Toolpath) -> Made) -> (Made, usize) {
    let runs = Cell::new(0);
    let made = settled(job.clone(), |j| {
        runs.set(runs.get() + 1);
        let (path, _) = run_both(j)?;
        says(arcs(&path) > PLAIN, path)
    });
    (made, runs.get())
}

/// The arcs that the path has without the new ones.
const PLAIN: usize = 0;

fn refused(why: &str) -> Made {
    Err(GenError::Invalid(why.into()))
}

/// The first and the last plunge: moves of both paths.
fn plunges(t: &Toolpath) -> (usize, usize) {
    let down = |m: &crate::cl::Move| m.kind == MoveKind::Plunge;
    (t.moves.iter().position(down).expect("a plunge"), t.moves.iter().rposition(down).expect("a plunge"))
}

#[test]
fn the_arcs_stay_where_the_lines_have_the_same_findings() {
    let one = job("same", None, None);
    let with = |t: Toolpath, w: Vec<Warning>| Ok((t, w));
    // Nothing to say, or a note of the planner said again: one run.
    let once: [&dyn Fn(bool, Toolpath) -> Made; 2] = [&|_, t| with(t, vec![]), &|_, t| { let at = plunges(&t).0; with(t, vec![Warning::StandInDive { at, dives: 1 }]) }];
    for says in once {
        let (made, runs) = answer(&one, says);
        assert!(runs == 1 && made.is_ok_and(|(t, _)| arcs(&t) > PLAIN));
    }
    // The same findings of the same moves, which have other numbers in the list. What
    // only the lines have does not count.
    let (made, runs) = answer(&one, |new, mut t| {
        let (first, last) = plunges(&t);
        let mut found = vec![Warning::RapidInStock { at: last }, Warning::Crossing { moves: [first, last] }];
        if !new {
            found.reverse();
            found.push(Warning::Gouge { at: first });
            t.notes.push("feed move 7 is slow".into());
        }
        with(t, found)
    });
    let (path, found) = made.expect("a path");
    assert!(runs == 2 && arcs(&path) > PLAIN && found.len() == 2);
}

#[test]
fn what_the_lines_do_not_have_gives_the_answer_of_the_lines() {
    type Says<'a> = &'a dyn Fn(bool, Toolpath) -> Made;
    let one = job("new", None, None);
    let with = |t: Toolpath, w: Vec<Warning>| Ok((t, w));
    let ramp = |at, mm| Warning::RampTooSteep { at, deg: 9.0, limit_deg: 3.0, mm };
    let said = |mut t: Toolpath, n: &str| { t.notes.push(n.into()); Ok((t, vec![])) };
    let says: [(&str, Says); 11] = [
        ("refused", &|new, t| if new { refused("arcs") } else { with(t, vec![]) }),
        ("both refused", &|new, _| refused(if new { "arcs" } else { "lines" })),
        ("the lines refused", &|new, t| if new { let at = plunges(&t).0; with(t, vec![Warning::Gouge { at }]) } else { refused("lines") }),
        ("a finding", &|new, t| { let at = plunges(&t).0; with(t, if new { vec![Warning::Gouge { at }] } else { vec![] }) }),
        ("of another kind", &|new, t| { let at = plunges(&t).0; with(t, vec![if new { Warning::Gouge { at } } else { Warning::RapidInStock { at } }]) }),
        ("with another number", &|new, t| { let at = plunges(&t).0; with(t, vec![ramp(at, if new { 0.2 } else { 0.1 })]) }),
        ("of another move", &|new, t| { let (a, b) = plunges(&t); with(t, vec![Warning::Gouge { at: if new { b } else { a } }]) }),
        ("of no move", &|_, t| { let at = t.moves.len(); with(t, vec![Warning::Gouge { at }]) }),
        ("two times", &|new, t| { let at = plunges(&t).0; with(t, vec![Warning::Gouge { at }; if new { 2 } else { 1 }]) }),
        ("a note of another move", &|new, t| said(t, if new { "feed move 9 is slow" } else { "feed move 30 is slow" })),
        ("a carried stock that no move reaches", &|new, t| said(t, if new { CARRIED_OUTSIDE_NOTED } else { CARRIED_OUTSIDE_DECLARED })),
    ];
    for (what, says) in says {
        let (made, runs) = answer(&one, says);
        assert_eq!(runs, 2, "{what}");
        let lines = run_both(plain(&one)).and_then(|(t, _)| says(false, t));
        assert_eq!(made, lines, "{what}");
    }
    // Without new arcs there is no second path to ask.
    let none = |job: &GenJob| answer(job, |new, _| refused(if new { "arcs" } else { "lines" }));
    assert_eq!(none(&chorded(&one)), (refused("lines"), 1));
    let mut fine = one.clone();
    if let OpParams::Contour { tolerance, .. } = &mut fine.params { *tolerance = 1e-5; }
    assert_eq!(none(&fine), (refused("lines"), 1), "a tolerance that no arc keeps");
    let mut no_item = one;
    no_item.avoid = None;
    assert_eq!(none(&no_item).1, 1, "and no item");
}

#[test]
fn a_cancelled_job_stays_cancelled() {
    let one = job("cancel", None, None);
    assert_eq!(answer(&one, |_, _| Err(GenError::Cancelled)), (Err(GenError::Cancelled), 1));
    let (made, runs) = answer(&one, |new, _| if new { refused("arcs") } else { Err(GenError::Cancelled) });
    assert_eq!((made, runs), (Err(GenError::Cancelled), 2));
}

/// The job has the path of the lines, made once, and with the arcs it would have another.
fn has_the_lines(one: &GenJob) {
    let lines = run_job(chorded(one));
    let mut with = one.clone();
    with.chorded = false;
    assert_ne!(run_job(with).expect("a path").0.moves, lines.as_ref().expect("a path").0.moves, "control: the arcs change the path");
    let (made, runs) = answer(one, |_, t| Ok((t, vec![Warning::Gouge { at: 0 }])));
    assert!(runs == 1 && made.is_ok());
    assert_eq!(run_job(one.clone()), lines);
}

#[test]
fn a_tilted_plane_has_no_new_arc() {
    let plane = |a_deg, b_deg| Some(Tilt { basis_version: 1, a_deg, b_deg, origin: [0.0; 3] });
    for (tag, tilt) in [("side", plane(90.0, 0.0)), ("lean", plane(5.0, 0.0)), ("under", plane(0.0, 180.0))] {
        has_the_lines(&collected(&bench(tag, None, None, tilt, &[]).0));
    }
    // A plane that stands upright posts its arcs, the new ones too.
    let level = collected(&bench("level", None, None, plane(0.0, 0.0), &[]).0);
    let lines = run_job(chorded(&level)).expect("a path").0;
    assert!(arcs(&run_job(level).expect("a path").0) > arcs(&lines));
}

/// A post script of the user.
pub(super) struct Script(std::path::PathBuf);

impl Script {
    pub(super) fn new(tag: &str) -> Self {
        let script = Self(std::env::temp_dir().join(format!("camcraft-8738-{}-{tag}.cps", std::process::id())));
        script.write("");
        script
    }

    /// The script is LinuxCNC's with `more`.
    pub(super) fn write(&self, more: &str) {
        let ours = crate::posting::builtin_post_text("LinuxCNC").expect("the script");
        std::fs::write(&self.0, format!("{ours}\n{more}\n")).expect("the script");
    }

    pub(super) fn post(&self) -> PostRef {
        PostRef::File(self.0.display().to_string())
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The script may choose later, from an option, so its name for it is enough.
pub(super) const CHORDS: &str = "function later() { linearizeArcs = getProperty(\"lines\"); }";

/// The operation reads `status`, and only where it is up to date its job has new arcs.
fn reads(world: &World, status: OpStatus) {
    let one = collected(world);
    assert_eq!(status_of(world, &model::find_by_name(world, "C").expect("the operation")), status);
    if status == OpStatus::Stale {
        return has_the_lines(&one);
    }
    assert!(!one.chorded && arcs(&run_job(one).expect("a path").0) > PLAIN);
}

#[test]
fn a_script_that_can_post_chords_has_no_new_arc() {
    let (world, mut h) = bench("script", None, None, None, &[]);
    h.execute(&world, GenerateOperation::new(&world, "C").expect("a path"));
    reads(&world, OpStatus::Ok);
    let script = Script::new("document");
    h.execute(&world, SelectPost::new(&world, script.post()).expect("a post"));
    reads(&world, OpStatus::Ok);
    script.write(CHORDS);
    reads(&world, OpStatus::Stale);
    script.write("");
    reads(&world, OpStatus::Ok);
}

// Where the setup of the operation has a post of its own, the one of the document says
// nothing, for the job and for the stamp.
#[test]
fn the_script_of_the_setup_itself_counts() {
    let (world, mut h) = bench("own", None, None, None, &["First", "Second"]);
    let (document, own) = (Script::new("under-own"), Script::new("own"));
    h.execute(&world, SelectPost::new(&world, document.post()).expect("a post"));
    h.execute(&world, SetSetupPost::new(&world, "Second", Some(own.post())).expect("a post of its own"));
    h.execute(&world, GenerateOperation::new(&world, "C").expect("a path"));
    document.write(CHORDS);
    reads(&world, OpStatus::Ok);
    own.write(CHORDS);
    reads(&world, OpStatus::Stale);
}
