//! Pins of `ring_arc_choice` (#9276): when a job runs a second time with
//! the ring arcs of `main`, and which of the two answers it gives.
//! Provenance: our own fixture, a round pocket meshed in 54 flats: the
//! arcs of the ring at its wall bow 0.0085 mm past the flats, over the
//! budget of the ring fit, so they go back to lines.

use std::cell::Cell;

use super::super::{run_job, run_settled};
use super::*;
use crate::commands::{History, ImportModel, SelectPost, SetSetupPost};
use crate::operation::{Tilt, collect_job};
use crate::schema::PostRef;
use crate::verify::FallbackCause;
use crate::{model, world::new_world};
use serde_json::{Value, json};

/// One operation of a kind that the choice is for, and the pocket that it
/// has lines in: so many flats on a circle of a radius, in a round block
/// that is 4 mm wider.
#[derive(Clone, Copy)]
struct Of {
    kind: &'static str,
    flats: usize,
    radius: f64,
    leave: f64,
    stepdown: f64,
    /// How far a tilted plane leans, degrees.
    lean: f64,
}

const OFFSET: Of = Of { kind: "offset2_d", flats: 54, radius: 6.0, leave: 0.0, stepdown: 1.0, lean: 25.0 };
/// The 2D Adaptive cuts rings where its load does not fit the pocket.
const KINDS: [Of; 3] = [OFFSET, Of { kind: "pocket", ..OFFSET }, Of { kind: "adaptive2_d", flats: 48, radius: 4.6, leave: 0.005, stepdown: 2.0, lean: 5.0 }];

/// A round block with the pocket in it, floor at Z 3, top at Z 5, turned
/// with the plane it is cut in.
fn stl(of: Of, plane: Tilt) -> String {
    let frame = plane.frame().expect("a plane");
    let (flats, radius, side) = (of.flats, of.radius, of.radius + 4.0);
    let point = |x: f64, y: f64, z: f64| {
        let p = frame.to_world(Point3::new(x, y, z));
        format!("vertex {:.6} {:.6} {:.6}\n", p.x, p.y, p.z)
    };
    let at = |r: f64, k: usize, z: f64| {
        let t = std::f64::consts::TAU * (k % flats) as f64 / flats as f64;
        point(r * t.cos(), r * t.sin(), z)
    };
    let mut s = String::from("solid part\n");
    let mut face = |v: [String; 3]| s.push_str(&format!("facet normal 0 0 0\nouter loop\n{}endloop\nendfacet\n", v.concat()));
    for k in 0..flats {
        let mut wall = |(r, z): (f64, f64), (q, w): (f64, f64)| {
            face([at(r, k, z), at(r, k + 1, z), at(q, k + 1, w)]);
            face([at(r, k, z), at(q, k + 1, w), at(q, k, w)]);
        };
        wall((side, 0.0), (side, 5.0)); // the side
        wall((side, 5.0), (radius, 5.0)); // the rim
        wall((radius, 5.0), (radius, 3.0)); // the pocket
        let centre = |z: f64| point(0.0, 0.0, z);
        face([centre(3.0), at(radius, k, 3.0), at(radius, k + 1, 3.0)]);
        face([centre(0.0), at(side, k + 1, 0.0), at(side, k, 0.0)]);
    }
    s + "endsolid part\n"
}

/// The job of a 2D Offset on the floor of the pocket.
fn job(tag: &str) -> GenJob {
    job_in(tag, OFFSET, None, [None; 2])
}

/// The job of a kind on that floor; in a plane, round and in the whole
/// part. The scripts are the post of the document and the setup's own.
fn job_in(tag: &str, of: Of, plane: Option<Tilt>, [document, own]: [Option<&str>; 2]) -> GenJob {
    let file = std::env::temp_dir().join(format!("camcraft-9276-{}-{tag}.stl", std::process::id()));
    std::fs::write(&file, stl(of, plane.unwrap_or(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] }))).expect("the part");
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, ImportModel::new(&file).expect("the part reads").renamed("part"));
    let _ = std::fs::remove_file(&file);
    let script = |name: &str, text: &str| {
        let post = file.with_extension(name);
        std::fs::write(&post, text).expect("the script");
        PostRef::File(post.display().to_string())
    };
    if let Some(text) = document {
        h.execute(&world, SelectPost::new(&world, script("cps", text)).expect("a post"));
    }
    let mut call = |name: &str, args: Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
        let reply: Value = serde_json::from_str(&crate::mcp::answer_live(&world, &mut h, None, &line).reply.expect("a reply")).expect("json");
        assert_eq!(reply["result"]["isError"].as_bool(), Some(false), "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    };
    if own.is_some() {
        call("add_setup", json!({ "name": "First" })); // an operation without a setup would read this one
    }
    call("add_setup", json!({ "name": "Top" }));
    call("fit_stock", json!({ "sides": [1.0, 1.0, 1.0, 1.0, 0.0, 0.0] }));
    call("add_tool", json!({ "name": "t", "definition": { "kind": "end_mill", "diameter": 2.0, "corner_r": 0.0, "flutes": 2, "flute_len": 22.0, "shank_d": 2.0, "shank_len": 40.0, "rpm": 12000.0, "feed": 1000.0, "material_group": "wood", "tool_material": "carbide", "holder_d": 20.0, "holder_len": 25.0 } }));
    let z = |end: &str, up: f64| json!({ "reference": end, "offset": up });
    let (top, floor) = if plane.is_some() { (z("top_of_model", 0.0), z("bottom_of_model", 3.0)) } else { (z("bottom_of_selection", 2.0), z("bottom_of_selection", 0.0)) };
    let mut params = json!({ "stepdown": of.stepdown, "stock_to_leave": of.leave, "plunge_feed": 300.0, "entry": "plunge", "top_z": top, "bottom_z": floor });
    match of.kind {
        "adaptive2_d" => (params["entry"], params["optimal_load"]) = (json!("helix"), json!(0.5)),
        kind => {
            params["stepover"] = json!(0.9);
            if kind == "pocket" {
                params["strategy"] = json!("waterline");
            }
        }
    }
    if let Some(t) = plane {
        params["tilt"] = json!({ "a_deg": t.a_deg, "b_deg": t.b_deg, "origin": t.origin });
    }
    call("add_operation", json!({ "kind": of.kind, "tool": "t", "source": "part", "name": "R", "params": params }));
    if plane.is_none() {
        let faces = call("list_features", json!({ "model": "part", "kinds": ["faces"], "limit": 500 }));
        let floor = |f: &&Value| f["facing"] == json!("up") && f["bounds"]["min"][2].as_f64().is_some_and(|z| (z - 3.0).abs() < 1e-4);
        let floor: Vec<Value> = faces["faces"].as_array().expect("faces").iter().filter(floor).map(|f| json!({ "model": "part", "id": f["id"] })).collect();
        call("set_operation_geometry", json!({ "operation": "R", "picks": floor }));
    }
    if let Some(text) = own {
        h.execute(&world, SetSetupPost::new(&world, "Top", Some(script("own.cps", text))).expect("a post of its own"));
    }
    let op = model::operation_of(&world, &model::find_by_name(&world, "R").expect("the operation")).expect("the operation");
    let job = collect_job(&world, &op, "R").expect("a job");
    for name in ["cps", "own.cps"] {
        let _ = std::fs::remove_file(file.with_extension(name));
    }
    job
}

/// Whether a path is the one of `main`: 54 moves. With arcs of the ring
/// at the wall put back to lines it has more.
fn of_main(t: &Toolpath) -> bool {
    t.moves.len() == 54
}

/// The answer of a job that gives what `says` makes of its path, and how
/// often it ran. `says` gets the path with no finding on it, and whether
/// it has the arcs of `main`.
fn answer(job: GenJob, says: impl Fn(bool, Toolpath) -> Made) -> (Made, usize) {
    let runs = Cell::new(0);
    let made = settled(job, |j| {
        runs.set(runs.get() + 1);
        let (path, _) = run_settled(j)?;
        says(of_main(&path), path)
    });
    (made, runs.get())
}

fn refused(why: &str) -> Made {
    Err(GenError::Invalid(why.into()))
}

/// The first and the last cut of a path.
fn cuts(t: &Toolpath) -> (usize, usize) {
    let cut = |m: &crate::cl::Move| m.kind != crate::cl::MoveKind::Rapid;
    (t.moves.iter().position(cut).expect("a cut"), t.moves.iter().rposition(cut).expect("a cut"))
}

// Nothing to say, or only what the planner's notes say already: one run,
// and the path keeps its lines.
#[test]
fn a_path_with_nothing_to_say_is_made_once() {
    let (made, runs) = answer(job("once"), |_, t| Ok((t, vec![])));
    let (path, _) = made.expect("a path");
    assert!(!of_main(&path) && runs == 1);
    let of_notes = |t: Toolpath| { let at = cuts(&t).0; Ok((t, vec![Warning::StrategyFallback { at, areas: 1, cause: FallbackCause::Adaptive }, Warning::StandInDive { at, dives: 1 }])) };
    let (made, runs) = answer(job("notes"), |_, t| of_notes(t));
    assert!(runs == 1 && made.is_ok_and(|(t, _)| !of_main(&t)));
    // With the arcs of main there is no second path to ask.
    let (made, runs) = ring_arc_twin::with_main(|| answer(job("main"), |main, _| refused(if main { "arcs" } else { "lines" })));
    assert_eq!((made, runs), (refused("arcs"), 1));
}

// A refusal, a finding or a note that `main` does not have: the answer is
// the one of `main`, as it is.
#[test]
fn what_main_does_not_have_gives_the_answer_of_main() {
    type Says<'a> = &'a dyn Fn(bool, Toolpath) -> Made;
    let one = job("new");
    let with = |t: Toolpath, w: Vec<Warning>| Ok((t, w));
    let ramp = |at, mm| Warning::RampTooSteep { at, deg: 9.0, limit_deg: 3.0, mm };
    let said = |mut t: Toolpath, n: &str, w: Vec<Warning>| { t.notes.push(n.into()); Ok((t, w)) };
    let says: [(&str, Says); 11] = [
        ("refused", &|main, t| if main { with(t, vec![]) } else { refused("lines") }),
        ("both refused", &|main, _| refused(if main { "arcs" } else { "lines" })),
        ("main refused", &|main, t| if main { refused("arcs") } else { let at = cuts(&t).1; with(t, vec![Warning::Gouge { at }]) }),
        ("a finding", &|main, t| { let at = cuts(&t).0; with(t, if main { vec![] } else { vec![Warning::Gouge { at }] }) }),
        ("of another kind", &|main, t| { let at = cuts(&t).0; with(t, vec![if main { Warning::RapidInStock { at } } else { Warning::Gouge { at } }]) }),
        ("with another number", &|main, t| { let at = cuts(&t).0; with(t, vec![ramp(at, if main { 0.1 } else { 0.2 })]) }),
        ("at another move", &|main, t| { let (a, b) = cuts(&t); with(t, vec![Warning::Gouge { at: if main { a } else { b } }]) }),
        ("twice", &|main, t| { let at = cuts(&t).0; with(t, vec![Warning::Gouge { at }; if main { 1 } else { 2 }]) }),
        ("a carried stock is reached at another move", &|main, t| said(t, &format!("{CARRIED_OUTSIDE_DECLARED} (feed move {})", if main { 5 } else { 9 }), vec![])),
        ("a carried stock is not reached", &|main, t| said(t, if main { CARRIED_OUTSIDE_DECLARED } else { CARRIED_OUTSIDE_NOTED }, vec![])),
        ("with another note", &|main, t| { let at = cuts(&t).0; said(t, if main { "a note" } else { "another note" }, vec![Warning::Gouge { at }]) }),
    ];
    for (what, says) in says {
        let (made, runs) = answer(one.clone(), says);
        assert_eq!(runs, 2, "{what}");
        let (main, _) = ring_arc_twin::with_main(|| answer(one.clone(), says));
        assert_eq!(made, main, "{what}");
    }
}

// The same finding at the same move, which has another number in the list:
// the path keeps its lines. What only `main` has does not count.
#[test]
fn a_finding_that_main_has_too_keeps_the_lines() {
    let one = job("same");
    let link = |t: &Toolpath| t.moves.iter().rposition(|m| m.kind == crate::cl::MoveKind::Rapid).expect("a link");
    let (made, runs) = answer(one.clone(), |main, mut t| {
        let (first, last) = (cuts(&t).0, link(&t));
        let mut found = vec![Warning::RapidInStock { at: last }, Warning::Crossing { moves: [first, last] }, Warning::PlungeTooDeep { at: first, mm: 1.0, limit_mm: 0.5 }];
        if main {
            found.reverse();
            found.push(Warning::Gouge { at: first });
            t.notes.push("a note of main".into());
        }
        Ok((t, found))
    });
    let (path, found) = made.expect("a path");
    assert!(runs == 2 && !of_main(&path) && found.len() == 3);
    let main = ring_arc_twin::with_main(|| run_settled(one)).expect("the path of main").0;
    assert!(link(&main) < link(&path), "control: the link has another number");
}

// A cancelled job is not made again, and one that is cancelled in the
// second run gives no path.
#[test]
fn a_cancelled_job_stays_cancelled() {
    let one = job("cancel");
    assert_eq!(answer(one.clone(), |_, _| Err(GenError::Cancelled)), (Err(GenError::Cancelled), 1));
    let (made, runs) = answer(one, |main, _| if main { Err(GenError::Cancelled) } else { refused("lines") });
    assert_eq!((made, runs), (Err(GenError::Cancelled), 2));
}

/// A plane that leans by `b_deg`.
fn plane(b_deg: f64) -> Option<Tilt> {
    Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg, origin: [0.0; 3] })
}

/// How often `settled` runs `job` where every path but `main` is refused,
/// and what it gives.
fn runs_of(job: GenJob, main: &Toolpath) -> (Made, usize) {
    let runs = Cell::new(0);
    let made = settled(job, |j| {
        runs.set(runs.get() + 1);
        run_settled(j).and_then(|(path, _)| if path == *main { Ok((path, vec![])) } else { refused("lines") })
    });
    (made, runs.get())
}

/// The path of a job, and the one with the arcs of `main`.
fn both(job: &GenJob) -> (Toolpath, Toolpath) {
    let path = |made: Made| made.expect("a path").0;
    (path(run_settled(job.clone())), path(ring_arc_twin::with_main(|| run_settled(job.clone()))))
}

// Each of the three kinds that the ring fit is for has the choice.
#[test]
fn each_kind_with_lines_runs_again_when_it_is_refused() {
    for of in KINDS {
        let one = job_in(of.kind, of, plane(0.0), [None; 2]);
        let (lines, main) = both(&one);
        assert_ne!(lines, main, "{}: control: it has lines", of.kind);
        assert_eq!(runs_of(one, &main), (Ok((main, vec![])), 2), "{}", of.kind);
    }
}

// Tilted, each arc goes to chords after the choice, so a job of each kind
// has the path of `main`, move for move, and is made once. A plane that
// stands upright keeps its arcs, and the lines with them.
#[test]
fn a_tilted_plane_has_the_path_of_main() {
    for of in KINDS {
        let tilted = job_in(&format!("tilted-{}", of.kind), of, plane(of.lean), [None; 2]);
        let (lines, main) = both(&tilted);
        assert!(lines != main && lines.moves.iter().all(|m| m.arc.is_none()), "{}: control: other chords", of.kind);
        assert_eq!(runs_of(tilted, &main), (Ok((main, vec![])), 1), "{}", of.kind);
    }
    let upright = job_in("upright", OFFSET, plane(0.0), [None; 2]);
    let (lines, main) = both(&upright);
    assert!(lines != main && run_job(upright).is_ok_and(|(t, _)| t == lines));
}

// A post script that states `linearizeArcs` turns the arcs into chords in
// the program: the path of `main`, move for move. The script as we ship it
// posts arcs, and the lines stay.
#[test]
fn a_script_that_writes_chords_has_the_path_of_main() {
    let ours = crate::posting::builtin_post_text("LinuxCNC").expect("the script");
    let chords = job_in("chords", OFFSET, None, [Some(&format!("{ours}\nlinearizeArcs = true;\n")), None]);
    let (lines, main) = both(&chords);
    assert!(!of_main(&lines) && of_main(&main), "control: it has lines");
    assert_eq!(runs_of(chords.clone(), &main), (Ok((main.clone(), vec![])), 1));
    assert!(run_job(chords).is_ok_and(|(t, _)| t == main));
    assert!(run_job(job_in("arcs", OFFSET, None, [Some(ours), None])).is_ok_and(|(t, _)| t == lines));
}

// The script that counts is the one that the setup posts through: its own
// post where it has one, whatever the post of the document says.
#[test]
fn the_post_of_the_setup_itself_decides_before_the_one_of_the_document() {
    let ours = crate::posting::builtin_post_text("LinuxCNC").expect("the script");
    let chords = format!("{ours}\nlinearizeArcs = true;\n");
    let own = job_in("own-chords", OFFSET, None, [Some(ours), Some(&chords)]);
    let (lines, main) = both(&own);
    assert_ne!(lines, main, "control: it has lines");
    assert!(run_job(own).is_ok_and(|(t, _)| t == main), "the setup's own script writes chords");
    let own = job_in("own-arcs", OFFSET, None, [Some(&chords), Some(ours)]);
    assert!(run_job(own).is_ok_and(|(t, _)| t == lines), "the setup's own script writes arcs");
}

// The name alone is enough, in a comment or set to false: what the script
// makes of it is known only when it runs.
#[test]
fn a_script_that_only_names_the_chords_counts_as_one_that_writes_them() {
    let ours = crate::posting::builtin_post_text("LinuxCNC").expect("the script");
    assert!(!job_in("no-name", OFFSET, None, [Some(ours), None]).chorded, "control: the script as we ship it");
    for (tag, line) in [("comment", "// linearizeArcs"), ("false", "linearizeArcs = false;")] {
        assert!(job_in(tag, OFFSET, None, [Some(&format!("{ours}\n{line}\n")), None]).chorded, "{line}");
    }
}
