//! Pins of the flat turns of #8658 in the app (#8807): a clamp that is not picked, a copy
//! of a pattern folder and a body beside the tool take no program away that posts without
//! the turns, and `flat_turn_choice` gives the answer without them where a law says more.
//! Provenance: our own fixtures, a square window in a plate; no vendor material.

use std::cell::Cell;

use super::*;
use crate::commands::{DxfOptions, GenerateOperation, History, ImportDxf, ImportModel};
use crate::geometry::{Mesh, Point3, Triangle, cube};
use crate::operation::{OpStatus, status_of};
use crate::posting::verification_gate;
use crate::{model, world::new_world};
use camcraft_motion::parallel::batch_map;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

type Box3 = ([f64; 3], [f64; 3]);

/// A window in a plate of 12 mm, cut by a D6 end mill in steps of 4 mm with a helix.
#[derive(Clone, Copy)]
struct Window {
    /// The corner of the square that the others come from in quarter turns.
    corner: [f64; 2],
    helix: f64,
    entry: &'static str,
    lead: f64,
    item: Box3,
}

/// The planner lays no turn here: it would go up to 0.7 mm under all other moves, and a
/// clamp can stand there.
const LOW: Window = Window { corner: [14.557, 30.614], helix: 8.0, entry: "ramp", lead: 0.0, item: ([-25.0, -7.0, -6.0], [-21.0, -3.0, 0.0]) };
/// A clamp under that turn. All other moves clear it.
const CLAMP: Box3 = ([4.0, -6.0, -8.0], [6.0, -4.0, 8.3]);
/// The planner lays a turn here.
const TURN: Window = Window { corner: [20.0, 20.0], helix: 10.0, entry: "helix", lead: 3.0, item: ([-11.0, -10.0, -18.0], [-7.0, -6.0, 7.0]) };

fn solid((lo, hi): Box3, dx: f64) -> Vec<Triangle> {
    cube(Point3::new(lo[0] + dx, lo[1], lo[2]), Point3::new(hi[0] + dx, hi[1], hi[2])).facets.to_vec()
}

/// A plate 90 mm wide and 12 mm thick with a square window, moved by `dx`.
fn plate([x, y]: [f64; 2], dx: f64) -> Vec<Triangle> {
    let ring = |[x, y]: [f64; 2]| [[x, y], [-y, x], [-x, -y], [y, -x]];
    let (out, hole) = (ring([45.0, 45.0]), ring([x, y]));
    let at = |[x, y]: [f64; 2], z: f64| Point3::new(x + dx, y, z);
    let mut all = Vec::new();
    for k in 0..4 {
        let (a, b, c, d) = (out[k], out[(k + 1) % 4], hole[(k + 1) % 4], hole[k]);
        for [p, q, r, s] in [
            [at(a, 0.0), at(b, 0.0), at(b, 12.0), at(a, 12.0)],
            [at(c, 0.0), at(d, 0.0), at(d, 12.0), at(c, 12.0)],
            [at(a, 12.0), at(b, 12.0), at(c, 12.0), at(d, 12.0)],
            [at(d, 0.0), at(c, 0.0), at(b, 0.0), at(a, 0.0)],
        ] {
            all.extend([Triangle::new(p, q, r), Triangle::new(p, r, s)]);
        }
    }
    all
}

/// The windows of [`Bench::new`] as closed outlines.
fn drawing([x, y]: [f64; 2], copies: usize) -> String {
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for dx in (0..copies).map(|k| 100.0 * k as f64) {
        s += "0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n";
        for [px, py] in [[x, y], [-y, x], [-x, -y], [y, -x]] {
            s += &format!("10\n{}\n20\n{py}\n", px + dx);
        }
    }
    s + "0\nENDSEC\n0\nEOF\n"
}

struct Bench {
    world: World,
    history: History,
}

impl Bench {
    /// The operation "C" in the window `w`, with the raw stock open in the middle. `copies`
    /// windows stand 100 mm apart, each with its item. `more` are bodies with no role.
    fn new(w: Window, copies: usize, more: &[(&str, Vec<Triangle>)]) -> Self {
        Self::with_source(w, copies, more, "part")
    }

    /// [`Self::new`] with the windows as closed chains of a drawing.
    fn of_sketch(w: Window, copies: usize, more: &[(&str, Vec<Triangle>)]) -> Self {
        Self::with_source(w, copies, more, "drawing")
    }

    fn with_source(w: Window, copies: usize, more: &[(&str, Vec<Triangle>)], source: &str) -> Self {
        let mut b = Self { world: new_world(), history: History::default() };
        let all = |f: &dyn Fn(f64) -> Vec<Triangle>| (0..copies).flat_map(|k| f(100.0 * k as f64)).collect::<Vec<_>>();
        let raw = w.corner.map(|v| 0.8 * v);
        let models = [("part", all(&|dx| plate(w.corner, dx))), ("raw", all(&|dx| plate(raw, dx))), ("item", all(&|dx| solid(w.item, dx)))];
        for (name, tris) in models.iter().map(|(n, t)| (*n, t)).chain(more.iter().map(|(n, t)| (*n, t))) {
            b.history.execute(&b.world, ImportModel::from_mesh(name, Mesh { facets: tris.clone().into(), ..Mesh::default() }));
        }
        b.call("set_stock", json!({ "from_model": "raw" }));
        b.call("set_raw_stock_only", json!({ "on": true }));
        b.call("add_tool", json!({ "name": "t", "definition": { "kind": "end_mill", "diameter": 6.0, "corner_r": 0.0, "flutes": 2, "flute_len": 20.0, "shank_d": 6.0, "shank_len": 20.0, "holder_d": 20.0, "holder_len": 35.0, "rpm": 9000.0, "feed": 900.0, "material_group": "aluminum", "tool_material": "carbide" } }));
        if source == "drawing" {
            b.history.execute(&b.world, ImportDxf::from_bytes(&b.world, None, "drawing.dxf", drawing(w.corner, copies).as_bytes(), &DxfOptions { name: Some(source.into()), ..DxfOptions::default() }).expect("the drawing"));
        }
        let z = |z: f64| json!({ "reference": "fixed", "offset": z });
        b.call("add_operation", json!({ "kind": "2D Contour", "tool": "t", "source": source, "name": "C", "params": {
            "side": "auto", "stock_to_leave": 0.3, "stepdown": 4.0, "climb": true, "tolerance": 0.01, "tab_count": 0, "entry": w.entry, "helix_radius": w.helix,
            "lead": if w.lead > 0.0 { json!({ "linear": { "length": w.lead } }) } else { json!("none") },
            "links": { "level": "clearance", "transition": "helix", "approach": { "plunge_height": 1.0 } },
            "top_z": z(12.0), "bottom_z": z(0.0), "retract_z": z(15.0), "clearance_z": z(27.0) } }));
        if source == "drawing" {
            let ids = b.call("list_features", json!({ "model": source, "kinds": ["chains"], "limit": 100 }));
            let picks: Vec<Value> = ids["chains"].as_array().expect("chains").iter().map(|c| json!({ "model": source, "id": c["id"], "side": "inside" })).collect();
            assert_eq!(picks.len(), copies);
            b.call("set_operation_geometry", json!({ "operation": "C", "picks": picks }));
            b.keep_off(&["item"]);
            return b;
        }
        let chains = b.call("list_features", json!({ "model": "part", "kinds": ["chains"], "limit": 100 }));
        let first = |c: &&Value| c["bounds"]["min"][2] == json!(12.0) && (0..2).all(|k| c["bounds"]["max"][k].as_f64().is_some_and(|v| v < 44.0));
        let rim: Vec<Value> = chains["chains"].as_array().expect("chains").iter().filter(first).map(|c| json!({ "model": "part", "id": c["id"] })).collect();
        b.call("set_operation_geometry", json!({ "operation": "C", "picks": rim }));
        b.call("edit_operation", json!({ "name": "C", "params": { "side": "inside" } }));
        b.keep_off(&["item"]);
        b
    }

    /// Each face of `items` is "Do not touch".
    fn keep_off(&mut self, items: &[&str]) {
        let mut picks = Vec::new();
        for item in items {
            let faces = self.call("list_features", json!({ "model": item, "kinds": ["faces"], "limit": 100 }));
            picks.extend(faces["faces"].as_array().expect("faces").iter().map(|f| json!({ "model": item, "id": f["id"] })));
        }
        self.call("set_operation_do_not_touch", json!({ "operation": "C", "clearance": 0.5, "picks": picks }));
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
        let reply: Value = serde_json::from_str(&crate::mcp::answer_live(&self.world, &mut self.history, None, &line).reply.expect("a reply")).expect("json");
        assert_eq!(reply["result"]["isError"].as_bool(), Some(false), "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    }

    fn clamp(&mut self, at: Box3, dx: f64) {
        self.history.execute(&self.world, ImportModel::from_mesh("clamp", Mesh { facets: solid(at, dx).into(), ..Mesh::default() }));
        self.call("add_fixture", json!({ "model": "clamp" }));
    }

    fn generate(&mut self) {
        self.history.execute(&self.world, GenerateOperation::new(&self.world, "C").expect("a path"));
    }

    fn job(&self) -> GenJob {
        let op = model::operation_of(&self.world, &model::find_by_name(&self.world, "C").expect("the operation")).expect("the operation");
        collect_job(&self.world, &op, "C").expect("a job")
    }

    /// The operation is up to date, and its program posts.
    fn posts(&self) {
        assert_eq!(status_of(&self.world, &model::find_by_name(&self.world, "C").expect("the operation")), OpStatus::Ok);
        assert_eq!(verification_gate(&self.world), Vec::<String>::new());
    }
}

/// How many flat turns the path has.
fn turns(t: &Toolpath) -> usize {
    let on = |m: &crate::cl::Move| m.arc.filter(|a| a.plane.is_xy()).map(|a| a.center);
    t.moves.windows(3).filter(|m| on(&m[0]).is_some() && on(&m[0]) == on(&m[1]) && on(&m[1]) == on(&m[2]) && m[0].from.z > m[0].to.z && m[1].from.z == m[1].to.z && m[2].to == m[1].from).count()
}

#[test]
fn a_clamp_that_is_not_picked_holds_no_program_more() {
    let mut b = Bench::new(LOW, 1, &[]);
    b.generate();
    b.posts();
    // The clamp comes after Generate, and the path is not made again: a clamp is no part
    // of the stamp.
    b.clamp(CLAMP, 0.0);
    b.posts();
    b.generate();
    b.posts();
}

#[test]
fn a_body_with_no_role_is_not_cut() {
    let mut b = Bench::new(LOW, 1, &[("body", solid(CLAMP, 0.0))]);
    b.generate();
    b.posts();
    let (_, found) = run_job(b.job()).expect("a path");
    assert!(!found.iter().any(|w| matches!(w, Warning::Gouge { .. })), "{found:?}");
}

#[test]
fn a_clamp_at_the_second_copy_holds_no_program_more() {
    let mut b = Bench::new(LOW, 2, &[]);
    b.generate();
    b.posts();
    b.call("create_pattern_folder", json!({ "pattern": { "type": "linear", "dir": [1, 0], "count": 2, "spacing": 100.0 }, "members": ["C"] }));
    b.clamp(CLAMP, 100.0);
    b.generate();
    b.posts();
}

#[test]
fn a_turn_stays_where_no_law_says_more_of_it() {
    let mut b = Bench::new(TURN, 1, &[]);
    b.clamp(([-60.0, -60.0, 0.0], [-55.0, -55.0, 20.0]), 0.0);
    b.generate();
    b.posts();
    let (path, _) = run_job(b.job()).expect("a path");
    let main = member::run_job(without(&b.job())).expect("a path").0;
    assert!(turns(&path) > 0 && turns(&main) == 0);
    let rest: Vec<_> = path.moves.iter().filter(|m| main.moves.contains(m)).collect();
    assert_eq!((rest.len(), path.moves.len()), (main.moves.len(), main.moves.len() + 2 * turns(&path)));
}

/// The answer of the job of [`TURN`] that gives what `says` makes of its path, and how
/// often it ran. `says` gets whether the path has its turns.
fn answer(job: &GenJob, says: impl Fn(bool, Toolpath) -> Made) -> (Made, usize) {
    let runs = Cell::new(0);
    let made = settled(job.clone(), |j| {
        runs.set(runs.get() + 1);
        let (path, _) = member::run_job(j)?;
        says(turns(&path) > 0, path)
    });
    (made, runs.get())
}

type Law = fn(Made) -> Made;

thread_local! {
    /// What [`run_job`] hears of each of its runs, where a test sets it.
    static LAW: Cell<Option<Law>> = const { Cell::new(None) };
}

pub(super) fn heard(made: Made) -> Made {
    match LAW.get() {
        Some(law) => law(made),
        None => made,
    }
}

fn without(job: &GenJob) -> GenJob {
    with(job.clone(), &FlatTurns::none())
}

fn refused(why: &str) -> Made {
    Err(GenError::Invalid(why.into()))
}

/// The first and the last rapid: moves of both paths.
fn rapids(t: &Toolpath) -> (usize, usize) {
    let rapid = |m: &crate::cl::Move| m.kind == crate::cl::MoveKind::Rapid;
    (t.moves.iter().position(rapid).expect("a rapid"), t.moves.iter().rposition(rapid).expect("a rapid"))
}

#[test]
fn the_turns_stay_where_the_other_path_has_the_same_findings() {
    let one = Bench::new(TURN, 1, &[]).job();
    // A job with a turn runs twice, also with nothing to say.
    let silent: [&dyn Fn(bool, Toolpath) -> Made; 2] = [&|_, t| Ok((t, vec![])), &|_, t| { let at = rapids(&t).0; Ok((t, vec![Warning::StandInDive { at, dives: 1 }])) }];
    for says in silent {
        let (made, runs) = answer(&one, says);
        assert!(runs == 2 && made.is_ok_and(|(t, _)| turns(&t) > 0));
    }
    // The same findings of the same moves, which have other numbers in the list. What only
    // the other path has does not count.
    let (made, runs) = answer(&one, |turned, t| {
        let (first, last) = rapids(&t);
        let mut found = vec![Warning::RapidInStock { at: last }, Warning::Crossing { moves: [first, last] }];
        if !turned {
            found.reverse();
            found.push(Warning::Gouge { at: first });
        }
        Ok((t, found))
    });
    let (path, found) = made.expect("a path");
    assert!(runs == 2 && turns(&path) > 0 && found.len() == 2);
}

#[test]
fn what_the_other_path_does_not_have_gives_the_answer_without_the_turns() {
    type Says<'a> = &'a dyn Fn(bool, Toolpath) -> Made;
    let one = Bench::new(TURN, 1, &[]).job();
    let gives = |t: Toolpath, w: Vec<Warning>| Ok((t, w));
    let short = |at, short_mm| Warning::HolderHit { at, part: false, short_mm };
    let said = |mut t: Toolpath, n: Option<&str>| { t.notes.extend(n.map(String::from)); Ok((t, vec![])) };
    let says: [(&str, Says); 11] = [
        ("refused", &|turned, t| if turned { refused("turns") } else { gives(t, vec![]) }),
        ("both refused", &|turned, _| refused(if turned { "turns" } else { "none" })),
        ("the other refused", &|turned, t| if turned { let at = rapids(&t).0; gives(t, vec![short(at, 1.0)]) } else { refused("none") }),
        ("a finding", &|turned, t| { let at = rapids(&t).0; gives(t, if turned { vec![short(at, 1.0)] } else { vec![] }) }),
        ("of another kind", &|turned, t| { let at = rapids(&t).0; gives(t, vec![if turned { short(at, 1.0) } else { Warning::RapidInStock { at } }]) }),
        ("a larger one", &|turned, t| { let at = rapids(&t).0; gives(t, vec![short(at, if turned { 1.1 } else { 1.0 })]) }),
        ("of another move", &|turned, t| { let (a, b) = rapids(&t); gives(t, vec![short(if turned { b } else { a }, 1.0)]) }),
        ("of no move", &|_, t| { let at = t.moves.len(); gives(t, vec![short(at, 1.0)]) }),
        ("two times", &|turned, t| { let at = rapids(&t).0; gives(t, vec![short(at, 1.0); if turned { 2 } else { 1 }]) }),
        ("a note of a move", &|turned, t| said(t, turned.then_some("feed move 9 is slow"))),
        ("a note of a turn", &|turned, t| said(t, turned.then_some("entry: the flat turn of the helix onto Z 1.000 could not go in"))),
    ];
    for (what, says) in says {
        let (made, runs) = answer(&one, says);
        assert_eq!(runs, 2, "{what}");
        let main = member::run_job(without(&one)).and_then(|(t, _)| says(false, t));
        assert_eq!(made, main, "{what}");
    }
    // With no turn there is no second path to ask, also in a drawing.
    let none = |job: &GenJob| answer(job, |turned, _| refused(if turned { "turns" } else { "none" }));
    for low in [Bench::new(LOW, 1, &[]), Bench::of_sketch(LOW, 3, &[])] {
        assert_eq!(none(&low.job()), (refused("none"), 1), "no turn in this window");
    }
    let mut no_item = one;
    no_item.avoid = None;
    assert_eq!(none(&no_item).1, 1, "and no item");
}

#[test]
fn a_cancelled_job_stays_cancelled() {
    let one = Bench::new(TURN, 1, &[]).job();
    assert_eq!(answer(&one, |_, _| Err(GenError::Cancelled)), (Err(GenError::Cancelled), 1));
    let (made, runs) = answer(&one, |turned, _| if turned { refused("turns") } else { Err(GenError::Cancelled) });
    assert_eq!((made, runs), (Err(GenError::Cancelled), 2));
}

fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("a pool")
}

/// What `run` gives of `job` on one part thread, on four, and in a round of two jobs.
fn each_way(job: &GenJob, run: impl Fn(GenJob) -> Made + Sync) -> [Made; 3] {
    let round = pool(4).install(|| batch_map(vec![job.clone(), job.clone()], |_, j| run(j)));
    [pool(1).install(|| run(job.clone())), pool(4).install(|| run(job.clone())), round.into_iter().next().expect("a job")]
}

/// The closed chains of a drawing are planned on the part threads.
#[test]
fn a_drawing_has_the_same_turns_on_each_number_of_threads() {
    let one = Bench::of_sketch(TURN, 3, &[]).job();
    let [serial, threads, round] = each_way(&one, run_job);
    assert!(serial.as_ref().is_ok_and(|(t, _)| turns(t) >= 2), "control: more than one chain has a turn");
    assert!(threads == serial && round == serial);
    for main in each_way(&without(&one), member::run_job) {
        assert_eq!(main.map(|(t, _)| turns(&t)), Ok(0));
    }
}

#[test]
fn a_finding_of_the_turns_gives_a_drawing_mains_path_on_each_number_of_threads() {
    let one = Bench::of_sketch(TURN, 3, &[]).job();
    let main = member::run_job(without(&one)).expect("a path").0;
    let says = |job| settled(job, |j| {
        let (t, _) = member::run_job(j)?;
        let found = if turns(&t) > 0 { vec![Warning::Gouge { at: 0 }] } else { vec![] };
        Ok((t, found))
    });
    for made in each_way(&one, says) {
        let (path, found) = made.expect("a path");
        assert!(found.is_empty() && path.moves == main.moves, "{} turns", turns(&path));
    }
}

/// A member of a pattern folder makes a path as an operation in no folder too.
#[test]
fn both_paths_of_a_member_have_no_turn_in_the_run_without_them() {
    let mut one = Bench::new(TURN, 1, &[]).job();
    one.alone = Some(Box::new(one.clone()));
    let alone = member::run_job(*without(&one).alone.expect("the job in no folder")).expect("a path").0;
    assert_eq!(turns(&alone), 0);
}

/// No real job is known where a law says more of a turn. So this one hears of a finding, and
/// [`run_job`] itself must ask for the other path.
#[test]
fn run_job_makes_the_path_without_the_turns_where_a_law_says_more_of_them() {
    thread_local!(static RUNS: Cell<usize> = const { Cell::new(0) });
    let one = Bench::new(TURN, 1, &[]).job();
    let main = member::run_job(without(&one)).expect("a path");
    LAW.set(Some(|made| {
        RUNS.set(RUNS.get() + 1);
        made.map(|(t, mut found)| {
            found.extend((turns(&t) > 0).then_some(Warning::Gouge { at: 0 }));
            (t, found)
        })
    }));
    let made = run_job(one);
    LAW.set(None);
    assert_eq!((RUNS.get(), made), (2, Ok(main)));
}

#[path = "flat_turn_choice_path_tests.rs"]
mod path;
