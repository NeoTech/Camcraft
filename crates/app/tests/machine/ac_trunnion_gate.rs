//! #1969: the machine program gate on a table-table AC trunnion whose
//! control has no RTCP judges what the non-RTCP AC trunnion pass posts:
//! the A and C it solves and the X, Y and Z the pivot swing puts the
//! machine at, never the canonical `[A, B, 0]` letters of the tool axis.
//! A lean the trunnion reaches passes the gate and posts; an A outside
//! its travel and a swing past a linear stroke are refused by name, and
//! the refusal blocks the post (the pass's own refusals of the same are
//! pinned in camcraft-post's `script_rotary` tests).
//! Provenance: our own tests over the invented trunnion of
//! `ac_trunnion_swing` (round numbers, vendor "Camcraft"); rigid motion
//! about fixed lines.
//!
//! Gate map (M4.4): covers app::machine (check_ops, trunnion_stroke), app::posting (verification_gate, post_setup).

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock, SetWcsOrigin};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::machine::{check_document, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::setup_trunnion::WorkDatum;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::*;

use crate::ac_trunnion_swing::machine;
use crate::ac_trunnion_track::{posted, trunnion};

/// The test trunnion with A's travel `a` and the linear strokes `lin`
/// (X, Y, Z; None keeps the file's).
fn trunnion_machine(a: (f64, f64), lin: [Option<(f64, f64)>; 3]) -> Machine {
    let mut m: Machine = machine(300.0, Some([0.0, 0.0, -40.0]));
    for ax in &mut m.axes {
        match ax.name.as_str() {
            "A" => ax.travel = Some(a),
            "X" if lin[0].is_some() => ax.travel = lin[0],
            "Y" if lin[1].is_some() => ax.travel = lin[1],
            "Z" if lin[2].is_some() => ax.travel = lin[2],
            _ => {}
        }
    }
    m
}

/// A 40 x 40 x 20 block on the platter and one 5-axis contour, generated
/// (so it is fresh), then holding `path` in place of its own; `tag`
/// names the test's own post script file.
fn doc(m: Machine, path: Toolpath, tag: &str) -> World {
    doc_at(m, path, tag, [0.0; 3])
}

/// [`doc`] with the work offset (and the block and stock with it) at
/// `wcs`; `path` is in world coordinates.
fn doc_at(m: Machine, path: Toolpath, tag: &str, wcs: [f64; 3]) -> World {
    doc_posted(m, path, tag, wcs, true)
}

/// [`doc_at`] posted by a script that runs the pass (`declares`) or by
/// the same script without the declaration.
fn doc_posted(m: Machine, path: Toolpath, tag: &str, wcs: [f64; 3], declares: bool) -> World {
    doc_after(m, path, tag, wcs, declares, |_, _| {})
}

/// [`doc_posted`] with `before` run ahead of the 5-axis contour, so the
/// operations it makes come first in the program.
fn doc_after(m: Machine, path: Toolpath, tag: &str, wcs: [f64; 3], declares: bool, before: impl FnOnce(&World, &mut History)) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "test".into(), Some(m)).expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::File(script(tag, declares))).expect("post"));
    let o = Point3::new(wcs[0], wcs[1], wcs[2]);
    if wcs != [0.0; 3] {
        h.execute(&world, SetWcsOrigin::new(&world, Location { pos: o, ..Location::default() }).expect("G54"));
    }
    let block = camcraft_app::geometry::cube(Point3::new(o.x - 20.0, o.y - 20.0, o.z), Point3::new(o.x + 20.0, o.y + 20.0, o.z + 20.0));
    h.execute(&world, ImportModel::from_mesh("block", block));
    let at = Location { pos: o, ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, at).expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "BN-0600", t).expect("tool"));
    before(&world, &mut h);
    let five = contour5d();
    h.execute(&world, CreateOperation::new(&world, "FIVE", "BN-0600", SrcRef::Entity("block".into()), five).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "FIVE").expect("generate"));
    let e = camcraft_app::model::find_by_name(&world, "FIVE").expect("the op");
    assert!(camcraft_app::model::toolpath_of(&world, &e).is_some(), "FIVE generated");
    e.entity_view(&world).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    world
}

/// The 5-axis contour each document makes.
fn contour5d() -> OpParams {
    OpParams::Contour5D {
        tolerance: 0.25,
        clearance_z: Height::fixed(45.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(10.0),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 15.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        shank_avoid: false,
        chord_tolerance: None,
        picks: Default::default(),
    }
}

/// A user's post that writes what each motion hook reads, and opts into
/// the non-RTCP AC trunnion pass when `declares` (no shipped post does
/// yet). One file per test tag and declaration.
fn script(tag: &str, declares: bool) -> String {
    let path = std::env::temp_dir().join(format!("camcraft_ac1969_pass_{tag}_{declares}_{}.cps", std::process::id()));
    let flag = if declares { "var trunnionInverseKinematics = true;\n" } else { "" };
    let text = format!(
        r#"description = "trunnion pass test";
{flag}function w(t) {{
  var p = properties;
  writeln(t + " X" + p.X + " Y" + p.Y + " Z" + p.Z + " A" + p.A + " B" + p.B + " C" + p.C + " FI" + p.InverseTimeFeed);
}}
function onRapid() {{ w("R"); }}
function onLinear() {{ w("L"); }}
"#
    );
    std::fs::write(&path, text).expect("write the pass script");
    path.to_string_lossy().into_owned()
}

/// A lean of `deg` toward `toward` (a unit XY direction) from +Z.
fn lean(deg: f64, toward: [f64; 2]) -> [f64; 3] {
    let (s, c) = (deg.to_radians().sin(), deg.to_radians().cos());
    [s * toward[0], s * toward[1], c]
}

/// Over the block, in air: down upright, lean, a feed across, back up upright.
fn leaning_path(axis: [f64; 3]) -> Toolpath {
    let up = [0.0, 0.0, 1.0];
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p(10.0, 45.0), p(10.0, 45.0), None).with_axis(up),
        Move::new(MoveKind::Rapid, p(10.0, 45.0), p(10.0, 30.0), None).with_axis(axis),
        Move::new(MoveKind::Feed, p(10.0, 30.0), p(-10.0, 30.0), Some(300.0)).with_axis(axis),
        Move::new(MoveKind::Rapid, p(-10.0, 30.0), p(-10.0, 45.0), None).with_axis(up),
    ])
}

/// Post the document; the program's text when it posts.
fn post(world: &World, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft_ac1969_{tag}_{}.nc", std::process::id()));
    let r = camcraft_app::posting::post_setup(world, &out).map(|_| std::fs::read_to_string(&out).expect("the program"));
    let _ = std::fs::remove_file(&out);
    r
}

#[test]
fn a_lean_the_trunnion_reaches_passes_the_gate_and_posts() {
    // Toward +X the canonical letters read B 20: the trunnion has no B,
    // it turns C a quarter and tilts A 20. The gate judges that pose.
    let m = trunnion_machine((-120.0, 120.0), [None; 3]);
    let world = doc(m.clone(), leaning_path(lean(20.0, [1.0, 0.0])), "reach");
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    let nc = post(&world, "reach").unwrap_or_else(|e| panic!("the reachable lean posts: {e}"));
    // The pass ran: its feed block carries an inverse-time feed and the
    // solved A of the 20 degree lean.
    let feed = nc.lines().find(|l| l.starts_with('L')).unwrap_or_else(|| panic!("a feed block: {nc}"));
    let a: f64 = feed.split(" A").nth(1).and_then(|t| t.split(' ').next()).and_then(|t| t.parse().ok()).expect("an A word");
    assert!((a.abs() - 20.0).abs() < 1e-3, "{feed}");
    assert!(!feed.contains("FInull"), "{feed}");
}

#[test]
fn an_a_outside_its_travel_is_refused_by_name_and_blocks_the_post() {
    // The same lean on a cradle that tilts only ±10: no turn of C brings
    // a 20 degree lean inside, so A is named with its travel.
    let m = trunnion_machine((-10.0, 10.0), [None; 3]);
    let world = doc(m.clone(), leaning_path(lean(20.0, [1.0, 0.0])), "a_travel");
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains("axis A travel limit [-10, 10]")),
        "{:?}",
        c.problems
    );
    assert!(!c.problems.iter().any(|p| p.contains("B axis")), "{:?}", c.problems);
    let err = post(&world, "a_travel").expect_err("never silently posted");
    assert!(err.contains("axis A travel limit"), "{err}");
}

#[test]
fn a_pivot_swing_past_a_linear_stroke_is_refused_where_the_tip_alone_fits() {
    // Toward -Y the canonical letter is A alone, inside its travel, and
    // every tool tip stands inside the strokes - today's whole check.
    // The pass swings the work about the A line, so the machine's X, Y
    // or Z goes further than the tip: the stroke is set just short of
    // the solved reach, and only the solved pose crosses it.
    let path = leaning_path(lean(30.0, [0.0, -1.0]));
    let solved = posted(&trunnion(-120.0, 120.0), &path, None);
    let tips = |k: usize| path.moves.iter().map(move |m| [m.to.x, m.to.y, m.to.z][k].abs()).fold(0.0, f64::max);
    let reach = |k: usize| solved.iter().map(|s| s.to.xyz[k].abs()).fold(0.0, f64::max);
    let (k, far) = (0..3).map(|k| (k, reach(k))).max_by(|a, b| (a.1 - tips(a.0)).total_cmp(&(b.1 - tips(b.0)))).expect("three axes");
    assert!(far - tips(k) > 2.0, "the swing reaches past the tip: {far} vs {}", tips(k));
    let stroke = far - 1.0;
    let mut lin = [None; 3];
    lin[k] = Some((-stroke, stroke));
    let m = trunnion_machine((-120.0, 120.0), lin);
    let world = doc(m.clone(), path, "swing");
    let name = ["X", "Y", "Z"][k];
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains(&format!("{name} at")) && p.contains("travel")),
        "{name} stroke {stroke:.3}: {:?}",
        c.problems
    );
    let err = post(&world, "swing").expect_err("never silently posted");
    assert!(err.contains(&format!("{name} at")), "{err}");
}

#[test]
fn an_indexed_section_keeps_the_canonical_judgment() {
    // A 3+2 slot tilted 30 degrees toward +X (the canonical B 30). Its
    // letters are the script's: one script solves A and C itself, another
    // writes the canonical B 30, and no manifest says which (review of
    // #5219). So the gate judges the canonical letters, as before: the
    // machine has no B, and the section is named.
    let m = trunnion_machine((-120.0, 120.0), [None; 3]);
    let world = crate::ac_trunnion_ops::doc(m.clone(), Some((0.0, 30.0)));
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.iter().any(|p| p.contains("B axis")), "{:?}", c.problems);
}

#[test]
fn a_lean_whose_post_does_not_run_the_pass_is_refused_and_blocks_the_post() {
    // The review's probe: the lean that passes with a post that runs the
    // pass, posted by the same script without the declaration. That
    // script gets the stream untouched and would write B 20 on a machine
    // with no B; the gate names the section, and the post is blocked.
    let m = trunnion_machine((-120.0, 120.0), [None; 3]);
    let world = doc_posted(m.clone(), leaning_path(lean(20.0, [1.0, 0.0])), "no_pass", [0.0; 3], false);
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains("does not declare trunnionInverseKinematics = true")),
        "{:?}",
        c.problems
    );
    let err = post(&world, "no_pass").expect_err("never silently posted");
    assert!(err.contains("trunnionInverseKinematics"), "{err}");
}

#[test]
fn the_slides_are_judged_on_the_setups_work_datum() {
    // The lean that passes on X travel ±200. The setup sets G54 250 mm
    // toward -X of the platter centre (machine (-250, 0, -240); the file
    // puts the pivot at (0, 0, -200) and the platter 40 mm under it), so
    // every posted X is 250 mm larger: past +200, refused by name.
    let m = trunnion_machine((-120.0, 120.0), [Some((-200.0, 200.0)), None, None]);
    let world = doc(m.clone(), leaning_path(lean(20.0, [1.0, 0.0])), "datum");
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    crate::ac_trunnion_mount::mount(&world, None, Some(WorkDatum::CPlatter));
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.is_empty(), "the platter datum is the file's: {:?}", c.problems);
    crate::ac_trunnion_mount::mount(&world, None, Some(WorkDatum::Machine([-250.0, 0.0, -240.0])));
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains("puts X at") && p.contains("travel")), "{:?}", c.problems);
}

#[test]
fn a_mount_that_does_not_resolve_is_refused_by_name() {
    // No pivot in the file or the setup: the datum cannot be placed, and
    // the slides cannot be read.
    let mut m = crate::ac_trunnion_mount::unpivoted();
    for ax in m.axes.iter_mut().filter(|a| a.name == "A") {
        ax.travel = Some((-120.0, 120.0));
    }
    let world = doc(m.clone(), leaning_path(lean(20.0, [1.0, 0.0])), "unresolved");
    crate::ac_trunnion_mount::mount(&world, None, Some(WorkDatum::PartWcs));
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains("not judged") && p.contains("A pivot")),
        "{:?}",
        c.problems
    );
}

#[test]
fn a_simultaneous_section_off_the_world_origin_is_refused_by_name() {
    // The lean that passes at the world origin, with the work offset (and
    // the block, the stock and the path) moved to Y 80. The pass solves
    // the record's world X, Y and Z, so what it posts cannot be matched
    // to the solve here: the section is refused by name, and the refusal
    // blocks the post. It is never judged reachable.
    let m = trunnion_machine((-120.0, 120.0), [None; 3]);
    let base = leaning_path(lean(20.0, [1.0, 0.0]));
    let shifted = |p: Point3| Point3::new(p.x, p.y + 80.0, p.z);
    let moved = Toolpath::new(
        base.moves
            .iter()
            .map(|mv| {
                let mut mv = *mv;
                mv.from = shifted(mv.from);
                mv.to = shifted(mv.to);
                mv
            })
            .collect(),
    );
    let world = doc_at(m.clone(), moved, "off_origin", [0.0, 80.0, 0.0]);
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains("not judged") && p.contains("work offset at (0.000, 80.000, 0.000)")),
        "{:?}",
        c.problems
    );
    let err = post(&world, "off_origin").expect_err("never silently posted");
    assert!(err.contains("not judged"), "{err}");
}

#[test]
fn an_arc_in_a_simultaneous_section_is_refused_by_name_as_the_pass_refuses_it() {
    // Review of #5219: the pass takes straight moves only and refuses a
    // move with a centre; the gate read the arc as its chords and passed
    // it. The lean that passes, with its feed across made a half circle.
    let m = trunnion_machine((-120.0, 120.0), [None; 3]);
    let mut path = leaning_path(lean(20.0, [1.0, 0.0]));
    path.moves[2] = path.moves[2].with_arc(Point2::new(0.0, 0.0), true);
    let world = doc(m.clone(), path, "arc");
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains("is an arc")), "{:?}", c.problems);
    let err = post(&world, "arc").expect_err("never silently posted");
    assert!(err.contains("is an arc"), "{err}");
    // Review of #5219: both name the same move, counted from 1 as the
    // pass counts it (the third path move is "move 3").
    let named = "move 3 of the simultaneous 5-axis section is an arc";
    assert!(c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains(named)), "{:?}", c.problems);
    assert!(err.contains(named), "{err}");
}

#[test]
fn a_section_after_a_tilted_section_the_pass_left_alone_is_refused_by_name() {
    // Review of #5219: a 3+2 slot at A 30 ends tilted, and the pass does
    // not solve it, so the machine pose where FIVE starts is not known:
    // the pass refuses FIVE ("the section starts after a rotated move").
    // The gate read FIVE as the program's first section and passed it.
    let m = trunnion_machine((-120.0, 120.0), [None; 3]);
    let slot_first = |world: &World, h: &mut History| {
        let mut t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        t.rpm = 8000.0;
        h.execute(world, AddTool::new(world, "EM 6", t).expect("slot tool"));
        let slot = OpParams::Slot {
            a: Point2::new(-10.0, 0.0),
            b: Point2::new(10.0, 0.0),
            width: 6.0,
            floor_radius: 0.0,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(35.0),
            retract_z: Some(Height::fixed(25.0)),
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(19.5),
            stepdown: 0.5,
            stepover: 2.0,
            feed: 400.0,
            plunge_feed: 100.0,
            climb: true,
            entry: camcraft_app::machining3d::Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: camcraft_app::links::Links::PLANAR,
            tilt: Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 30.0, b_deg: 0.0, origin: [0.0; 3] }),
            extend_start: 0.0,
            extend_end: 0.0,
            picks: Default::default(),
        };
        h.execute(world, CreateOperation::new(world, "SLOT", "EM 6", SrcRef::Stock, slot).expect("slot"));
        h.execute(world, GenerateOperation::new(world, "SLOT").expect("generate the slot"));
    };
    let world = doc_after(m.clone(), leaning_path(lean(20.0, [1.0, 0.0])), "after_tilt", [0.0; 3], true, slot_first);
    let slot = camcraft_app::model::find_by_name(&world, "SLOT").expect("the slot");
    let ends = camcraft_app::model::toolpath_of(&world, &slot).and_then(|t| t.path.moves.last().and_then(|mv| mv.axis));
    assert!(ends.is_some_and(|a| a[2] < 0.99), "the slot ends tilted: {ends:?}");
    let c = check_document(&world, &m).expect("checks");
    assert!(
        c.problems.iter().any(|p| p.starts_with("FIVE:") && p.contains("not judged") && p.contains("ends tilted")),
        "{:?}",
        c.problems
    );
    // The gate's refusal blocks the post before the pass would refuse it.
    let err = post(&world, "after_tilt").expect_err("never silently posted");
    assert!(err.contains("ends tilted"), "{err}");
}

#[test]
fn a_section_entered_from_a_solved_section_starts_on_the_setups_work_datum() {
    // Review of #5219: the pass carries a solved pose from one section to
    // the next with the work datum added, and reads it less the next
    // section's datum, so the entry stands on the setup's mount. The gate
    // solved the section before without the mount: with G54 250 mm toward
    // -X of the platter centre (as in the datum test above, every posted
    // X 250 mm larger), FIVE's entry stood 250 mm short in X, outside an
    // X stroke of (100, 400) that every posted pose is inside.
    let m = trunnion_machine((-120.0, 120.0), [Some((100.0, 400.0)), None, None]);
    let first = |world: &World, h: &mut History| {
        h.execute(world, CreateOperation::new(world, "FIRST", "BN-0600", SrcRef::Entity("block".into()), contour5d()).expect("first op"));
        h.execute(world, GenerateOperation::new(world, "FIRST").expect("generate the first op"));
        let e = camcraft_app::model::find_by_name(world, "FIRST").expect("the first op");
        e.entity_view(world).set(camcraft_app::schema::Toolpath::new(leaning_path(lean(20.0, [1.0, 0.0])), Vec::new()));
    };
    let world = doc_after(m.clone(), leaning_path(lean(20.0, [1.0, 0.0])), "datum_entry", [0.0; 3], true, first);
    crate::ac_trunnion_mount::mount(&world, None, Some(WorkDatum::Machine([-250.0, 0.0, -240.0])));
    let c = check_document(&world, &m).expect("checks");
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    let nc = post(&world, "datum_entry").unwrap_or_else(|e| panic!("both sections post: {e}"));
    assert!(nc.lines().filter(|l| l.starts_with('L')).count() >= 2, "{nc}");
}
