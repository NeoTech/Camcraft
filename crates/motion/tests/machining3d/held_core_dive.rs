//! #10184, review of #10221: a tool that is not centre-cutting, a Ramp with
//! no angle and the stepped stock of an earlier setup. The one steep chord
//! was refused at a level's entry, and the 3 degree ramp gets in there. Then
//! a later pass start of the same path plunged beside its cleared core,
//! 2.37 mm into stock, with a note only. What was refused stays refused where
//! the path holds that plunge; where it holds none, the job posts. What was
//! posted with no such plunge is refused too, not posted with one.
//!
//! The judge is a height map of the stock of its own (`height_judge`), with
//! fine cells: the plunge takes a ring at the rim narrower than 0.5 mm.
//!
//! Gate map: covers camcraft_motion::machining3d (held_refusal, entry,
//! reentry, descent, descent_ramp).
//! Provenance: our own regression, from random jobs; no vendor material.

use super::height_judge::{HeightMap, Reading, judge};

use camcraft_motion::approach::CENTER_CUT_REFUSAL;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::machining2d::PocketStrategy::{self, Auto, Zigzag};
use camcraft_motion::machining3d::{OpenStock, Pocket3DParams, pocket3d_open_prev, pocket3d_prev, pocket3d_with_rest_prev, stock_band};
use camcraft_motion::stock_sim::{Columns, Dexel};

/// The words of the note that names the plunge.
const CORE_DIVE: &str = "plunged over its cleared core";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The pocket is open at its right side, and the tool may come from there.
    Open,
    Closed,
    /// Only the front side has a wall, and the tool stays inside.
    OneWall,
    Rest,
}

#[derive(Clone, Copy)]
struct Job {
    kind: Kind,
    /// Tool, stepdown, stepover, helix radius, plunge height, stock to leave.
    tool: [f64; 6],
    /// The angle of the helix, degrees (`0`: by its pitch).
    helix_angle: f64,
    strategy: PocketStrategy,
    /// Half the width, half the length, the depth, the stock over Top Z.
    size: [f64; 4],
    /// The island: x0, x1, y0, y1, and its height as a part of the depth.
    isle: [f64; 5],
    links: (Link, Link),
}

/// The job that posted with the plunge of 2.37 mm.
const HELD: Job = Job {
    kind: Kind::Open,
    tool: [8.0, 3.467, 2.536, 3.248, 1.0, 0.2],
    helix_angle: 0.0,
    strategy: Zigzag,
    size: [34.032, 12.736, 9.491, 0.752],
    isle: [-6.329_952, 6.942_528, -1.120_768, 3.655_232, 0.5],
    links: (Link::Clearance, Link::Retract),
};

/// The same with the rest passes of the operation: 1.58 mm.
const REST: Job = Job {
    kind: Kind::Rest,
    tool: [4.0, 1.599, 1.628, 1.376, 2.0, 0.0],
    helix_angle: 0.0,
    strategy: Zigzag,
    size: [14.796, 8.948, 5.514, 3.156],
    isle: [-2.086_236, 5.1786, 1.306_408, 3.820_796, 1.0],
    links: (Link::Retract, Link::Retract),
};

/// Posted before with no plunge, and then with one of 3.02 mm.
const NEW: Job = Job {
    kind: Kind::OneWall,
    tool: [6.0, 3.538, 1.374, 1.71, 1.0, 0.5],
    helix_angle: 3.0,
    strategy: Zigzag,
    size: [6.858, 7.158, 2.284, 3.145],
    isle: [0.17145, 3.367_278, 0.973_488, 3.242_574, 1.0],
    links: (Link::Clearance, Link::Retract),
};

/// Refused before too, and with no plunge now.
const FREE: Job = Job {
    kind: Kind::Closed,
    tool: [4.0, 2.144, 1.356, 0.328, 0.0, 0.5],
    helix_angle: 3.0,
    strategy: Zigzag,
    size: [4.18, 6.196, 2.119, 2.178],
    isle: [1.0868, 2.579_06, -2.112_836, 0.117_724, 0.5],
    links: (Link::Clearance, Link::Clearance),
};

/// Posted before with the same plunge.
const NAMED: Job = Job {
    kind: Kind::Closed,
    tool: [4.0, 0.938, 1.092, 1.292, 1.0, 0.0],
    helix_angle: 3.0,
    strategy: Auto,
    size: [8.236, 11.72, 6.257, 1.536],
    isle: [2.166_068, 3.994_46, -5.8014, -0.2344, 0.5],
    links: (Link::Retract, Link::Retract),
};

/// The block round the pocket, one tool diameter wider on each side.
fn part(j: &Job) -> Vec<Triangle> {
    let ([w, l, deep, _], [x0, x1, y0, y1, up], rim) = (j.size, j.isle, j.tool[0]);
    let (ox, oy, under) = (w + rim, l + rim, -deep - 4.0);
    let one = j.kind == Kind::OneWall;
    let height = |x: f64, y: f64| {
        if x.abs() > ox || y.abs() > oy {
            under
        } else if !((x < w || one || j.kind == Kind::Open) && (x > -w || one) && (y < l || one) && y > -l) {
            0.0
        } else if x > x0 && x < x1 && y > y0 && y < y1 {
            -deep * (1.0 - up)
        } else {
            -deep
        }
    };
    super::shell_no_centre::relief(&[-ox, -w, x0, x1, w, ox], &[-oy, -l, y0, y1, l, oy], under, height)
}

fn rect(x: f64, y: f64) -> Region {
    let ring = [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region")
}

/// The job's path, and what the judge reads off it. The stock of the earlier
/// setup stands over Top Z, less the swath of a big tool on the right.
fn run(j: &Job, center_cutting: bool) -> Result<(Toolpath, Reading), GenError> {
    run_with(j, center_cutting, Entry3D::Ramp, 0.0, false)
}

fn run_with(j: &Job, center_cutting: bool, entry: Entry3D, ramp_angle: f64, with_rest: bool) -> Result<(Toolpath, Reading), GenError> {
    let [tool_diameter, stepdown, stepover, helix_radius, plunge_height, stock_to_leave] = j.tool;
    let [w, l, deep, over] = j.size;
    let (ox, oy) = (w + tool_diameter, l + tool_diameter);
    let mut links = Links::ROUGH3D;
    (links.level, links.pass) = j.links;
    links.approach.ramp_angle = ramp_angle;
    links.approach.helix_angle = j.helix_angle;
    links.approach.center_cutting = center_cutting;
    links.approach.plunge_height = plunge_height;
    links.approach.material_top = Some(over);
    let p = Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter,
        stepover,
        stock_to_leave,
        clearance_z: 20.0,
        top_z: 0.0,
        bottom_z: -deep,
        stepdown,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: j.strategy,
        retract_z: None,
        entry,
        helix_radius,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        links,
    };
    let (br, x, z) = (ox.max(oy) * 0.7, ox * 0.6, over * 0.4);
    let swath = Move::new(MoveKind::Feed, Point3::new(x, -oy * 2.0, z), Point3::new(x, oy * 2.0, z), Some(500.0));
    let mut dex = Dexel::block(-ox, -oy, ox, oy, over, 0.25).expect("stock");
    dex.subtract(&swath, br, 0.005);
    let (was, facets, fp) = (Columns::of_grid(&dex), part(j), rect(ox, oy));
    let t = if with_rest {
        pocket3d_with_rest_prev(&facets, &fp, &p, Some(&was)).map(|r| r.0)
    } else {
        match j.kind {
            Kind::Open => {
                let reach = stock_band(tool_diameter * 0.5, true);
                let stock = OpenStock { band: &fp, clear: Some(&fp) };
                pocket3d_open_prev(&facets, &rect(ox + reach, oy + reach), Some(stock), &p, Some(&was))
            }
            Kind::Closed | Kind::OneWall => pocket3d_prev(&facets, &fp, &p, Some(&was)),
            Kind::Rest => pocket3d_with_rest_prev(&facets, &fp, &p, Some(&was)).map(|r| r.0),
        }
    }?;
    let mut map = HeightMap::fine((-ox, -oy, ox, oy), over);
    judge(&Toolpath { moves: vec![swath], ..Toolpath::default() }, &mut map, br);
    let got = judge(&t, &mut map, tool_diameter * 0.5);
    Ok((t, got))
}

/// Refused by the centre-cutting law, with the reason and the way out.
#[track_caller]
fn assert_held(j: &Job) {
    match run(j, false) {
        Ok((_, got)) => panic!("posted with a plunge of {:.2} mm into stock", got.dive),
        Err(e) => {
            let said = format!("{e:?}");
            assert!(said.contains(CENTER_CUT_REFUSAL), "{said}");
            assert!(said.contains("pick a centre-cutting tool"), "{said}");
            assert!(e.ghost().is_some(), "the path with the plunge is shown: {said}");
        }
    }
}

#[test]
fn a_plunge_beside_its_cleared_core_does_not_replace_a_refusal() {
    assert_held(&HELD);
}

/// The rest passes of the operation: the whole of it is asked, not a leg.
#[test]
fn the_same_holds_with_rest_roughing() {
    assert_held(&REST);
}

/// Posted before with no plunge there: the ramp at the default angle leaves
/// another core, and the plunge would be new.
#[test]
fn a_plunge_that_was_not_posted_before_is_refused() {
    assert_held(&NEW);
}

/// The way out: a centre-cutting tool holds 3 degrees and takes no plunge.
#[test]
fn a_centre_cutting_tool_goes_down_at_the_default_angle_there() {
    for j in [&HELD, &NEW] {
        let (_, got) = run(j, true).expect("the ramp fits");
        assert!(got.straight <= 3.0 + 1e-3 && got.dive <= 0.02, "{} deg, dive {}", got.straight, got.dive);
    }
}

/// A job that was refused and holds no such plunge now posts.
#[test]
fn a_path_with_no_such_plunge_stays_free() {
    let (t, got) = run(&FREE, false).expect("the ramp fits");
    assert!(!t.notes.iter().any(|n| n.contains(CORE_DIVE)), "{:?}", t.notes);
    assert!(got.straight <= 3.0 + 1e-3 && got.dive <= 0.02, "{} deg, dive {}", got.straight, got.dive);
}

/// #10393: NAMED previously posted with a 0.92 mm rim plunge beside its
/// cleared core (#3885). Under the full-disc-clear rule it is now refused by
/// name, and a centre-cutting tool clears it without that plunge.
#[test]
fn a_plunge_that_was_posted_before_is_now_refused() {
    assert_held(&NAMED);
}

/// #10393: a non-centre-cutting tool on HELD with Entry Helix or Ramp 10 deg
/// must not plunge into stock beside its cleared core (2.37 mm on `main`).
/// It must either take another clean way in or be refused by name.
#[test]
fn non_cc_held_helix_does_not_plunge_beside_cleared_core() {
    match run_with(&HELD, false, Entry3D::Helix, 0.0, false) {
        Ok((_, got)) => assert!(got.dive <= 0.02, "posted with a plunge of {:.3} mm into stock", got.dive),
        Err(e) => {
            let said = format!("{e:?}");
            assert!(said.contains(CENTER_CUT_REFUSAL), "{said}");
            assert!(e.ghost().is_some(), "the path with the plunge is shown: {said}");
        }
    }
}

#[test]
fn non_cc_held_ramp_10_does_not_plunge_beside_cleared_core() {
    match run_with(&HELD, false, Entry3D::Ramp, 10.0, false) {
        Ok((_, got)) => assert!(got.dive <= 0.02, "posted with a plunge of {:.3} mm into stock", got.dive),
        Err(e) => {
            let said = format!("{e:?}");
            assert!(said.contains(CENTER_CUT_REFUSAL), "{said}");
            assert!(e.ghost().is_some(), "the path with the plunge is shown: {said}");
        }
    }
}

#[test]
fn non_cc_held_helix_and_ramp_10_with_rest_do_not_plunge_beside_cleared_core() {
    for (entry, angle) in [(Entry3D::Helix, 0.0), (Entry3D::Ramp, 10.0)] {
        match run_with(&HELD, false, entry, angle, true) {
            Ok((_, got)) => assert!(got.dive <= 0.02, "{entry:?} {angle}: posted with {:.3} mm dive", got.dive),
            Err(e) => {
                let said = format!("{e:?}");
                assert!(said.contains(CENTER_CUT_REFUSAL), "{entry:?} {angle}: {said}");
                assert!(e.ghost().is_some(), "{entry:?} {angle}: ghost missing: {said}");
            }
        }
    }
}
