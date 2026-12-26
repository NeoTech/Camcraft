//! #2587: the machine of the 3D playback, with no UI: the model that the
//! check judges on, posed with the spindle nose at a place of the stock's
//! frame, and why there is none. The tool length is in `gauge` (#9060).
//!
//! Gate map: covers camcraft-simview src/playback/machine.rs,
//! src/playback.rs, src/play_seed.rs and src/check/model.rs.
//!
//! Provenance: our own fixtures.

use camcraft_sim::geometry::Point3;
use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::{Face, MAX_FACES, Playback, Rig, Side};

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The slot program on `mch` with `more` arguments.
fn args_with(name: &str, mch: &str, more: &[&str]) -> Args {
    let (nc, post) = (tmp(name, &program("")), at("assets/posts/fanuc.cps"));
    let mut raw: Vec<String> = [nc.as_str(), "--post", &post, "--machine", mch, "--stock", STOCK, "--tools", TOOLS].iter().map(|s| (*s).to_owned()).collect();
    raw.extend(more.iter().map(|s| (*s).to_owned()));
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse: {raw:?}") };
    *a
}

fn rig(name: &str, g54: &str) -> Rig {
    seed(&args_with(name, &tree_mch(), &["--wcs", g54])).expect("the slot program seeds").machine.expect("a machine to draw")
}

/// How far each body moved from `a` to `b`, with whether it is on the
/// spindle side; `None` for a body that turned or changed shape.
fn moved(a: &[Face], b: &[Face]) -> Vec<(usize, bool, Option<Point3>)> {
    let mut out: Vec<(usize, bool, Option<Point3>)> = Vec::new();
    for (x, y) in a.iter().zip(b) {
        assert_eq!((x.body, x.side), (y.body, y.side), "the same faces in the same order");
        let d = y.corners[0] - x.corners[0];
        let rigid = x.corners.iter().zip(&y.corners).all(|(p, q)| near(*q - *p, d));
        match out.iter_mut().find(|m| m.0 == x.body) {
            Some(m) => m.2 = m.2.filter(|have| rigid && near(*have, d)),
            None => out.push((x.body, x.side == Side::Head, rigid.then_some(d))),
        }
    }
    out
}

/// The centre of the box of the lowest corners of the spindle side: where
/// the spindle nose is drawn.
fn nose(faces: &[Face]) -> Point3 {
    let ends: Vec<Point3> = faces.iter().filter(|f| f.side == Side::Head).flat_map(|f| f.corners).collect();
    let z = ends.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let low: Vec<&Point3> = ends.iter().filter(|p| p.z - z < 1e-6).collect();
    let mid = |of: fn(&Point3) -> f64| {
        let all = low.iter().map(|p| of(p));
        0.5 * (all.clone().fold(f64::INFINITY, f64::min) + all.fold(f64::NEG_INFINITY, f64::max))
    };
    Point3::new(mid(|p| p.x), mid(|p| p.y), z)
}

fn near(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

#[test]
fn the_spindle_side_moves_by_the_tip_against_the_work_side() {
    let rig = rig("pose-relative.nc", "G54=0,0,50");
    let (a, b) = (Point3::new(0.0, 0.0, 10.0), Point3::new(12.0, -7.0, 3.0));
    let (at_a, at_b) = (rig.faces_at(a).expect("poses"), rig.faces_at(b).expect("poses"));
    assert_eq!(at_a.len(), at_b.len(), "the same faces at each pose");
    let bodies = moved(&at_a, &at_b);
    assert!(bodies.iter().all(|m| m.2.is_some()), "each body moves straight: {bodies:?}");
    let tip = b - a;
    // The spindle moves by the tip against the table that carries the work.
    let mut pairs = bodies.iter().filter(|h| h.1).flat_map(|h| bodies.iter().filter(|w| !w.1).map(move |w| (h, w)));
    let found = pairs.any(|(h, w)| matches!((h.2, w.2), (Some(dh), Some(dw)) if near(dh - dw, tip)));
    assert!(found, "no spindle-side body moves by {tip:?} against a work-side body: {bodies:?}");
    // The table carries X and Y on this machine, the head Z: each side moves.
    let most = |head: bool| bodies.iter().filter(|m| m.1 == head).filter_map(|m| m.2).map(|d| d.x.abs() + d.y.abs() + d.z.abs()).fold(0.0, f64::max);
    assert!(most(true) > 1.0 && most(false) > 1.0, "{bodies:?}");
}

#[test]
fn a_machine_with_an_inverted_axis_is_named_and_not_drawn() {
    // #373: `"direction": -1` on X. The playback draws the tool where the
    // program puts it and the model moves the slide the other way, so the
    // spindle would be drawn away from the tool. Until the picture says
    // which frame it shows, the machine is not drawn and the pane says why.
    let mch = std::fs::read_to_string(tree_mch()).expect("the fixture reads");
    let travel = r#""travel": { "min": -300.0, "max": 300.0 }"#;
    assert_eq!(mch.matches(travel).count(), 1, "the X travel of the fixture");
    let inverted = tmp("pose-inverted.mch", &mch.replace(travel, &format!("{travel}, \"direction\": -1")));
    let playback = Playback::new(seed(&args_with("pose-inverted.nc", &inverted, &["--wcs", "G54=0,0,50"])).expect("the program still seeds"));
    let why = match playback.machine() {
        Err(why) => why.to_owned(),
        Ok(_) => panic!("a machine with an inverted axis is drawn"),
    };
    assert!(why.contains("direction -1") && why.contains("away from the tool"), "{why}");
    assert_eq!(playback.machine_at(3, 0.5).err().as_deref(), Some(why.as_str()));
    // The stock and the tool are played as before.
    assert!(playback.tool_at(3, 0.5).is_some());
}

#[test]
fn the_machine_is_posed_at_the_work_position_plus_the_origin() {
    // One machine position, two work offsets: the same machine, seen from
    // two stock frames 30 mm apart in Z.
    let (low, high) = (rig("pose-low.nc", "G54=0,0,50"), rig("pose-high.nc", "G54=0,0,80"));
    let tip = Point3::new(5.0, 4.0, 20.0);
    let from_low = low.faces_at(tip).expect("poses");
    let from_high = high.faces_at(Point3::new(tip.x, tip.y, tip.z - 30.0)).expect("poses");
    assert_eq!(from_low.len(), from_high.len());
    for (l, h) in from_low.iter().zip(&from_high) {
        let down = |p: Point3| Point3::new(p.x, p.y, p.z - 30.0);
        assert!(l.corners.iter().zip(&h.corners).all(|(p, q)| near(down(*p), *q)) && l.side == h.side, "{l:?} against {h:?}");
    }
}

#[test]
fn the_spindle_nose_follows_the_tip_and_the_table_stands_still() {
    // The stock does not move in the picture, so the table under it does
    // not either; the spindle comes to the tool. The room of the tool
    // below the nose is not steel and is not drawn.
    let rig = rig("pose-nose.nc", "G54=100,-40,50");
    let start = rig.faces_at(Point3::ZERO).expect("poses");
    for tip in [Point3::new(0.0, 0.0, 2.0), Point3::new(-30.0, 12.0, -2.0), Point3::new(25.0, -15.0, 40.0)] {
        let faces = rig.faces_at(tip).expect("poses");
        assert!(near(nose(&faces), tip), "the nose at {:?}, the tip at {tip:?}", nose(&faces));
        let still = moved(&start, &faces).iter().any(|m| !m.1 && m.2.is_some_and(|d| near(d, Point3::ZERO)));
        assert!(still, "no work-side body stands still at {tip:?}");
    }
}

#[test]
fn the_machine_at_the_playhead_is_posed_at_the_tool() {
    let seed = seed(&args_with("pose-playhead.nc", &tree_mch(), &["--wcs", "G54=0,0,50"])).expect("seeds");
    let playback = Playback::new(seed);
    let rig = playback.machine().expect("a machine");
    for (at, frac) in [(0, 0.0), (2, 0.5), (4, 1.0), (99, 0.0)] {
        // #9060: the nose stands one tool length over the tip.
        let nose = playback.tool_at(at, frac).and_then(|t| t.nose()).expect("a tool with a length");
        let shown: Vec<Face> = playback.machine_at(at, frac).expect("poses").iter().filter(|f| f.side != Side::Tool).copied().collect();
        assert_eq!(shown, rig.faces_at(nose).expect("poses"), "move {at} at {frac}");
    }
    // Along the slot (line 11, X-30 to X30) the table moves under the tool.
    assert_ne!(playback.machine_at(3, 0.0).expect("poses"), playback.machine_at(3, 1.0).expect("poses"));
}

#[test]
fn a_machine_that_cannot_be_placed_says_why_and_the_playback_stays() {
    let refused = |name: &str, mch: &str, more: &[&str]| {
        let s = seed(&args_with(name, mch, more)).expect("the program still seeds");
        let playback = Playback::new(s);
        let why = playback.machine().err().map(str::to_owned).expect("no machine");
        assert_eq!(playback.machine_at(0, 0.0).err(), Some(why.clone()));
        why
    };
    let why = refused("pose-no-wcs.nc", &tree_mch(), &[]);
    assert!(why.contains("(--wcs)"), "{why}");
    let why = refused("pose-no-tree.nc", &at("assets/machines/3axis-vmc.mch"), &["--wcs", "G54=0,0,50"]);
    assert_eq!(why, "3axis-vmc.mch states no part tree (kinematics.default.parts): no model is generated", "the words of the check");
    let no_machine = Args { machine: None, ..args_with("pose-no-mch.nc", &tree_mch(), &["--wcs", "G54=0,0,50"]) };
    let why = Playback::new(seed(&no_machine).expect("seeds")).machine().err().map(str::to_owned);
    assert_eq!(why.as_deref(), Some("no machine file is given (--machine)"));
}

#[test]
fn the_check_still_notes_a_body_that_the_generated_model_does_not_make() {
    // `check::model::posable` is shared with the window: the check keeps
    // the notes of the generated model, and the window draws no tool room.
    let mch = std::fs::read_to_string(tree_mch()).expect("the fixture reads");
    let station = r#",
            "tool_station": { "max_tool_length": 100.0, "max_tool_diameter": 20.0 }"#;
    assert_eq!(mch.matches(station).count(), 1, "the tool station of the fixture");
    let bare = tmp("pose-no-station.mch", &mch.replace(station, ""));
    let (nc, post) = (tmp("pose-no-station.nc", &program("")), at("assets/posts/fanuc.cps"));
    let out = text(&check(&[&nc, "--post", &post, "--machine", &bare, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50"]));
    let note = "machine model: part head: the tool station states no max tool length and no max tool diameter; no body is generated for the tool envelope";
    assert!(out.contains(note), "{out}");
    assert!(seed(&args_with("pose-no-station-seed.nc", &bare, &["--wcs", "G54=0,0,50"])).expect("seeds").machine.is_ok());
}

/// The closed box of the gantry's spindle (m), each side cut in `n` by `n`.
fn dense(n: u32) -> Vec<super::urdf_mill::Tri> {
    let at = |k: u32| -0.04 + 0.08 * f64::from(k) / f64::from(n);
    let mut out = Vec::new();
    for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
        let quad = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(a, b)| (at(a), at(b)));
        // The place of (u, v) on each side; the turn keeps the normal outward.
        let sides: [fn(f64, f64) -> [f64; 3]; 6] = [
            |u, v| [u, v, 0.08], |u, v| [v, u, 0.0], |u, v| [0.04, u, v + 0.04], |u, v| [-0.04, v, u + 0.04], |u, v| [v, 0.04, u + 0.04], |u, v| [u, -0.04, v + 0.04],
        ];
        for side in sides {
            let [a, b, c, d] = quad.map(|(u, v)| side(u, v));
            out.extend([[a, b, c], [a, c, d]]);
        }
    }
    out
}

#[test]
fn a_model_with_more_faces_than_the_cap_is_named_and_not_drawn() {
    // A frame costs a bounded time: over the cap nothing is drawn, and the
    // pane gives the count, so that nobody looks for a machine in the picture.
    let rig = |name: &str, n: u32| {
        let m = super::urdf_mill::Mill::new(name);
        m.write("models/spindle.stl", &super::urdf_mill::binary_stl(&dense(n)));
        seed(&args_with(&format!("{name}.nc"), &m.path("mill.mch"), &["--wcs", "G54=0,0,50"])).expect("the slot program seeds").machine
    };
    let Err(why) = rig("pose-cap", 92) else { panic!("101568 faces and more are over the cap") };
    assert!(why.contains("the model has") && why.contains("faces, more than the") && why.contains(&MAX_FACES.to_string()), "{why}");
    assert!(rig("pose-under-cap", 20).is_ok(), "under the cap the same machine is drawn");
}

#[test]
fn a_table_slide_with_no_travel_still_holds_the_stock_still() {
    // A slide with no travel gets no body, but it moves what it carries.
    // Holding still a drawn part inside it would slide the table and draw
    // the spindle beside the tool.
    let mch = std::fs::read_to_string(tree_mch()).expect("the fixture reads");
    let y = r#", "travel": { "min": -200.0, "max": 200.0 }"#;
    assert_eq!(mch.matches(y).count(), 1, "the Y travel of the fixture");
    for (name, bare) in [("pose-no-y-travel", y), ("pose-no-x-travel", r#", "travel": { "min": -300.0, "max": 300.0 }"#)] {
        let file = tmp(&format!("{name}.mch"), &mch.replace(bare, ""));
        let rig = seed(&args_with(&format!("{name}.nc"), &file, &["--wcs", "G54=0,0,50"])).expect("seeds").machine.expect("a machine");
        assert!(rig.name().ends_with(".mch") && rig.source() == camcraft_sim::machine_model::BodySource::Generated, "{name}");
        for tip in [Point3::new(25.0, -15.0, 40.0), Point3::new(-30.0, 12.0, -2.0)] {
            let faces = rig.faces_at(tip).expect("poses");
            assert!(near(nose(&faces), tip), "{name}: the nose at {:?}, the tip at {tip:?}", nose(&faces));
        }
    }
}

#[test]
fn the_machine_is_posed_once_while_the_playhead_stands_still() {
    // Each frame of the window asks for the machine. While only the eye
    // moves, the playhead is the same, and to pose again would be wasted.
    let playback = Playback::new(seed(&args_with("pose-once.nc", &tree_mch(), &["--wcs", "G54=0,0,50"])).expect("seeds"));
    let first = playback.machine_at(3, 0.25).expect("poses");
    for _ in 0..5 {
        assert_eq!(playback.machine_at(3, 0.25).expect("poses"), first, "the same faces at the same playhead");
    }
    assert_eq!(playback.machine_poses(), 1, "one pose for six frames at one playhead");
    assert_ne!(playback.machine_at(3, 0.75).expect("poses"), first, "another place on the move");
    assert_ne!(playback.machine_at(4, 0.25).expect("poses"), first, "another move");
    assert_eq!(playback.machine_poses(), 3);
    // A refused machine is remembered too, and the stock is still played.
    let none = Playback::new(seed(&args_with("pose-once-none.nc", &tree_mch(), &[])).expect("seeds"));
    for _ in 0..3 {
        assert!(none.machine_at(0, 0.0).is_err());
    }
    assert_eq!(none.machine_poses(), 1);
}
