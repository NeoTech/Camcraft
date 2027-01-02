//! #9989 point 1: a short-flute rotary ball finish after a rough is judged on
//! the standing stock that credited earlier operations leave, instead of the
//! whole setup stock.
//!
//! Provenance: Job 2 of #9852 (and #9989 point 1) on the built-in Haas VF-2 +
//! HRT210, built from our own shapes.

use super::*;

use camcraft_app::commands::{ChangeTool, CreateSetup, DeleteEntity, EditOperationParams, SelectPost, SetSetupWcsFromPivot};
use camcraft_app::operation::OpStatus;
use camcraft_app::schema::PostRef;

fn prism(ring: &[(f64, f64)], x0: f64, x1: f64) -> Mesh {
    let p = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut t = Vec::with_capacity(4 * ring.len());
    for (k, &a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        t.push(Triangle::new(p(x0, a), p(x0, b), p(x1, b)));
        t.push(Triangle::new(p(x0, a), p(x1, b), p(x1, a)));
        t.push(Triangle::new(p(x0, (0.0, 0.0)), p(x0, b), p(x0, a)));
        t.push(Triangle::new(p(x1, (0.0, 0.0)), p(x1, a), p(x1, b)));
    }
    Mesh::from_facets(t)
}

fn section(n: usize, r: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
    (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|t| (r(t) * t.cos(), r(t) * t.sin())).collect()
}

fn job2_mesh() -> Mesh {
    let (a, b, turn) = (10.864, 7.434, 158.85f64.to_radians());
    let ring = section(72, |_| 1.0)
        .into_iter()
        .map(|(c, s)| (a * c * turn.cos() - b * s * turn.sin(), a * c * turn.sin() + b * s * turn.cos()))
        .collect::<Vec<_>>();
    prism(&ring, -3.6596, 3.6596)
}

fn ball_tool(flute: f64) -> camcraft_app::tools::Tool {
    let mut ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    (ball.diameter, ball.corner_r, ball.shank_d) = (6.0, 3.0, 6.0);
    (ball.flute_len, ball.shank_len, ball.holder_d, ball.holder_len) = (flute, 60.3, 12.699, 30.0);
    ball
}

fn job2_params(stock_to_leave: f64, bottom_z: f64) -> OpParams {
    let mut p = params(Kind::Parallel, 27.064);
    let OpParams::RotaryParallel {
        tolerance,
        stepover,
        retract_z,
        top_z,
        bottom_z: bz,
        feed,
        climb,
        stated_axis,
        stock_to_leave: stl,
        ..
    } = &mut p
    else {
        panic!("the parallel params")
    };
    (*stepover, *tolerance, *stl) = (Some(5.7), 0.02, stock_to_leave);
    (*retract_z, *top_z, *bz) = (Some(Height::fixed(24.064)), Height::fixed(10.864), Height::fixed(bottom_z));
    (*feed, *climb, *stated_axis) = (250.0, false, Some([1.0, 0.0, 0.0]));
    p
}

/// Job 2 of #9852 on Haas VF-2 + HRT210, optionally with a rough ahead.
fn build_job2(rough: Option<(f64, f64)>) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Haas VF-2 + HRT210").expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("post"));
    h.execute(&world, ImportModel::from_mesh("part", job2_mesh()));
    h.execute(&world, CreateSetup::new(&world, Some("S"), None).expect("setup"));
    let at = Location { pos: Point3::new(-3.6596, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 21.828, height: 2.0 * 3.6596 }, at).expect("stock"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "S", Some([0.0; 3])).expect("pivot"));
    let mut add_f = AddTool::new(&world, "finish_ball", ball_tool(3.18)).expect("finish tool");
    add_f.clamp_to_spindle(&world);
    h.execute(&world, add_f);
    if let Some((leave, bottom)) = rough {
        let mut add_r = AddTool::new(&world, "rough_ball", ball_tool(20.0)).expect("rough tool");
        add_r.clamp_to_spindle(&world);
        h.execute(&world, add_r);
        h.execute(&world, CreateOperation::new(&world, "ROUGH", "rough_ball", SrcRef::Entity("part".into()), job2_params(leave, bottom)).expect("create rough"));
        h.execute(&world, GenerateOperation::new(&world, "ROUGH").expect("gen rough"));
    }
    h.execute(&world, CreateOperation::new(&world, "FINISH", "finish_ball", SrcRef::Entity("part".into()), job2_params(0.1, 1.0)).expect("create finish"));
    h.execute(&world, GenerateOperation::new(&world, "FINISH").expect("gen finish"));
    world
}

fn shank_hits_of(world: &World, name: &str) -> Vec<Warning> {
    let e = camcraft_app::model::find_by_name(world, name).expect("op");
    let tp = camcraft_app::model::toolpath_of(world, &e).expect("toolpath");
    tp.warnings.into_iter().filter(|w| matches!(w, Warning::ShankHit { .. })).collect()
}

fn status_of(world: &World, name: &str) -> OpStatus {
    let e = camcraft_app::model::find_by_name(world, name).expect("op");
    camcraft_app::operation::status_of(world, &e)
}

#[test]
fn job2_short_flute_finish_posts_after_rough_and_stays_held_without_rough() {
    // Control: without the rough, the short-flute finish hits uncut stock (15 findings).
    let alone = build_job2(None);
    assert_eq!(shank_hits_of(&alone, "FINISH").len(), 15, "control without rough must keep 15 ShankHit findings");
    let why = posting::post_setup_unwritten(&alone).expect_err("without rough, short flute must not post");
    assert!(why.contains("shank/holder"), "{why}");

    // With the rough ahead (20 mm flute, 0.4 mm left), the finish has 0 ShankHit and posts.
    let after_rough = build_job2(Some((0.4, 1.0)));
    assert_eq!(shank_hits_of(&after_rough, "ROUGH"), vec![], "rough has no shank hit");
    assert_eq!(shank_hits_of(&after_rough, "FINISH"), vec![], "rough cleared all standing stock from finish shank");
    let finish_e = camcraft_app::model::find_by_name(&after_rough, "FINISH").expect("finish");
    assert!(
        camcraft_app::model::toolpath_of(&after_rough, &finish_e)
            .expect("tp")
            .path
            .notes
            .iter()
            .any(|n| n == "verify: shank/holder clearance relied on the cuts that earlier operations made"),
        "finish that relied on rough must carry ROTARY_PRIOR_NOTE"
    );
    assert!(posting::post_setup_unwritten(&after_rough).is_ok(), "finish after rough must post");
}

#[test]
fn job2_finish_stays_held_when_rough_does_not_reach_uncut_metal() {
    // Rough leaves 3.4 mm stock (so standing metal remains around R 10.83 mm,
    // inside the finish's 3.18 mm flute shank at R 10.76 mm).
    let thick = build_job2(Some((3.4, 1.0)));
    assert_eq!(shank_hits_of(&thick, "ROUGH"), vec![], "rough has no shank hit");
    let hits = shank_hits_of(&thick, "FINISH");
    assert!(!hits.is_empty(), "rough leaving 3.4 mm stock leaves metal in the finish shank");
    let why = posting::post_setup_unwritten(&thick).expect_err("thick rough must keep post held");
    assert!(why.contains("shank/holder"), "{why}");
}

#[test]
fn editing_suppressing_or_deleting_rough_marks_finish_stale_and_restores_hold() {
    // 1. Suppressing the rough marks the finish Stale; regenerating brings back the 15 findings.
    let world = build_job2(Some((0.4, 1.0)));
    assert_eq!(status_of(&world, "FINISH"), OpStatus::Ok);
    let mut h = History::default();
    h.execute(&world, EditOperationParams::with_suppressed(&world, "ROUGH", true).expect("suppress"));
    assert_eq!(status_of(&world, "FINISH"), OpStatus::Stale, "suppressing rough must stale finish");
    h.execute(&world, GenerateOperation::new(&world, "FINISH").expect("regen"));
    assert_eq!(shank_hits_of(&world, "FINISH").len(), 15, "without active rough, 15 findings return");

    // 2. Deleting the rough marks the finish Stale.
    let world = build_job2(Some((0.4, 1.0)));
    h.execute(&world, DeleteEntity::new(&world, "ROUGH").expect("delete"));
    assert_eq!(status_of(&world, "FINISH"), OpStatus::Stale, "deleting rough must stale finish");

    // 3. Editing the rough's tool flute length marks the finish Stale.
    let world = build_job2(Some((0.4, 1.0)));
    let tool_e = camcraft_app::model::find_by_name(&world, "rough_ball").expect("rough tool");
    let mut shorter = camcraft_app::model::tool_of(&world, &tool_e).expect("tool");
    shorter.flute_len = 10.0;
    h.execute(&world, ChangeTool::new(&world, "rough_ball", shorter).expect("edit tool"));
    assert_eq!(status_of(&world, "FINISH"), OpStatus::Stale, "editing rough tool must stale finish");

    // 4. Editing the rough's stock_to_leave marks the rough Stale (and after regen, finish Stale).
    let world = build_job2(Some((0.4, 1.0)));
    h.execute(&world, EditOperationParams::new(&world, "ROUGH", job2_params(1.2, 1.0)).expect("edit rough"));
    h.execute(&world, GenerateOperation::new(&world, "ROUGH").expect("regen rough"));
    assert_eq!(status_of(&world, "FINISH"), OpStatus::Stale, "regenerating rough with new leave must stale finish");
}

#[test]
fn blended_post_does_not_credit_rough_for_finish_shank_check() {
    let world = build_job2(Some((0.4, 1.0)));
    let mut h = History::default();
    h.execute(&world, SelectPost::new(&world, PostRef::Named("LinuxCNC".into())).expect("linuxcnc"));
    // Switching to LinuxCNC (default G64 P0.025 blend) makes the finish Stale and refuses post.
    assert_eq!(status_of(&world, "FINISH"), OpStatus::Stale, "blending post must stale finish that read prior cuts");
    assert!(posting::post_setup_unwritten(&world).is_err(), "blending post must not post stale finish");
    // Regenerating under LinuxCNC credits nothing, so the 15 ShankHit findings return.
    h.execute(&world, GenerateOperation::new(&world, "FINISH").expect("regen"));
    assert_eq!(shank_hits_of(&world, "FINISH").len(), 15, "blending post must not credit prior rough");
    // Posting a finish generated under Haas with a blending post script at post time is refused.
    let exact = build_job2(Some((0.4, 1.0)));
    let (_, cps) = posting::script_of(&PostRef::Named("Tormach PathPilot".into())).expect("pathpilot");
    let out = std::env::temp_dir().join(format!("camcraft_9989_blend_{}.nc", std::process::id()));
    let err = posting::post_script(&exact, &out, &cps).expect_err("post-time blend must refuse a finish carrying ROTARY_PRIOR_NOTE");
    let _ = std::fs::remove_file(&out);
    assert!(err.contains("shank check reads the cuts of earlier operations"), "{err}");
}
