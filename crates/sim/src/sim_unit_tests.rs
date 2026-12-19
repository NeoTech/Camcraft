//! Unit tests of the replay in `sim.rs`, moved out of that file (#5013).
//! Provenance: our own tests over our own replay.

    use super::*;
    use crate::cl::{Cycle, CycleKind};
    use crate::geo2d::Point2;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn near(a: Point3, b: Point3, tol: f64) -> bool {
        (a.x - b.x).abs() < tol && (a.y - b.y).abs() < tol && (a.z - b.z).abs() < tol
    }

    #[test]
    fn rapid_secs_take_the_slowest_axis() {
        let tr = Traverse {
            xy: 6000.0,
            z: 4000.0,
            ..Default::default()
        };
        // 60 mm XY arrives at 0.6 s; the 10 mm Z leg at 0.15 s - the
        // move is over at 0.6.
        assert!((tr.rapid_secs(delta(p(0.0, 0.0, 0.0), p(60.0, 0.0, -10.0))) - 0.6).abs() < 1e-9);
        // A pure-Z move is paced by Z alone.
        assert!((tr.rapid_secs(delta(p(0.0, 0.0, 0.0), p(0.0, 0.0, 40.0))) - 0.6).abs() < 1e-9);
        assert_eq!(tr.rapid_secs(delta(p(5.0, 5.0, 5.0), p(5.0, 5.0, 5.0))), 0.0);
    }

    #[test]
    fn feed_time_is_distance_over_feed() {
        let tr = Traverse::default();
        let m = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(30.0, 0.0, 0.0), Some(500.0));
        let (pl, rl) = move_legs(&m, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 3.6).abs() < 1e-9); // 30 mm at 500 mm/min
        // A feed move that lost its feed word falls back to G0 pace.
        let lost = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(60.0, 0.0, 0.0), None);
        let (pl, rl) = move_legs(&lost, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 0.6).abs() < 1e-9);
    }

    #[test]
    fn script_runs_a_path_end_to_end() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(10.0, 0.0, 10.0), None));
        t.moves.push(Move::new(
            MoveKind::Plunge,
            p(10.0, 0.0, 10.0),
            p(10.0, 0.0, 0.0),
            Some(100.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(10.0, 0.0, 0.0),
            p(20.0, 0.0, 0.0),
            Some(600.0),
        ));
        let sc = script([("C1", &t)], &tr);
        assert_eq!(sc.ops.len(), 1);
        assert_eq!(sc.segs.len(), 3);
        assert!(near(sc.at(0.0).pos, p(0.0, 0.0, 10.0), 1e-12));
        assert_eq!(sc.at(0.0).op, Some(0));
        assert!(!sc.at(0.0).done);
        // Mid-plunge is halfway down, and says its feed.
        let plunge = sc.segs[1].secs; // 60 s·mm/100 mm = 6.0
        assert!((plunge - 6.0).abs() < 1e-9);
        let f = sc.at(sc.cum[0] + plunge / 2.0);
        assert!((f.pos.z - 5.0).abs() < 1e-9);
        assert!(matches!(f.readout, Readout::Feed(v) if (v - 100.0).abs() < 1e-9));
        // The whole thing, then past the end.
        let e = sc.at(sc.total + 1.0);
        assert!(near(e.pos, p(20.0, 0.0, 0.0), 1e-9));
        assert!(e.done);
        assert_eq!(e.readout, Readout::Idle);
    }

    #[test]
    fn windows_never_overlap_and_boundaries_are_continuous() {
        // The cum[i] contract at(): at a boundary t == cum[i], the
        // next segment's from wins - and chaining makes that equal
        // the previous segment's to.
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 5.0), p(30.0, 0.0, 5.0), None));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(30.0, 0.0, 5.0),
            p(30.0, 40.0, 5.0),
            Some(1000.0),
        ));
        let sc = script([("A", &t)], &tr);
        let b = sc.at(sc.cum[0] - 1e-12);
        let c = sc.at(sc.cum[0]);
        assert!(near(b.pos, c.pos, 1e-6), "the boundary stands in one place");
        assert!(matches!(c.readout, Readout::Feed(_)), "after the boundary it cuts");
    }

    #[test]
    fn connector_rapids_join_operations() {
        let tr = Traverse::default();
        let mut a = Toolpath::default();
        a.moves.push(Move::new(
            MoveKind::Feed,
            p(0.0, 0.0, 0.0),
            p(10.0, 0.0, 0.0),
            Some(1000.0),
        ));
        let mut b = Toolpath::default();
        b.moves.push(Move::new(
            MoveKind::Feed,
            p(50.0, 0.0, 0.0),
            p(60.0, 0.0, 0.0),
            Some(1000.0),
        ));
        let sc = script([("A", &a), ("B", &b)], &tr);
        assert_eq!(sc.segs.len(), 3); // move, connector, move
        assert_eq!(sc.segs[1].op, 1); // connector arrives for B
        assert_eq!(sc.segs[1].feed, None);
        assert!((sc.segs[1].secs - 0.4).abs() < 1e-9); // 40 mm XY at 6000
        assert_eq!(sc.at(0.0).op, Some(0));
        assert_eq!(sc.at(sc.total - 1e-9).op, Some(1));
    }

    #[test]
    fn dwell_sits_after_the_move_that_reaches_bottom() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(0.0, 0.0, 10.0), None));
        t.moves.push(Move::new(
            MoveKind::Plunge,
            p(0.0, 0.0, 10.0),
            p(0.0, 0.0, -5.0),
            Some(100.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(0.0, 0.0, -5.0),
            p(0.0, 0.0, 10.0),
            None,
        ));
        t.cycles.push(Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(0.0, 0.0),
            r_z: 10.0,
            bottom_z: -5.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 1.0,
            first_move: 0,
        });
        let sc = script([("D1", &t)], &tr);
        assert!((sc.segs[1].dwell - 1.0).abs() < 1e-12);
        // The dwell window belongs to the plunge's end: at its middle
        // the tool stands at the bottom and the readout says DWELL.
        let mid = sc.cum[1] - sc.segs[1].dwell / 2.0;
        let f = sc.at(mid);
        assert!(near(f.pos, p(0.0, 0.0, -5.0), 1e-12));
        assert!(matches!(f.readout, Readout::Dwell(v) if (v - 1.0).abs() < 1e-12));
        // And it shifted the retract's whole window later.
        assert!(sc.cum[2] > sc.cum[1]);
    }

    #[test]
    fn arc_positions_are_exact_on_the_circle() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        // Quarter ccw arc, r = 10 about the origin, from +X to +Y.
        let m = Move::new(
            MoveKind::Feed,
            p(10.0, 0.0, 0.0),
            p(0.0, 10.0, 0.0),
            Some(100.0 * 10.0 * PI / 2.0), // arc length × 100: secs = 0.6
        )
        .with_arc(Point2::new(0.0, 0.0), true);
        let (pl, rl) = move_legs(&m, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 0.6).abs() < 1e-9);
        t.moves.push(m);
        let sc = script([("A", &t)], &tr);
        let a = sc.at(0.0);
        let m2 = sc.at(0.3);
        let b = sc.at(0.6);
        assert!(near(a.pos, p(10.0, 0.0, 0.0), 1e-9));
        assert!(
            near(m2.pos, p(10.0 / 2f64.sqrt(), 10.0 / 2f64.sqrt(), 0.0), 1e-9),
            "the halfway point is 45 degrees, not a chord midpoint"
        );
        assert!(near(b.pos, p(0.0, 10.0, 0.0), 1e-9));
        // The circle: every sample keeps its radius.
        for k in 0..=10 {
            let r = sc.at(0.6 * k as f64 / 10.0);
            let rr = (r.pos.x * r.pos.x + r.pos.y * r.pos.y).sqrt();
            assert!((rr - 10.0).abs() < 1e-9);
        }
    }

    #[test]
    fn thread_dip_playback_interpolates_radius_at_interior_points() {
        for ccw in [false, true] {
            let from = p(5.6, 0.0, 20.0);
            let to = p(-5.9, 0.0, 19.0);
            let arc = Some(ArcMove::xy(Point2::new(0.0, 0.0), ccw));
            for f in [0.25, 0.5, 0.75] {
                let q = point_along(from, to, arc, f);
                let radius = 5.6 + 0.3 * f;
                let angle = if ccw { PI * f } else { -PI * f };
                assert!(near(q, p(radius * angle.cos(), radius * angle.sin(), 20.0 - f), 1e-10),
                    "playback must agree with the posted linear radius ramp at {f}: {q:?}");
            }
            assert!(near(point_along(from, to, arc, 0.5),
                p(0.0, if ccw { 5.75 } else { -5.75 }, 19.5), 1e-10));
        }
    }

    #[test]
    fn empty_and_pathological_input_stay_calm() {
        let tr = Traverse::default();
        let s = script([], &tr);
        assert_eq!(s.total, 0.0);
        assert_eq!(s.at(1.0).readout, Readout::Idle);
        assert!(s.at(1.0).done);
        let empty = Toolpath::default();
        assert!(script([("E", &empty)], &tr).segs.is_empty());
        // Non-finite moves stand in as no motion: the position never
        // goes NaN, no time passes, nothing panics.
        let mut bad = Toolpath::default();
        bad.moves.push(Move::new(
            MoveKind::Rapid,
            p(1.0, 2.0, 3.0),
            p(f64::NAN, 0.0, 0.0),
            None,
        ));
        bad.moves.push(Move::new(
            MoveKind::Feed,
            p(f64::NAN, 0.0, 0.0),
            p(1.0, 2.0, 3.0),
            Some(100.0),
        ));
        let sc = script([("X", &bad)], &tr);
        assert_eq!(sc.segs.len(), 2); // alignment kept: one seg per move
        assert_eq!(sc.segs[0].secs, 0.0);
        assert_eq!(sc.total, 0.0);
        let f = sc.at(1e9);
        assert!(near(f.pos, p(1.0, 2.0, 3.0), 1e-12));
        assert!(f.done);
        // A path starting nowhere finite is left out entirely, loudly.
        let mut rot = Toolpath::default();
        rot.moves.push(Move::new(
            MoveKind::Feed,
            p(f64::NAN, 0.0, 0.0),
            p(1.0, 1.0, 0.0),
            Some(100.0),
        ));
        let sc = script([("R", &rot)], &tr);
        assert!(sc.is_empty());
        assert_eq!(sc.at(0.0).readout, Readout::Idle);
    }

    #[test]
    fn traverse_reads_the_machine_file() {
        let m: Value =
            serde_json::from_str(include_str!("../../../assets/machines/3axis-vmc.mch")).unwrap();
        let tr = Traverse::from_machine(&m);
        assert_eq!(
            tr,
            Traverse {
                xy: 6000.0,
                z: 4000.0,
                rot: [RotRate::default(); 3],
                ..Default::default()
            }
        );
        assert_eq!(Traverse::from_machine(&Value::Null), Traverse::default());
    }

    #[test]
    fn from_machine_reads_the_mirror_keys() {
        // #5013: the app feeds `from_machine` the machine's own mirror
        // (`posting::machine_value`), whose `travel` is an array
        // `[lo, hi]` and whose `signConvention` sits on each rotary -
        // the shapes the mirror emits (`machine_rotary.rs`), not the
        // raw file's object and pointer forms.
        let m = serde_json::json!({
            "signConvention": "table_rh",
            "kinematics": { "static": { "axes": [], "rotaries": [
                { "letter": "A", "travel": [-90.0, 90.0], "signConvention": "tool_rh" },
                { "letter": "B", "travel": [-30.0, 120.0] }
            ] } }
        });
        let tr = Traverse::from_machine(&m);
        assert_eq!(
            tr.rotary_travel,
            crate::cl::RotaryTravel {
                a: Some((-90.0, 90.0)),
                b: Some((-120.0, 30.0)),
            },
            "the array travel reads; the rotary's own word wins, the machine's flips B"
        );
        // The legacy camel word and the object travel still read.
        let m = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                { "letter": "A", "travel": { "min": -45.0, "max": 60.0 } }
            ] } },
            "signConvention": "TableRh"
        });
        let tr = Traverse::from_machine(&m);
        assert_eq!(tr.rotary_travel, crate::cl::RotaryTravel { a: Some((-60.0, 45.0)), b: None });
    }
