//! M5.1 stage G: the kinematic timeline of the replay - the letters a
//! move commands, holds and turns (#5013 one walk).
//! Provenance: our own tests over our own replay timeline.

    use super::*;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    #[test]
    fn a_tilthead_file_turns_the_rotary_slots() {
        // The parts-tree machine: A and B state 5000 deg/min rapid,
        // 2000 normal, through the mirror's rotary speeds block -
        // parsed here in the same static grammar the mirror emits.
        let m = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                {"letter": "A", "type": "rotary", "direction": [1.0, 0.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "B", "type": "rotary", "direction": [0.0, 1.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "U", "type": "rotary"},
            ] } }
        });
        let tr = Traverse::from_machine(&m);
        assert_eq!(tr.rot[0].rapid, Some(5000.0));
        assert_eq!(tr.rot[0].normal, Some(2000.0));
        assert_eq!(tr.rot[1].rapid, Some(5000.0), "B turns too");
        assert_eq!(tr.rot[2], RotRate::default(), "no C on this head");
    }

    #[test]
    fn a_stated_rapid_turns_the_letters_it_commands() {
        // #5013, the unified law: a stated-axis rapid commands letters
        // in the NC exactly as a stated cut does (the post's #3300
        // opening zeros, a stated lean's words), so the replay turns
        // to them, paced by its rapid rotary leg. A rapid stating NO
        // axis commands nothing and holds (`a_no_axis_rapid_holds`,
        // below).
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(30.0, 0.0, 10.0), None)
                .with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()),
        );
        let sc = script([("A", &t)], &tr);
        assert_eq!(sc.segs[0].abc.0, [0.0; 3], "home at the start");
        assert_eq!(sc.segs[0].abc.1, [0.0, 90.0, 0.0], "the block commands B90, as the record writes it");
        // 90 deg at the rapid rate 5000 deg/min is 1.08 s, past the
        // 0.3 s of the linear leg - the turn paces the block.
        assert!((sc.segs[0].secs - 1.08).abs() < 1e-9, "the rapid paced its turn");
        assert!(sc.segs[0].rl > 0.0);
        let q = sc.at(0.15);
        assert!(q.axis[0] > 0.0, "the head is mid-turn during the rapid");
    }

    #[test]
    fn a_no_axis_rapid_holds() {
        // The modal law: a rapid that states no axis writes no words,
        // so the head holds its letters through the air and the seg
        // takes only its linear time.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), Some(600.0)).with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()));
        t.moves.push(Move::new(MoveKind::Rapid, p(1.0, 0.0, 0.0), p(30.0, 0.0, 0.0), None));
        let sc = script([("A", &t)], &tr);
        assert_eq!(sc.segs[1].abc.0, sc.segs[1].abc.1, "the hold");
        assert_eq!(sc.segs[1].abc.1, sc.segs[0].abc.1, "the rapid carried the tilt");
        assert!(sc.segs[1].rl == 0.0, "no rotary leg");
    }

    #[test]
    fn the_head_turns_on_the_move_that_commands_it() {
        // The post's own motion model (fanuc_post's RTCP test): the
        // letters ride the block of the move that changes them, so a
        // coordinated G1 that ends posed 90 deg of B spends its turn
        // leg at the NORMAL rate - 90 deg at 2000 deg/min is 2.7 s,
        // pacing the whole move if the linear legs are quicker.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(
                MoveKind::Feed,
                p(0.0, 0.0, 0.0),
                p(30.0, 0.0, 0.0),
                Some(6000.0),
            )
            .with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()),
        );
        let sc = script([("A", &t)], &tr);
        assert!((sc.segs[0].secs - 2.7).abs() < 1e-9, "the head paced the line");
        // Each family runs its own clock: the XY legs need 0.3 s of
        // the 2.7 s the head takes, so halfway through their leg the
        // table is at x = 15, and from 0.3 s on the position HOLDS at
        // the endpoint while B keeps turning - arrival, then a wait
        // for the slowest axis, exactly as the real axes do.
        let q = sc.at(0.15);
        assert!((q.pos.x - 15.0).abs() < 1e-9, "the linear legs pace themselves");
        assert!(
            (q.axis[0] - (90.0f64 * (0.15 / 2.7)).to_radians().sin()).abs() < 1e-12,
            "the head barely started"
        );
        let f = sc.at(0.5);
        assert!((f.pos.x - 30.0).abs() < 1e-9, "the fast legs hold");
        let g = sc.at(2.7 * 0.5);
        assert!((g.axis[0] - (45.0f64).to_radians().sin()).abs() < 1e-9, "B at 45 mid-turn");
        assert!((g.axis[2] - (45.0f64).to_radians().cos()).abs() < 1e-9);
        let e = sc.at(2.7);
        assert!(
            e.axis[0] > 1.0 - 1e-12 && e.axis[1].abs() < 1e-12 && e.axis[2].abs() < 1e-12,
            "the endpoint pose is the commanded one: {:?}",
            e.axis
        );
    }

    #[test]
    fn prismatic_programs_never_learn_the_head_moved() {
        // Stage G's purity law, the same shape every earlier stage
        // kept: no letters, no turn legs, no frame tilt - the axis
        // reads EXACTLY home through a whole 2.5-D program, and the
        // timelines are what they always were.
        let tr = Traverse {
            rot: [
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(0.0, 0.0, 2.0), None));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(0.0, 0.0, 2.0),
            p(20.0, 0.0, 2.0),
            Some(1000.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(20.0, 0.0, 2.0),
            p(20.0, 10.0, 2.0),
            Some(1000.0),
        ));
        let sc = script([("P", &t)], &tr);
        for k in 0..=20 {
            let f = sc.at(sc.total * k as f64 / 20.0);
            assert_eq!(f.axis, [0.0, 0.0, 1.0], "a prismatic frame tilted at t={k}");
        }
        // The totals are the M1.6 arithmetic, untouched by the
        // rotary rates the same machine states: 8 mm Z rapid at 4000,
        // 20 mm and 10 mm feeds at 1000.
        let want = 60.0 * 8.0 / 4000.0 + 60.0 * 20.0 / 1000.0 + 60.0 * 10.0 / 1000.0;
        assert!((sc.total - want).abs() < 1e-9);
    }

    #[test]
    fn an_unposed_cut_holds_the_letters() {
        // The modal law, unified (#5013): a cut that states no axis
        // writes no words, so the machine KEEPS the held letters and
        // cuts at the pose it stands at - the same hold the post
        // record and the laws read; no turn is invented for it.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(3000.0),
                    rapid: None,
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(
                MoveKind::Feed,
                p(0.0, 0.0, 0.0),
                p(10.0, 0.0, 0.0),
                Some(1000.0),
            )
            .with_axis(crate::cl::angles_to_axis([0.0, 60.0, 0.0]).unwrap()),
        );
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(10.0, 0.0, 0.0),
            p(10.0, 5.0, 0.0),
            None,
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(10.0, 5.0, 0.0),
            p(20.0, 5.0, 0.0),
            Some(1000.0),
        ));
        let sc = script([("P", &t)], &tr);
        // The letters ride an axis round-trip (60 deg -> vector ->
        // letters), so they speak with float accents: tolerance in,
        // exactness out of the comparison.
        let close = |a: [f64; 3], b: [f64; 3]| {
            a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
        };
        assert_eq!(sc.segs[0].abc.0, [0.0; 3], "home at the start of program");
        assert!(close(sc.segs[0].abc.1, [0.0, 60.0, 0.0]));
        // The rapid carries the tilt (post modal: no new word).
        assert!(close(sc.segs[1].abc.0, [0.0, 60.0, 0.0]) && sc.segs[1].abc.0 == sc.segs[1].abc.1);
        // The unposed cut HOLDS: the letters stay the tilt, and the
        // block takes only its linear time (10 mm at 1000 = 0.6 s).
        assert!(close(sc.segs[2].abc.0, [0.0, 60.0, 0.0]));
        assert!(close(sc.segs[2].abc.1, [0.0, 60.0, 0.0]), "the hold");
        assert!((sc.segs[2].secs - 0.6).abs() < 1e-9, "no turn leg was invented");
    }

