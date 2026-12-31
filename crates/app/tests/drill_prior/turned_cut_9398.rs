//! #9398, review: Setup2 is turned about Z and cuts a boss of a model stock with other
//! cutters and moves than a flat slot. The drill of Setup3 hops at Z29 through the place of
//! the boss. The top of the box comes down only where the record proves that no metal stands
//! over it. A cut that gives no proof (a taper) leaves the box as it was: held.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9398): covers app::rest (across, unseen, later_cuts), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::tools::{TaperTip, Tool, ToolKind};
use flecs_ecs::prelude::World;

use super::carried_rib_9373::{HELD, Job, LAND, On, POSTS};
use super::low_hop_beside_9001::long_mill;

/// The operation "Boss" with `tool`. Its path is a plunge, a feed and a rapid up for each of
/// `feeds`. They are along the axes of the model; `s` and `c` are the sine and the cosine of
/// the turn of the setup.
pub(super) fn feed_along(w: &World, h: &mut History, tool: &Tool, feeds: &[[Point3; 2]], (s, c): (f64, f64)) {
    h.execute(w, AddTool::new(w, "Third", tool.clone()).expect("tool"));
    let trace = OpParams::Trace {
        clearance_z: Height::fixed(50.0),
        retract_z: None,
        top_z: Height::fixed(6.0),
        bottom_z: Height::fixed(5.0),
        stepdown: 1.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        tilt: None,
        picks: Default::default(),
        edge: None,
    };
    h.execute(w, CreateOperation::new(w, "Boss", "Third", SrcRef::Entity("part".into()), trace).expect("trace"));
    h.execute(w, GenerateOperation::new(w, "Boss").expect("trace path"));
    let e = model::find_by_name(w, "Boss").expect("op");
    let mut tp = model::toolpath_of(w, &e).expect("path");
    let here = |p: Point3| Point3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z);
    let up = |p: Point3| Point3::new(p.x, p.y, 50.0);
    let mut moves: Vec<Move> = Vec::new();
    for [a, b] in feeds.iter().map(|f| f.map(here)) {
        if let Some(last) = moves.last().map(|m| m.to) {
            moves.push(Move::new(MoveKind::Rapid, last, up(a), None));
        }
        moves.push(Move::new(MoveKind::Plunge, up(a), a, Some(200.0)));
        moves.push(Move::new(MoveKind::Feed, a, b, Some(800.0)));
        moves.push(Move::new(MoveKind::Rapid, b, up(b), None));
    }
    tp.path.moves = moves;
    // The findings belong to the path that is gone.
    e.entity_view(w).set(camcraft_app::schema::Toolpath::new(tp.path, Vec::new()));
}

/// Setup2 is turned by `deg` and cuts with `tool` along `feeds`. The drill of Setup3 hops at
/// `z` over the whole block, along the line at `y` of the model.
fn after(on: &[On], tool: &Tool, feeds: &[[Point3; 2]], deg: f64, (y, z): (f64, f64)) -> (bool, bool) {
    let (s, c) = f64::to_radians(deg).sin_cos();
    let at = |x: f64| Point2::new(c * x - s * y, s * x + c * y);
    let job = Job { cuts: vec![(-20.0, 12.0, 10.0)], turn: [0.0, 0.0, deg], third: true, third_by: Some((tool.clone(), feeds.to_vec())), ..Job::new(12.0, on) };
    job.hop(z, at(-35.0), at(35.0))
}

/// The boss of the issue, and a feed along the middle of it from `z0` to `z1`.
const BOSS: On = [15.0, 25.0, 0.0, 20.0, 30.0];
fn along(z0: f64, z1: f64) -> [Point3; 2] {
    [Point3::new(20.0, -8.0, z0), Point3::new(20.0, 28.0, z1)]
}

fn mill(kind: ToolKind, corner_r: f64) -> Tool {
    Tool { kind, corner_r, diameter: 12.0, shank_d: 12.0, ..long_mill() }
}

/// A chamfer mill of 90 degrees with a sharp tip: 12 mm over its tip it is 24 mm wide.
fn taper() -> Tool {
    Tool { kind: ToolKind::Taper, corner_r: 0.0, diameter: 24.0, shank_d: 24.0, tip_angle: 90.0, tip_form: TaperTip::Sharp, ..long_mill() }
}

/// A round cutter and a ramp of a flat one prove the air over what they cut.
#[test]
fn a_round_cut_and_a_ramp_of_a_turned_setup_take_the_boss_off() {
    for (what, tool, feed) in [
        ("ball", mill(ToolKind::BallNose, 6.0), along(12.0, 12.0)),
        ("bull", mill(ToolKind::BullNose, 1.0), along(12.0, 12.0)),
        ("ramp", mill(ToolKind::EndMill, 0.0), along(27.0, 12.0)),
    ] {
        assert_eq!(after(&[BOSS], &tool, &[feed], 30.0, (10.0, 29.0)), POSTS, "{what}: the boss is gone");
        assert_eq!(after(&[[15.0, 26.3, 0.0, 20.0, 30.0]], &tool, &[feed], 30.0, (10.0, 29.95)), HELD, "{what}: 0.3 mm of the boss stand");
    }
    // A ramp that starts over the boss leaves a wedge of it.
    assert_eq!(after(&[BOSS], &mill(ToolKind::EndMill, 0.0), &[along(33.0, 12.0)], 30.0, (10.0, 28.5)), HELD, "a ramp from Z33");
}

/// A taper gives no proof. The boss still counts, as before #9398: held, and not wrong.
#[test]
fn a_boss_that_a_taper_cut_still_counts() {
    assert_eq!(after(&[BOSS], &taper(), &[along(10.0, 10.0)], 30.0, (10.0, 29.0)), HELD);
    assert_eq!(after(&[BOSS], &taper(), &[along(10.0, 10.0)], 30.0, (10.0, 30.05)), POSTS, "over it");
}

/// Two passes that ramp down leave a strip of a boss, 0.05 x 3 mm. No column is over the strip,
/// and points miss it: the wide boss beside it uses up the small parts. The ramps start over
/// the boss, beside it, so they give no proof. Without one the later cuts do not count, and
/// the rapid through the strip is held.
#[test]
fn a_strip_between_two_ramps_is_held() {
    for (deg, shift) in SEAMS {
        assert_eq!(over_a_strip((deg, shift), 33.0, 0.05, 29.0), HELD, "{deg} degrees, shifted by {shift}");
        assert_eq!(over_a_strip((deg, shift), 33.0, 0.05, 30.05), POSTS, "{deg} degrees, over the strip");
    }
}

/// Two level passes prove the air over all that they cut. So here it is the strip alone that
/// holds the rapid: with passes that overlap by 0.05 mm it posts.
#[test]
fn a_strip_between_two_level_passes_is_held() {
    for (deg, shift) in SEAMS {
        assert_eq!(over_a_strip((deg, shift), 20.0, 0.05, 29.0), HELD, "{deg} degrees, shifted by {shift}");
        assert_eq!(over_a_strip((deg, shift), 20.0, -0.05, 29.0), POSTS, "{deg} degrees, no strip");
    }
}

/// The turn, and a shift of the job along Y of the model. The rapid between two ramps
/// posted at each of these while the record with the later cuts was asked at points.
const SEAMS: [(f64, f64); 4] = [(30.0, -2.145), (30.0, -1.774), (-47.0, -2.145), (-47.0, -0.661)];

/// Two passes, 24 mm wide, from the height `start` off the boss at X-38 down to Z20 at X38, with
/// `gap` between them. The drill hops along the middle of the gap at `z`.
fn over_a_strip((deg, shift): (f64, f64), start: f64, gap: f64, z: f64) -> (bool, bool) {
    let tool = Tool { diameter: 24.0, shank_d: 24.0, ..mill(ToolKind::EndMill, 0.0) };
    let (first, strip) = (shift - 6.0, shift + 6.0 + gap / 2.0);
    let pass = |y: f64| [Point3::new(-38.0, y, start), Point3::new(38.0, y, 20.0)];
    let on = [[8.0, 33.0, first - 9.0, first + 9.0, 30.0], [10.0, 13.0, strip - 3.67, strip + 6.33, 30.0]];
    after(&on, &tool, &[pass(first), pass(strip + gap / 2.0 + 12.0)], deg, (strip, z))
}
