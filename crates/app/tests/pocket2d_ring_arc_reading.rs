//! Issue #9241: a 2D Pocket with Offset rings at stock to leave 0 round a
//! meshed boss was generated, then `verify` held the program for "cuts
//! past the finish surface" on one ring arc of each level and the post
//! was refused. The arc stood 0.0091 mm past the wall, inside the
//! 0.010 mm allowance; the verifier sweeps an arc as chords that it
//! widens by their sagitta (0.002 mm), and that reading put the arc over.
//! The rings post such an arc as the lines of its own vertices now, so
//! the job verifies clean and posts. The part is the issue's own: a
//! 33-sided boss 3.1 mm high, through the same MCP doors as the issue's
//! steps (import, setup, fit stock, WCS, tool, operation, generate,
//! verify, post). The issue posts with LinuxCNC on the default machine;
//! the test mounts the shipped Grbl machine and its post, which a test
//! binary can find.
//! One more part, from the comparison runs of the change (#9276): a boss
//! with a wall that leans, where the lines in place of an arc were deeper
//! past the wall than the arc.
//!
//! Gate map (#9241): covers app::operation (generate's Pocket arm,
//! verify), app::mcp (job), motion::machining2d (arc_side, arc_wall_bow,
//! pocket_emit ring arc fit), sim::verify (solid).
//! Provenance: our own fixture from the issue #9241 reproduction; no
//! vendor material consulted.

mod common;
mod pocket_support;

use common::solid_part::walls;
use pocket_support::write_stl;
use serde_json::{json, Value};

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::mcp::Server;
use camcraft_app::{model, project, world::new_world};

/// The outline of the issue's boss, counter-clockwise.
const BOSS: [(f64, f64); 33] = [
    (6.956609, 0.0), (6.46666, 1.246347), (5.666538, 2.26854), (4.860051, 3.123365),
    (4.187746, 3.993007), (3.553521, 4.990222), (2.745452, 6.011702), (1.642742, 6.771477),
    (0.333296, 6.996749), (-0.953365, 6.630801), (-2.034268, 5.87763), (-2.915833, 5.050371),
    (-3.764967, 4.345004), (-4.730493, 3.720101), (-5.768069, 2.973646), (-6.623465, 1.944825),
    (-6.99852, 0.668278), (-6.770152, -0.646471), (-6.084742, -1.786642), (-5.249614, -2.706364),
    (-4.508167, -3.545262), (-3.878846, -4.476427), (-3.183108, -5.513305), (-2.230458, -6.444485),
    (-1.000857, -6.961112), (0.327738, -6.880067), (1.524205, -6.282857), (2.491649, -5.455951),
    (3.332197, -4.679417), (4.230209, -4.033496), (5.252481, -3.375565), (6.23892, -2.497687),
    (6.88491, -1.326958),
];

/// The outline at the foot of the boss of job `62512-0` of the
/// comparison runs of #9276, counter-clockwise.
const LEANING: [(f64, f64); 96] = [
    (3.963576, 5.657745), (3.098146, 6.784079), (2.600642, 7.341398), (2.123998, 7.809598), (1.648001, 8.217474),
    (1.16585, 8.575392), (0.675238, 8.887872), (0.175905, 9.157019), (-0.331297, 9.383816), (-0.844853, 9.568718),
    (-1.362832, 9.711957), (-1.883027, 9.813703), (-2.403056, 9.874166), (-2.920427, 9.893648), (-3.43259, 9.872578),
    (-3.936974, 9.811529), (-4.431014, 9.711231), (-4.91218, 9.57257), (-5.377991, 9.396589), (-5.826036, 9.184485),
    (-6.253981, 8.937605), (-6.659586, 8.657441), (-7.040712, 8.345622), (-7.395331, 8.003907), (-7.721535, 7.634183),
    (-8.017541, 7.238453), (-8.281706, 6.818829), (-8.512529, 6.377523), (-8.708661, 5.916836), (-8.868914, 5.439144),
    (-8.99227, 4.94688), (-9.077881, 4.442516), (-9.125077, 3.928536), (-9.133362, 3.4074), (-9.10241, 2.881506),
    (-9.032044, 2.353132), (-8.922211, 1.824359), (-8.77292, 1.296967), (-8.584148, 0.772274), (-8.355665, 0.250884),
    (-8.086713, -0.267751), (-7.775363, -0.78616), (-7.417064, -1.310669), (-7.000761, -1.856191),
    (-6.494822, -2.463514), (-5.744174, -3.327409), (-5.000327, -4.236005), (-4.458143, -4.966849),
    (-3.576738, -6.182322), (-2.996872, -6.903324), (-2.506565, -7.438794), (-2.030974, -7.893828),
    (-1.554108, -8.291361), (-1.070396, -8.640122), (-0.578051, -8.943992), (-0.077084, -9.204784),
    (0.431498, -9.423344), (0.946084, -9.600067), (1.464678, -9.73516), (1.985032, -9.828797), (2.504739, -9.881201),
    (3.021291, -9.892698), (3.532133, -9.863743), (4.03469, -9.79494), (4.526406, -9.687049), (5.004756, -9.540986),
    (5.467273, -9.357827), (5.911559, -9.138797), (6.3353, -8.885272), (6.736272, -8.598772), (7.11236, -8.280951),
    (7.461557, -7.933595), (7.781979, -7.558613), (8.07187, -7.15803), (8.329614, -6.73398), (8.553739, -6.288691),
    (8.742928, -5.824482), (8.896026, -5.343741), (9.012046, -4.848911), (9.090175, -4.342467), (9.129779, -3.826892),
    (9.130395, -3.304637), (9.091728, -2.778083), (9.013629, -2.249474), (8.896062, -1.720843), (8.739038, -1.193894),
    (8.542512, -0.669829), (8.306182, -0.149069), (8.029128, 0.369238), (7.70906, 0.888173), (7.340592, 1.415204),
    (6.910394, 1.968156), (6.377989, 2.598812), (5.500522, 3.614494), (4.897433, 4.370386), (4.339919, 5.131758),
];

/// The two faces of a boss, Z 0 with the outline `foot` and Z `high`
/// with `top`, fanned from the origin (star-shaped about it).
fn faces(foot: &[(f64, f64)], top: &[(f64, f64)], high: f64, f: &mut Vec<Triangle>) {
    let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
    for k in 0..foot.len() {
        let n = (k + 1) % foot.len();
        f.push(Triangle::new(p((0.0, 0.0), 0.0), p(foot[n], 0.0), p(foot[k], 0.0)));
        f.push(Triangle::new(p((0.0, 0.0), high), p(top[k], high), p(top[n], high)));
    }
}

/// The boss as a closed solid, Z 0 to 3.1.
fn boss() -> Mesh {
    let mut f: Vec<Triangle> = Vec::new();
    walls(&BOSS, 0.0, 3.1, true, &mut f);
    faces(&BOSS, &BOSS, 3.1, &mut f);
    Mesh::from_facets(f)
}

/// The boss [`LEANING`], 0.1 mm high, its wall leaning in to 30 % of the
/// foot at the top.
fn leaning_boss() -> Mesh {
    let (high, top) = (0.1, LEANING.map(|q| (0.3 * q.0, 0.3 * q.1)));
    let mut f: Vec<Triangle> = Vec::new();
    for k in 0..LEANING.len() {
        let n = (k + 1) % LEANING.len();
        let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
        f.push(Triangle::new(p(LEANING[k], 0.0), p(LEANING[n], 0.0), p(top[n], high)));
        f.push(Triangle::new(p(LEANING[k], 0.0), p(top[n], high), p(top[k], high)));
    }
    faces(&LEANING, &top, high, &mut f);
    Mesh::from_facets(f)
}

/// One tools/call: (isError, body).
fn call(s: &mut Server, id: &mut i64, name: &str, args: Value) -> (bool, Value) {
    *id += 1;
    let reply = s
        .handle(&json!({ "jsonrpc": "2.0", "id": *id, "method": "tools/call",
            "params": { "name": name, "arguments": args } }))
        .expect("request gets response");
    let res = &reply["result"];
    let is_err = res["isError"] == json!(true);
    (is_err, if is_err { res["content"][0]["text"].clone() } else { res["structuredContent"].clone() })
}

/// The issue's job at `leave`: (the findings that name the finish surface,
/// whether the post wrote its file, the arcs in the posted program, the
/// notes of the generation).
fn job(leave: f64) -> (Vec<String>, bool, usize, String) {
    let params = json!({ "strategy": "offset_rings", "stepdown": 1.44, "stock_to_leave": leave,
                         "entry": "plunge", "plunge_feed": 300.0, "optimal_load": 0.25 });
    job_of("pocket", &params)
}

/// The same job with an operation of `kind` and `params`.
fn job_of(kind: &str, params: &Value) -> (Vec<String>, bool, usize, String) {
    let (past, posted, arcs, notes, _) = job_on(&boss(), 3.0, 2.0, kind, params);
    (past, posted, arcs, notes)
}

/// [`job_of`] on `part`, with a tool of `diameter` and a stock `margin`
/// wider on each side; and the generated path.
fn job_on(part: &Mesh, diameter: f64, margin: f64, kind: &str, params: &Value) -> (Vec<String>, bool, usize, String, Toolpath) {
    let tag = {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (kind, params.to_string()).hash(&mut h);
        h.finish()
    };
    let dir = std::env::temp_dir().join(format!("camcraft-9241-{}-{tag:x}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("part.stl");
    write_stl(part, &stl);
    let mut s = Server::new();
    let mut id = 0;
    let _ = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} }));
    let mch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/grbl-3axis.mch");
    let steps: [(&str, Value); 8] = [
        ("load_machine", json!({ "path": mch.display().to_string() })),
        ("import_model", json!({ "name": "part", "path": stl.display().to_string() })),
        ("add_setup", json!({ "name": "Top" })),
        ("fit_stock", json!({ "sides": [margin, margin, margin, margin, 0.0, 1.0] })),
        ("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } })),
        (
            "add_tool",
            json!({ "name": "t", "definition": {
                "kind": "end_mill", "diameter": diameter, "corner_r": 0.0, "flutes": 2,
                "flute_len": 22.0, "shank_d": diameter, "shank_len": 40.0, "rpm": 12000.0,
                "feed": 1000.0, "material_group": "wood", "tool_material": "carbide",
                "holder_d": 20.0, "holder_len": 25.0
            } }),
        ),
        (
            "add_operation",
            json!({ "kind": kind, "tool": "t", "source": "part", "name": "R", "params": params }),
        ),
        ("generate", json!({ "name": "R" })),
    ];
    let mut notes = String::new();
    for (name, args) in steps {
        let (err, body) = call(&mut s, &mut id, name, args);
        assert!(!err, "{name} must succeed: {body}");
        if name == "generate" {
            notes = body["generated"][0]["notes"].to_string();
        }
    }
    let (err, ver) = call(&mut s, &mut id, "verify", json!({}));
    assert!(!err, "verify: {ver}");
    let past: Vec<String> = ver["findings"]
        .as_array()
        .expect("verify lists its findings")
        .iter()
        .filter_map(|x| x["message"].as_str())
        .filter(|m| m.contains("finish surface"))
        .map(str::to_owned)
        .collect();
    let out = dir.join("out.nc");
    let (err, body) = call(&mut s, &mut id, "post", json!({ "output": out.display().to_string(), "post": "Grbl 1.1" }));
    let posted = !err && out.exists();
    if !posted {
        eprintln!("post of {kind} {params}: {body}");
    }
    let arcs = if posted {
        let nc = std::fs::read_to_string(&out).expect("read the NC file");
        nc.lines().filter(|l| l.contains("G2 ") || l.contains("G3 ")).count()
    } else {
        0
    };
    let saved = dir.join("job.camproj");
    let (err, body) = call(&mut s, &mut id, "save_project", json!({ "path": saved.display().to_string() }));
    assert!(!err, "save_project: {body}");
    let world = new_world();
    project::load(&world, &saved).expect("load the saved job");
    let op = model::find_by_name(&world, "R").expect("the operation");
    let path = model::toolpath_of(&world, &op).expect("its path").path.clone();
    let _ = std::fs::remove_dir_all(&dir);
    (past, posted, arcs, notes, path)
}

/// How far a cutter of radius `r` reaches past the point `q` on its feed
/// moves at `z`: `r` less the distance to the nearest of them, an arc on
/// the larger of its two end radii.
fn reach(path: &Toolpath, z: f64, r: f64, q: (f64, f64)) -> f64 {
    let away = |m: &Move| {
        let (a, b) = ((m.from.x, m.from.y), (m.to.x, m.to.y));
        let to = |u: (f64, f64), v: (f64, f64)| (u.0 - v.0).hypot(u.1 - v.1);
        let Some(arc) = m.arc else {
            let (d, l) = ((b.0 - a.0, b.1 - a.1), to(a, b));
            let t = if l > 0.0 { (((q.0 - a.0) * d.0 + (q.1 - a.1) * d.1) / (l * l)).clamp(0.0, 1.0) } else { 0.0 };
            return to(q, (a.0 + t * d.0, a.1 + t * d.1));
        };
        let c = (arc.center.x, arc.center.y);
        let turn = |u: (f64, f64)| {
            let t = (u.1 - c.1).atan2(u.0 - c.0) - (a.1 - c.1).atan2(a.0 - c.0);
            (if arc.ccw { t } else { -t }).rem_euclid(std::f64::consts::TAU)
        };
        if turn(q) <= turn(b) { (to(q, c) - to(a, c).max(to(b, c))).abs() } else { to(q, a).min(to(q, b)) }
    };
    let at = |m: &&Move| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-6 && (m.to.z - z).abs() < 1e-6;
    r - path.moves.iter().filter(at).map(away).fold(f64::INFINITY, f64::min)
}

#[test]
fn offset_rings_round_a_meshed_boss_post_at_stock_to_leave_zero() {
    let (past, posted, arcs, notes) = job(0.0);
    assert!(past.is_empty(), "no ring arc reads as a cut past the finish surface: {past:?}");
    assert!(posted, "the program is posted");
    // The rings still post arcs. Of the 14 that the fit makes for a level
    // 1 goes back to lines: the arc that `verify` held (0.0091 mm past the
    // wall). One piece of it stays an arc, the two chords at a vertex that
    // is 0.0016 mm past its circle (#9276). The next arc is 0.0073 mm past
    // the wall, over the budget of 0.007 mm, and `verify` reads it as
    // clean: a vertex of it is 1.001e-6 mm past its circle, beside the
    // chord that is over the budget, so it stays as on main.
    // The 4 levels post the 13 whole arcs and the piece each.
    assert_eq!(arcs, 56, "the rings keep their proved arcs");
    // The held arcs are named, in the words the arc note already has.
    assert!(notes.contains("of 14 fitted arcs, 1 could not be proved inside the cutter-centre area"), "{notes}");
}

#[test]
fn a_stock_to_leave_that_holds_the_bow_keeps_every_arc() {
    let (past, posted, arcs, notes) = job(0.3);
    assert!(past.is_empty() && posted, "the job with stock to leave posts as before: {past:?}");
    assert_eq!(arcs, LEAVE_ARCS, "no arc of this job is held");
    assert!(!notes.contains("could not be proved"), "{notes}");
}

// The other kinds that fit their rings this way were held on the same
// part by the same arc: a 2D Offset, a pocket with blended turns, and
// the Waterline rings.
#[test]
fn the_other_ring_kinds_round_the_boss_post_too() {
    let base = json!({ "stepdown": 1.44, "stock_to_leave": 0.0, "entry": "plunge", "plunge_feed": 300.0 });
    let with = |extra: Value| {
        let mut p = base.clone();
        for (k, v) in extra.as_object().expect("an object") {
            p[k.as_str()] = v.clone();
        }
        p
    };
    for (kind, params) in [
        ("offset2_d", with(json!({ "stepover": 0.75 }))),
        ("pocket", with(json!({ "strategy": "offset_rings", "optimal_load": 0.25, "blend_turns": true }))),
        ("pocket", with(json!({ "strategy": "waterline", "stepover": 0.75 }))),
    ] {
        let (past, posted, _, notes) = job_of(kind, &params);
        assert!(past.is_empty() && posted, "{kind} {params}: {past:?}");
        assert!(notes.contains(" 1 could not be proved inside the cutter-centre area"), "{kind} {params}: {notes}");
    }
}

// #9276: no line in place of an arc is deeper past the wall than the arc.
// The part is cut 1e-6 mm above the level, so on a wall that leans the
// edges of the planned rings stand past the wall at the level: here up to
// 0.0001 mm, on main too. At the point below the ring of main is an arc
// that is 0.0026 mm clear of the wall. It goes back to lines in part (it
// bows 0.0085 mm off another chord). Before the chords at each vertex past
// its circle stayed that arc, a line stood here and the cutter was
// 0.000046 mm past the wall. The job posts, as on main.
#[test]
fn a_line_in_place_of_an_arc_is_not_deeper_on_a_wall_that_leans() {
    let params = json!({ "strategy": "offset_rings", "stepdown": 0.11, "stock_to_leave": 0.0, "climb": false,
                         "entry": "helix", "plunge_feed": 300.0, "optimal_load": 0.25 });
    let (past, posted, _, notes, path) = job_on(&leaning_boss(), 4.0, 5.2, "pocket", &params);
    assert!(past.is_empty() && posted, "{past:?}");
    assert!(notes.contains("of 61 fitted arcs, 1 could not be proved inside the cutter-centre area"), "control: {notes}");
    let depth = reach(&path, 0.0, 2.0, (4.872_978_866_630, 4.403_781_919_084));
    assert!((depth + 0.002_603_5).abs() < 1e-6, "{depth} mm past the wall; on main it is 0.0026035 mm clear");
}

/// The arcs of the job at stock to leave 0.3, as main posts it.
const LEAVE_ARCS: usize = 36;
