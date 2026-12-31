//! Provenance: native fixture motion with a helical half-circle and a
//! lifted tool change. Check the tape, never a rendered screen.
//! Gate map: covers ui::play_inspect::map, ui::egui_app::display_menu::playback::motion.

use super::*;
use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::geo2d::Point2;
use camcraft_app::sim::{Traverse, script};

fn paths() -> Arc<Script> {
    let p = Point3::new;
    let mut a = Toolpath::default();
    let mut b = Toolpath::default();
    a.moves.push(Move::new(MoveKind::Rapid, p(0., 4., 7.), p(0., 4., 4.), None));
    a.moves.push(Move::new(MoveKind::Feed, p(0., 4., 4.), p(0., 4., 0.), Some(120.)));
    b.moves.push(Move::new(MoveKind::Feed, p(5., 0., 3.), p(-5., 0., 1.), Some(200.)).with_arc(Point2::new(0., 0.), true));
    Arc::new(script([("Turn", &a), ("Pocket", &b)], &Traverse::default()))
}

#[test]
fn projection_preserves_program_axes_and_move_boundaries() {
    let sc = paths();
    let p = Point3::new(5., -4., 7.);
    assert_eq!(Plane::Xz.project(p), [7., 5.]);
    assert_eq!(Plane::Yz.project(p), [7., -4.]);
    assert_eq!(Plane::Xy.project(p), [5., -4.]);
    assert_eq!(index(&sc, 0.), Some(0));
    assert_eq!(index(&sc, sc.cum[0]), Some(1));
    assert_eq!(index(&sc, sc.total), Some(sc.segs.len() - 1));
    assert_eq!(index(&sc, f64::NAN), None);
    assert_eq!(index(&sc, -1.), None);
    assert_eq!(index(&Script::default(), 0.), None);
}

#[test]
fn a_curve_and_a_connector_keep_their_bends_and_each_has_one_start() {
    let sc = paths();
    let &link = sc.connectors.first().expect("a tool change");
    let connector = sc.connector_legs(link).expect("legs");
    assert!(connector.len() >= 2);
    let mut cache = Cache::default();
    let first = cache.get(&sc, 0).unwrap();
    assert_eq!(first.auto, Plane::Yz);
    let kept = first.lines.as_ptr();
    assert_eq!(cache.get(&sc, 1).unwrap().lines.as_ptr(), kept);
    let trace = cache.get(&sc, link).unwrap();
    let legs = trace.lines.iter().filter(|l| l.index == link).collect::<Vec<_>>();
    assert_eq!(legs.len(), connector.len());
    assert_eq!(legs.iter().filter(|l| l.start.is_some()).count(), 1);
    for (l, c) in legs.iter().zip(connector) {
        assert_eq!(l.to, c.to);
    }
    let last = sc.segs.len() - 1;
    let trace = cache.get(&sc, last).unwrap();
    assert_eq!(trace.auto, Plane::Xy);
    assert!(trace.curved && !trace.partial);
    let arc = trace.lines.iter().filter(|l| l.index == last).collect::<Vec<_>>();
    assert_eq!(arc.len(), ARC_STEPS);
    assert_eq!(arc.iter().filter(|l| l.start.is_some()).count(), 1);
    let p = arc[ARC_STEPS / 2 - 1].to;
    assert!(p.x.abs() < 1e-6 && (p.y - 5.).abs() < 1e-6 && (p.z - 2.).abs() < 1e-6);
    let mut other = (*sc).clone();
    other.segs[last].to.z = 17.;
    let second = Arc::new(other);
    assert_eq!(cache.get(&second, last).unwrap().lines.last().unwrap().to.z, 17.);
}

#[test]
fn long_operations_keep_the_active_move_and_invalid_points_never_draw() {
    let mut tape = Toolpath::default();
    for k in 0..PAGE + 72 {
        let x = k as f64;
        tape.moves.push(Move::new(MoveKind::Feed, Point3::new(x, 0., 0.), Point3::new(x + 1., 0., 0.), Some(500.)));
    }
    let sc = Arc::new(script([("Long", &tape)], &Traverse::default()));
    let mut cache = Cache::default();
    for n in [0, PAGE + 71, 0, PAGE / 2] {
        let trace = cache.get(&sc, n).unwrap();
        assert!(trace.partial);
        assert_eq!(trace.auto, Plane::Xz, "varying X alone does not imply an end view");
        assert_eq!(trace.lines.len(), PAGE);
        assert!(trace.lines.iter().any(|l| l.index == n));
    }
    let mut bad = (*sc).clone();
    bad.segs[2].from.z = f64::INFINITY;
    assert!(cache.get(&Arc::new(bad), 2).is_none());
}

#[test]
fn a_vertical_only_page_keeps_the_plane_of_the_full_contour() {
    let mut tape = Toolpath::default();
    let mut from = Point3::new(0., 0., 0.);
    for i in 0..PAGE * 2 {
        let to = Point3::new((i + 1).min(PAGE) as f64 * 0.1, 0., (i + 1) as f64 * 0.01);
        tape.moves.push(Move::new(MoveKind::Feed, from, to, Some(120.)));
        from = to;
    }
    let sc = Arc::new(script([("Contour", &tape)], &Traverse::default()));
    let mut cache = Cache::default();
    for index in [0, sc.segs.len() - 1, 0] {
        let frame = cache.get(&sc, index).unwrap();
        assert!(frame.partial);
        assert_eq!(frame.auto, Plane::Xz);
    }
}

#[test]
fn map_clock_resolves_each_transfer_leg_and_every_arc_chord() {
    let sc = paths();
    let link = sc.connectors[0];
    let mut cache = Cache::default();
    let trace = cache.get(&sc, link).unwrap();
    let legs = sc.connector_legs(link).unwrap();
    assert!(trace.has_connections);
    let mut n = 0;
    let mut elapsed = sc.cum[link - 1];
    for side in trace.lines.iter().filter(|l| l.connection) {
        let leg = &legs[n];
        assert_eq!(side.index, link);
        assert!((side.t0 - elapsed).abs() < 1e-12);
        elapsed += leg.secs;
        assert!((side.t1 - elapsed).abs() < 1e-12);
        let mid = sc.at(side.t0.midpoint(side.t1)).pos;
        assert!((mid.z - leg.from.z.midpoint(leg.to.z)).abs() < 1e-9);
        assert!((mid.y - leg.from.y.midpoint(leg.to.y)).abs() < 1e-9);
        assert_eq!(side.last, n + 1 == legs.len());
        n += 1;
    }
    assert_eq!(n, legs.len());
    let last = sc.segs.len() - 1;
    let trace = cache.get(&sc, last).unwrap();
    let arc: Vec<_> = trace.lines.iter().filter(|s| s.index == last).collect();
    assert_eq!(arc.len(), ARC_STEPS);
    assert!(arc[0].start.is_some() && arc.last().unwrap().last);
    for (i, side) in arc.iter().enumerate() {
        assert_eq!(side.last, i + 1 == ARC_STEPS);
        let u = (i as f64 + 0.5) / ARC_STEPS as f64;
        let p = sc.at(side.t0.midpoint(side.t1)).pos;
        assert!((p.x - 5. * (std::f64::consts::PI * u).cos()).abs() < 1e-9);
        assert!((p.z - (3. - 2. * u)).abs() < 1e-9);
    }
}

#[test]
fn only_translational_time_belongs_to_the_map() {
    let mut sc = (*paths()).clone();
    sc.segs.truncate(2);
    sc.cum.truncate(2);
    sc.connectors.clear();
    sc.connector_paths.clear();
    let s = &mut sc.segs[1];
    let arrival = sc.cum[0] + s.pl;
    s.dwell = 5.;
    s.rl = s.pl + 3.;
    s.secs = s.rl;
    sc.total = sc.cum[0] + s.secs + s.dwell;
    sc.cum[1] = sc.total;
    let mut lines = Vec::new();
    append_move(&sc, 1, &mut lines).unwrap();
    assert_eq!(lines.len(), 1);
    let l = lines[0];
    assert_eq!(l.t1, arrival);
    let t = l.t0.midpoint(l.t1);
    assert!((sc.at(t).pos.z - 2.).abs() < 1e-9);
    for clock in [arrival, arrival + 2., arrival + 6.] {
        assert!(l.shown(Layers { scope: Scope::Ahead, ..Layers::default() }, None, clock, sc.at(clock).pos).is_none());
    }
    sc.segs[1].pl = 0.;
    lines.clear();
    append_move(&sc, 1, &mut lines).unwrap();
    assert!(lines.is_empty());
    sc.segs[1].pl = f64::NAN;
    assert_eq!(append_move(&sc, 1, &mut lines), None);
}

#[test]
fn only_the_visible_piece_of_a_move_is_pickable() {
    let sc = paths();
    let mut cache = Cache::default();
    let trace = cache.get(&sc, 0).unwrap();
    let feed = trace.lines.iter().find(|l| !l.rapid).unwrap();
    let now = feed.t0.midpoint(feed.t1);
    let tip = sc.at(now).pos;
    let mask = |scope| Layers { scope, ..Layers::default() };
    let old = feed.shown(mask(Scope::Past), Some(feed.index), now, tip).unwrap();
    let next = feed.shown(mask(Scope::Ahead), Some(feed.index), now, tip).unwrap();
    assert_eq!((old.to, old.t1), (tip, now));
    assert_eq!((next.from, next.t0), (tip, now));
    assert!(old.start.is_some() && !old.last && next.start.is_none() && next.last);
    assert!(feed.shown(mask(Scope::Active), None, now, tip).is_none());
    assert!(feed.shown(mask(Scope::Active), Some(feed.index), now, tip).is_some());
    let rapid = trace.lines.iter().find(|l| l.rapid).unwrap();
    let links = Layers { feeds: false, rapids: false, ..Layers::default() };
    assert!(feed.shown(links, None, now, tip).is_none());
    assert!(rapid.shown(links, None, now, tip).is_none());
    let transfer = cache.get(&sc, sc.connectors[0]).unwrap().lines.iter().find(|l| l.connection).unwrap();
    assert!(transfer.shown(links, None, now, tip).is_some());
    assert!(transfer.shown(Layers { connections: false, ..Layers::default() }, None, now, tip).is_none());
}
