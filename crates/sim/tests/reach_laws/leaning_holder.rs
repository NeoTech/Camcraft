//! #5645: a leaning holder is judged as the capped cylinder it is.
//! The upright column that holds the cylinder reaches past it, and
//! used to convict a wall the cylinder clears by more than half a
//! millimetre. A wall the cylinder does reach still convicts. An
//! axis with no direction keeps the column and says so.
//!
//! Provenance: our own fixture, the band geometry of
//! `verify::tilt_band`; no vendor material.
//!
//! Gate map (#5645): covers camcraft_sim::verify (tilt_band, sample_batch).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("rect: {e:?}"),
    }
}

/// 30 degrees off +Z, toward -Y.
fn lean_away() -> [f64; 3] {
    let t = 30f64.to_radians();
    [0.0, -t.sin(), t.cos()]
}

fn mv(kind: MoveKind, from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    Move {
        rotary: None,
        kind,
        from,
        to,
        feed: if kind == MoveKind::Rapid { None } else { Some(500.0) },
        arc: None,
        axis,
    }
}

/// Plunge far from the wall, so the pose is already held, then feed
/// to the wall. The feed does not change the pose, so law (c3)'s
/// swing stays quiet and law (c) is the reading under test.
fn approach(axis: Option<[f64; 3]>) -> Toolpath {
    let moves = vec![
        mv(MoveKind::Plunge, Point3::new(0.0, 200.0, 160.0), Point3::new(0.0, 200.0, 0.0), axis),
        mv(MoveKind::Feed, Point3::new(0.0, 200.0, 0.0), Point3::new(0.0, 0.0, 0.0), axis),
    ];
    Toolpath { moves, ..Toolpath::default() }
}

/// Ball radius 5, shank no wider, holder radius 20 from 30 to 70
/// above the tip. At 30 degrees toward -Y the cylinder reaches about
/// Y -52.32 and the column reaches Y -55.
fn holder() -> ToolGeom {
    ToolGeom {
        radius: 5.0,
        nose_radius: 0.0,
        flute_len: 10.0,
        shank_radius: 5.0,
        shank_len: 20.0,
        holder_radius: 20.0,
        holder_len: 40.0,
    }
}

fn judge(path: &Toolpath, tool: &ToolGeom, region: &Region, stock: &Region) -> Vec<Warning> {
    let cx = VerifyContext {
        region,
        stock: Some(stock),
        model: None,
        tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 150.0,
        clearance_z: 200.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(path, &cx)
}

fn shank(w: &[Warning]) -> Vec<&Warning> {
    w.iter()
        .filter(|w| matches!(w, Warning::ShankHit { .. } | Warning::ShankEnclosure { .. }))
        .collect()
}

/// The stock's south wall sits at Y -54.2 (sample about -54.15 after
/// the boundary nudge). That is inside the column and 1.8 mm clear of
/// the cylinder. The region's own wall at Y -53 is also clear of the
/// cylinder, by 0.6 mm. Neither is a collision.
#[test]
fn a_leaning_holder_that_clears_a_wall_by_millimetres_is_not_a_hit() {
    let region = rect(-80.0, -53.0, 80.0, 250.0);
    let stock = rect(-80.0, -54.2, 80.0, 250.0);
    let w = judge(&approach(Some(lean_away())), &holder(), &region, &stock);
    assert!(shank(&w).is_empty(), "a clear cylinder must pass: {w:?}");
}

/// The same holder against a wall at Y -51 (sample about -50.95).
/// The cylinder reaches Y -52.32, so the wall is a real meeting and
/// stays a shank hit.
#[test]
fn a_leaning_holder_that_meets_a_wall_still_collides() {
    let region = rect(-80.0, -53.0, 80.0, 250.0);
    let stock = rect(-80.0, -51.0, 80.0, 250.0);
    let w = judge(&approach(Some(lean_away())), &holder(), &region, &stock);
    assert!(
        w.iter().any(|w| matches!(w, Warning::ShankHit { part: true, .. } | Warning::ShankHit { part: false, .. })),
        "the cylinder reaches this wall: {w:?}"
    );
}

/// A shank 1 mm wider than the ball, leaned toward the wall, still
/// rubs a wall the ball clears. The same reading as the 0.02 mm rub
/// on a ball the shank is wider than (#5645).
#[test]
fn a_leaning_shank_wider_than_the_ball_still_rubs_the_wall() {
    let mut tool = holder();
    tool.radius = 5.0;
    tool.shank_radius = 6.0;
    tool.shank_len = 30.0;
    tool.holder_radius = 6.0;
    tool.holder_len = 10.0;
    let t = 10f64.to_radians();
    let axis = [0.0, -t.sin(), t.cos()];
    // Wall just outside the 5 mm flute and inside the 6 mm shank.
    let region = rect(-40.0, -5.4, 40.0, 80.0);
    let stock = rect(-40.0, -5.6, 40.0, 80.0);
    let w = judge(&approach(Some(axis)), &tool, &region, &stock);
    assert!(w.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "the wider shank rubs: {w:?}");
}

/// An axis with no direction cannot be a cylinder. The column stands,
/// and the finding says it is an enclosure and by how much.
#[test]
fn an_unreadable_axis_names_the_enclosure_and_its_slack() {
    let tool = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 10.0,
        shank_radius: 5.0,
        shank_len: 20.0,
        holder_radius: 15.0,
        holder_len: 30.0,
    };
    let axis = Some([0.0, 0.0, 0.0]);
    let moves = vec![mv(
        MoveKind::Feed,
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(2.0, 0.0, 0.0),
        axis,
    )];
    let path = Toolpath { moves, ..Toolpath::default() };
    let region = rect(-8.0, -8.0, 8.0, 8.0);
    let stock = rect(-40.0, -40.0, 40.0, 40.0);
    let w = judge(&path, &tool, &region, &stock);
    let enc: Vec<_> = w.iter().filter(|w| matches!(w, Warning::ShankEnclosure { .. })).collect();
    assert!(!enc.is_empty(), "the column must say it is an enclosure: {w:?}");
    assert!(w.iter().any(|w| matches!(w, Warning::NonFinite { .. })), "{w:?}");
    assert!(!w.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "not a silent collision: {w:?}");
    let text = enc[0].to_string();
    assert!(text.contains("enclosure reading") && text.contains("mm past the cylinder"), "{text}");
}
