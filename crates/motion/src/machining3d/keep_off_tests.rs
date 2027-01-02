//! #8650: the spots that link back to a pass start keep off the installed
//! arcs. Two passes on a level at Z -1: the first starts at the pass start
//! `E`; the second is planned as the chord (0, 0) - (4, 0) and walked on an
//! arc about (2, -1) that bows up to Y 1.236.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Loop, Region};
use crate::geometry::Point3;
use crate::machining2d::{push_segs, Seg};
use crate::machining3d::descent::Ask;
use crate::machining3d::descent_place::along_pass;
use crate::machining3d::level_ctx::LevelCtx;
use crate::machining3d::{Entry3D, Pocket3DParams};

const E: Point2 = Point2 { x: 2.3, y: 5.0 };

fn params() -> Pocket3DParams {
    let p = Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 6.0,
        stepover: 2.4,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -1.0,
        stepdown: 1.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: crate::machining2d::PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        links: crate::links::Links::ROUGH3D,
    };
    p.validate().expect("valid params");
    p
}

/// The arc that the second pass is walked on, posted on plane `z`.
fn bow(z: f64) -> Vec<Move> {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, z));
    push_segs(&mut b, &[Seg::Arc { center: Point2::new(2.0, -1.0), ccw: false, to: Point2::new(4.0, 0.0) }], z, 1000.0);
    let moves = b.finish().moves;
    assert!(matches!(moves.as_slice(), [m] if m.kind == MoveKind::Feed && m.arc.is_some()), "one arc: {moves:?}");
    moves
}

/// The spots along a first pass from [`E`] straight down to (2.3, 0.3),
/// over the bow, where a dive could land and link back to `E`.
fn spots() -> Vec<Point2> {
    let p = params();
    let s = 20.0;
    let sq = Loop::new(vec![Point2::new(-s, -s), Point2::new(s, -s), Point2::new(s, s), Point2::new(-s, s)]).expect("loop");
    let cen = Region::new(vec![sq]).expect("region");
    let pass = vec![E, Point2::new(2.3, 0.3)];
    let passes = vec![pass.clone(), vec![Point2::new(0.0, 0.0), Point2::new(4.0, 0.0)]];
    let lvl = LevelCtx {
        cen: &cen,
        passes: &passes,
        z: -1.0,
        hop_z: 2.0,
        p: &p,
        field: None,
        rest: None,
        rest_whole: false,
        now: None,
        tz: 2.0,
        kept: false,
        settle: std::cell::Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: std::cell::Cell::new(1.0),
    };
    let a = Ask { arm: Entry3D::Plunge, transition: false, rest: false, entry: E, first_pass: &pass, prev_z: 0.0, prev_cut: Some(0.0), air: false, restart: false };
    along_pass(&lvl, &a)
}

/// Under the arc, over its chord.
fn under(q: &Point2) -> bool {
    q.y > 0.0 && q.y < -1.0 + (5.0 - (q.x - 2.0).powi(2)).sqrt()
}

#[test]
fn no_dive_spot_links_back_across_an_installed_arc() {
    let free = spots();
    assert!(free.iter().any(under), "against its points the spots under the bow are proved");
    let _arcs = Scope::install(bow(-1.0));
    let kept = spots();
    let want: Vec<Point2> = free.into_iter().filter(|q| !under(q)).collect();
    assert!(!kept.is_empty() && kept == want, "off the arc only the spots under the bow go: {kept:?}");
}

#[test]
fn an_arc_on_another_plane_moves_no_spot() {
    let free = spots();
    let _arcs = Scope::install(bow(-2.0));
    assert_eq!(spots(), free);
}

#[test]
fn a_scope_ends_with_its_drop_and_gives_the_outer_one_back() {
    let (d, e) = (Point2::new(2.3, 0.5), E);
    assert!(clears(d, e, -1.0), "no scope asks nothing");
    let outer = Scope::install(bow(-1.0));
    assert!(!clears(d, e, -1.0));
    {
        let _inner = Scope::install(Vec::new());
        assert!(clears(d, e, -1.0));
    }
    assert!(!clears(d, e, -1.0), "the outer arcs are back");
    assert!(std::thread::spawn(move || clears(d, e, -1.0)).join().expect("thread"), "another thread has none");
    drop(outer);
    assert!(clears(d, e, -1.0));
}

#[test]
fn a_panic_under_a_scope_leaves_no_arcs_behind() {
    let (d, e) = (Point2::new(2.3, 0.5), E);
    let unwound = std::panic::catch_unwind(|| {
        let _arcs = Scope::install(bow(-1.0));
        assert!(!clears(d, e, -1.0));
        panic!("a generator panics");
    });
    assert!(unwound.is_err() && clears(d, e, -1.0));
}
