//! Provenance: synthetic turn-to-mill tape from the native clock.
//! Gate map: covers ui::play_inspect::active, ui::play_inspect::map,
//! ui::work_turn, ui::nc::scene and ui::path_overlay.

use super::*;
use camcraft_app::cl::{Move, Toolpath};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::sim::{Traverse, script};

fn sample() -> Arc<Script> {
    let p = Point3::new;
    let mut a = Toolpath::default();
    let mut b = Toolpath::default();
    a.moves.push(Move::new(MoveKind::Rapid, p(1., 4., 7.), p(1., 4., 4.), None));
    a.moves.push(Move::new(MoveKind::Feed, p(1., 4., 4.), p(1., 4., -2.), Some(120.)));
    b.moves.push(Move::new(MoveKind::Feed, p(5., 0., 3.), p(-5., 0., 1.), Some(200.)).with_arc(Point2::new(0., 0.), true));
    Arc::new(script([("Face", &a), ("Pocket", &b)], &Traverse::default()))
}

const CYAN: [f32; 3] = [0., 0.7, 0.9];

#[test]
fn one_move_reuses_the_same_vertices_until_the_motion_or_display_changes() {
    let sc = sample();
    let cache = Cache::default();
    let read = |script, time, ink, turn, builds| {
        let ((kind, lines), costs) = crate::frame_cost::record(|| cache.get(script, time, turn, |_| ink).unwrap());
        let count: u32 = costs.iter().filter(|c| c.name == "view/active_move.build").map(|c| c.count).sum();
        assert_eq!(count, builds);
        (kind, lines)
    };
    let (kind, start) = read(&sc, 0., CYAN, None, 1);
    assert_eq!(kind, MoveKind::Rapid);
    let same = read(&sc, sc.cum[0] / 2., CYAN, None, 0).1;
    assert!(Arc::ptr_eq(&start, &same));
    assert_eq!(start.len(), 2);
    assert_eq!(start[0][..3], [1., 4., 7.]);
    assert!(start.iter().all(crate::viewport::is_dashed), "a zero red channel still carries a dash");
    assert_eq!(crate::viewport::ink_of(&start[0]), CYAN);
    let (feed, leg) = read(&sc, sc.cum[0], CYAN, None, 1);
    assert_eq!(feed, MoveKind::Feed);
    assert!(leg.iter().all(|v| !crate::viewport::is_dashed(v)));
    let back = read(&sc, 0., CYAN, None, 1).1;
    assert_eq!(start, back);
    let other = [0.5, 0.3, 0.2];
    let recoloured = read(&sc, 0., other, None, 1).1;
    assert_eq!(crate::viewport::ink_of(&recoloured[0]), other);
    assert!(recoloured.iter().all(crate::viewport::is_dashed));
    let view = TurnView { origin: [0.; 3], dir: [0., 0., 1.], angle: std::f64::consts::PI, bits: [1; 8] };
    let rotated = read(&sc, 0., other, Some(view), 1).1;
    assert_eq!(rotated[0][..3], [-1., -4., 7.]);
    assert!(rotated.iter().all(crate::viewport::is_dashed));
    assert_eq!(crate::viewport::ink_of(&rotated[0]), other);
    let mut new_script = Arc::clone(&sc);
    Arc::make_mut(&mut new_script).segs[0].from.x = 8.;
    assert_eq!(read(&new_script, 0., other, Some(view), 1).1[0][0], -8.);
}

#[test]
fn a_lift_follows_each_leg_and_the_helix_keeps_its_midpoint() {
    let sc = sample();
    let cache = Cache::default();
    let link = sc.connectors[0];
    let legs = sc.connector_legs(link).unwrap();
    assert!(legs.len() >= 2);
    let (kind, lines) = cache.get(&sc, sc.cum[link - 1], None, |_| CYAN).unwrap();
    assert_eq!(kind, MoveKind::Rapid);
    assert_eq!(lines.len(), legs.len() * 2);
    assert!(lines.iter().all(crate::viewport::is_dashed));
    let xyz = |p: Point3| [p.x as f32, p.y as f32, p.z as f32];
    for (leg, pair) in legs.iter().zip(lines.as_chunks::<2>().0) {
        assert_eq!(pair[0][..3], xyz(leg.from));
        assert_eq!(pair[1][..3], xyz(leg.to));
    }
    let (kind, arc) = cache.get(&sc, sc.total, None, |_| CYAN).unwrap();
    let half = sc.at(sc.cum[link] + sc.segs[link + 1].pl * 0.5).pos;
    assert_eq!(kind, MoveKind::Feed);
    assert!(arc.len() > 4);
    assert!(arc.iter().all(|v| !crate::viewport::is_dashed(v)));
    assert_eq!(arc[arc.len() / 2][..3], xyz(half));
    assert_eq!(arc.last().unwrap()[..3], [-5., 0., 1.]);
}

#[test]
fn no_stale_leg_or_key_during_a_dwell_in_either_direction() {
    let mut src = sample();
    let sc = Arc::make_mut(&mut src);
    sc.segs[1].dwell = 3.;
    for end in &mut sc.cum[1..] {
        *end += 3.;
    }
    sc.total += 3.;
    let cache = Cache::default();
    let read = |t| cache.get(&src, t, None, |_| CYAN);
    let t = src.cum[1];
    assert_eq!(read(t - 4.).unwrap().0, MoveKind::Feed);
    assert!(read(t - 2.).is_none());
    assert_eq!(read(t).unwrap().0, MoveKind::Rapid);
    assert!(read(t - 2.).is_none());
    assert_eq!(read(t - 4.).unwrap().0, MoveKind::Feed);
    assert!(read(f64::NAN).is_none());
    assert!(read(-1.).is_none());
    assert!(read(src.total + 1.).is_none());
    Arc::make_mut(&mut src).segs[1].to.x = f64::NAN;
    assert!(cache.get(&src, t - 4., None, |_| CYAN).is_none());
}
