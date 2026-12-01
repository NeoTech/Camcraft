//! #1531 pilot: the lab-only export driver. An ignored test reads a job
//! list and its meshes, and writes the planned motion as JSON for
//! measurement scripts that share no code with the planner.
//!
//! The output is not a toolpath file. Nothing reads it back, and it
//! holds no post, machine or setup data, so it can't be posted.
//!
//! Provenance: our own test harness on synthetic parts.

use std::fs;
use std::path::Path;
use std::time::Instant;

use serde_json::{json, Value};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::entry::Entry3D;
use crate::geometry::slice::slice;
use crate::geometry::Triangle;
use crate::links::Links as RoughLinks;
use crate::machining2d::{contour, ContourParams, Lead, Side};

use super::{
    emit, plan, work_top, Contour, Level, Links, LoopCount, Schedule, ShapedMotion, ShapedTool, SteepSide,
    CONTACT_PAD,
};

/// The version of the JSON. The measurement scripts check it.
pub(super) const FORMAT: &str = "camcraft-1531-pilot-1";

/// The pilot's stock stands this far (mm) over each job's Top. The jobs
/// have no stock key, so the driver works the stock top out from it.
const STOCK_OVER_TOP: f64 = 2.0;

/// The job folder: `jobs.json`, and the ASCII STL files it names. Only
/// ASCII keeps the coordinates in f64.
pub(super) const JOBS: &str = "CAMCRAFT_1531_JOBS";

/// The output folder. One file is written for each job.
const OUT: &str = "CAMCRAFT_1531_OUT";

pub(super) fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or_else(|| panic!("job needs a number for {key}: {v}"))
}

pub(super) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("job needs text for {key}: {v}"))
}

pub(super) fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().unwrap_or_else(|| panic!("job needs a list for {key}: {v}"))
}

/// A name from the job list, used as a file name. A path is refused, so
/// the driver can't write outside its output folder.
fn file_name<'a>(v: &'a Value, key: &str) -> &'a str {
    let name = text(v, key);
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    assert!(!name.is_empty() && !name.contains("..") && name.chars().all(plain), "not a plain file name: {name}");
    name
}

pub(super) fn read_mesh(dir: &Path, job: &Value) -> Vec<Triangle> {
    let name = file_name(job, "stl");
    let bytes = fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(bytes.starts_with(b"solid"), "{name} must be ASCII STL, for f64 coordinates");
    let mesh = camcraft_geometry::mesh_read::stl::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
    mesh.facets.to_vec()
}

/// `[kind, from xyz, to xyz, feed or null, arc or null]`, where an arc
/// is `[centre x, centre y, ccw]` in XY.
fn move_json(m: &Move) -> Value {
    let kind = match m.kind {
        MoveKind::Rapid => "rapid",
        MoveKind::Feed => "feed",
        MoveKind::Plunge => "plunge",
    };
    let arc = m.arc.map(|a| {
        assert!(a.plane.is_xy(), "the pilot only reads arcs in XY");
        json!([a.center.x, a.center.y, a.ccw])
    });
    assert!(m.axis.is_none() && m.rotary.is_none(), "the pilot only reads upright motion");
    json!([kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z, m.feed, arc])
}

fn path_json(path: &Toolpath) -> Value {
    json!({
        "moves": path.moves.iter().map(move_json).collect::<Vec<_>>(),
        "notes": path.notes,
        "arcs": path.arc_count(),
        "joined": path.is_chained(),
    })
}

fn count_json(c: LoopCount) -> Value {
    json!({ "outer": c.outer, "holes": c.holes })
}

fn contour_json(c: &Contour) -> Value {
    json!({ "hole": c.hole, "points": c.points.len() })
}

fn level_json(l: &Level) -> Value {
    json!({
        "tip": l.tip,
        "bare": count_json(l.bare),
        "padded": count_json(l.padded),
        "kept": count_json(l.kept()),
        "agrees": l.agrees(),
        "contours": l.contours.iter().map(contour_json).collect::<Vec<_>>(),
    })
}

/// Where one 45 degree edge falls in the schedule. The job gives the
/// edge's height and its steep side, from the part's own numbers.
fn edge_json(edge: &Value, tool: &ShapedTool, schedule: &Schedule) -> Value {
    let side = match text(edge, "steep") {
        "above" => SteepSide::Above,
        "below" => SteepSide::Below,
        other => panic!("steep must be above or below, not {other}"),
    };
    let tip = tool.contact_tip(num(edge, "z"), num(edge, "nz"));
    let (upper, lower) = schedule.bracket(tip);
    let phase = match (upper, lower) {
        (Some(u), Some(l)) if u > l => Some((tip - l) / (u - l)),
        (Some(_), Some(_)) => Some(0.0),
        _ => None,
    };
    json!({
        "name": text(edge, "name"),
        "tip": tip,
        "upper": upper,
        "lower": lower,
        "phase_above_lower": phase,
        "guard": schedule.guard(tip, side),
    })
}

/// A shaped waterline with both link rules, over the same contours. The
/// `today` path is for comparison only, and the output says so.
fn finish(job: &Value, facets: &[Triangle]) -> Value {
    let tool = ShapedTool { diameter: num(job, "diameter"), corner: num(job, "corner"), flute: num(job, "flute") };
    let (top, bottom, stepdown) = (num(job, "top"), num(job, "bottom"), num(job, "stepdown"));
    let schedule = Schedule::new(top, bottom, stepdown).unwrap();
    let started = Instant::now();
    let levels = plan(facets, &tool, &schedule).unwrap();
    let plan_seconds = started.elapsed().as_secs_f64();
    let work_top_z = work_top(facets, top + STOCK_OVER_TOP);
    let motion = |links| ShapedMotion {
        work_top_z,
        clearance_z: num(job, "clearance"),
        rapid_floor_z: num(job, "rapid_floor"),
        retract_z: num(job, "retract"),
        feed: num(job, "feed"),
        plunge_feed: num(job, "plunge_feed"),
        climb: true,
        links,
    };
    let path = |links| path_json(&emit(&levels, &motion(links)).unwrap());
    json!({
        "pad": CONTACT_PAD,
        "plan_seconds": plan_seconds,
        "schedule": {
            "top": top,
            "bottom": bottom,
            "stepdown": stepdown,
            "levels": schedule.tips().len(),
            "last_step": schedule.last_step(),
            "contoured": "every level, as whole loops",
            "measured": "chosen by the measurement scripts, not here",
            "edges": list(job, "edges").iter().map(|e| edge_json(e, &tool, &schedule)).collect::<Vec<_>>(),
        },
        "levels": levels.iter().map(level_json).collect::<Vec<_>>(),
        "work_top": work_top_z,
        "paths": { "checked": path(Links::Checked), "today": path(Links::Today) },
        "comparison_only": ["today"],
    })
}

/// A roughing pass from CamCraft's own 2D contour, around the outside
/// of one section of the part. It keeps the arcs that contour fits.
fn rough(job: &Value, facets: &[Triangle]) -> Value {
    let section = slice(facets, num(job, "section_z")).unwrap();
    let started = Instant::now();
    let path = contour(
        &section,
        &ContourParams {
            tool_diameter: num(job, "diameter"),
            stock_to_leave: num(job, "leave"),
            clearance_z: num(job, "clearance"),
            retract_z: num(job, "retract"),
            top_z: num(job, "top"),
            bottom_z: num(job, "bottom"),
            stepdown: num(job, "stepdown"),
            feed: num(job, "feed"),
            plunge_feed: num(job, "plunge_feed"),
            climb: true,
            side: Side::Outside,
            lead: Lead::None,
            tolerance: num(job, "tolerance"),
            tab_count: 0,
            tab_width: 5.0,
            tab_height: 1.0,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: RoughLinks::PLANAR,
            picks: Default::default(),
        },
    )
    .unwrap();
    json!({
        "plan_seconds": started.elapsed().as_secs_f64(),
        "paths": { "rough": path_json(&path) },
    })
}

/// Run it in release, with both folders set:
/// `cargo test -p camcraft-motion --release --lib shaped::pilot -- --ignored --nocapture`
///
/// The release gate runs every ignored test of this crate. With neither
/// folder set, this does nothing and says so: that run checks nothing.
/// With only one set, it fails.
///
/// **Move this test out of the repo, or remove it, before any pull
/// request.** A test that can pass without checking anything must not
/// stay in the release gate.
#[test]
#[ignore = "lab run for #1531: needs CAMCRAFT_1531_JOBS and CAMCRAFT_1531_OUT (release, minutes)"]
fn export_pilot_paths() {
    let (jobs_dir, out_dir) = match (std::env::var_os(JOBS), std::env::var_os(OUT)) {
        (Some(jobs), Some(out)) => (jobs, out),
        (None, None) => {
            println!("nothing exported: {JOBS} and {OUT} are not set");
            return;
        }
        _ => panic!("set both {JOBS} and {OUT}"),
    };
    let (jobs_dir, out_dir) = (Path::new(&jobs_dir), Path::new(&out_dir));
    let source = fs::read_to_string(jobs_dir.join("jobs.json")).unwrap();
    let jobs: Value = serde_json::from_str(&source).unwrap();
    assert_eq!(text(&jobs, "format"), FORMAT);
    let jobs = list(&jobs, "jobs");
    assert!(!jobs.is_empty(), "the job list is empty");
    fs::create_dir_all(out_dir).unwrap();
    for job in jobs {
        let facets = read_mesh(jobs_dir, job);
        let body = match text(job, "kind") {
            "finish" => finish(job, &facets),
            "rough" => rough(job, &facets),
            other => panic!("unknown job kind {other}"),
        };
        let out = json!({
            "format": FORMAT,
            "experimental": true,
            "postable": false,
            "job": job,
            "facets": facets.len(),
            "result": body,
        });
        let name = file_name(job, "name");
        let bytes = serde_json::to_vec(&out).unwrap();
        fs::write(out_dir.join(format!("{name}.json")), &bytes).unwrap();
        println!("{name}: {} facets, {} bytes", facets.len(), bytes.len());
    }
}
