//! #5013: the replay's letter branch through the poles, the leg windows
//! and the work line of the kinematic timeline.
//! Provenance: our own tests over our own replay timeline and `cl::pose`.

    use super::*;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    #[test]
    fn posed_replay_takes_the_near_branch_through_the_poles() {
        // #5013. Two posed moves either side of a pole: the tool turns
        // end over end, and the canonical B of the second move is the
        // mirror of the first. The controller keeps B modal and sweeps
        // A; a fresh canonical reading would sweep B the other way and
        // drive the replayed tool through the Z column.
        let tr = Traverse {
            rot: [
                RotRate {
                    normal: Some(1000.0),
                    rapid: None,
                },
                RotRate {
                    normal: Some(1000.0),
                    rapid: None,
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let axis1 = crate::cl::normalize_axis([0.001, 1.0, 0.0]);
        let axis2 = crate::cl::normalize_axis([-0.001, -1.0, 0.0]);
        let (Some(axis1), Some(axis2)) = (axis1, axis2) else {
            panic!("the test axes must state a direction");
        };
        let (canonical1, canonical2) = (
            crate::cl::axis_to_angles(axis1),
            crate::cl::axis_to_angles(axis2),
        );
        assert!(
            (canonical1[1] - canonical2[1]).abs() > 170.0,
            "the two canonical B readings must be opposite branches"
        );
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), Some(1000.0))
                .with_axis(axis1),
        );
        t.moves.push(
            Move::new(MoveKind::Feed, p(10.0, 0.0, 0.0), p(20.0, 0.0, 0.0), Some(1000.0))
                .with_axis(axis2),
        );
        let sc = script([("R", &t)], &tr);
        // The first frame is canonical, exactly as before this fix.
        assert!((sc.segs[0].abc.1[0] - canonical1[0]).abs() < 1e-12);
        assert!((sc.segs[0].abc.1[1] - canonical1[1]).abs() < 1e-12);
        // The second ends on the branch the first held: B stays modal.
        assert!(
            (sc.segs[1].abc.1[1] - sc.segs[0].abc.1[1]).abs() < 1e-9,
            "the replay changed B branch: {:?} -> {:?}",
            sc.segs[0].abc.1,
            sc.segs[1].abc.1
        );
        // Rebuild the SAME commanded axis from the non-canonical letters.
        let rebuilt = crate::cl::angles_to_axis(sc.segs[1].abc.1);
        assert!(rebuilt.is_some_and(|v| v[0] * axis2[0] + v[1] * axis2[1] + v[2] * axis2[2] > 1.0 - 1e-9));
        // Every replayed frame of the second move stays off the Z
        // column. The branch-flipped lerp would put it at Z at midway.
        let start = sc.cum[0];
        for k in 1..20 {
            let q = sc.at(start + sc.segs[1].secs * k as f64 / 20.0);
            assert!(
                q.axis[2].abs() < 0.05,
                "the replay swung through Z at sample {k}: {:?}",
                q.axis
            );
        }
    }

    #[test]
    fn first_posed_frame_keeps_the_canonical_letters() {
        // The first reconstruction has no previous branch to follow,
        // so it reads the canonical pair and nothing else (the goldens
        // and the home-at-the-start law depend on it).
        let tr = Traverse::default();
        let axis = crate::cl::normalize_axis([0.001, 1.0, 0.0]);
        let Some(axis) = axis else {
            panic!("the test axis must state a direction");
        };
        let canonical = crate::cl::axis_to_angles(axis);
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), Some(600.0)).with_axis(axis),
        );
        let sc = script([("F", &t)], &tr);
        assert_eq!(sc.segs[0].abc.0, [0.0; 3], "home at the start of the program");
        for (k, (read, want)) in sc.segs[0].abc.1.iter().zip(canonical).enumerate() {
            assert!(
                (read - want).abs() < 1e-12,
                "frame {k} left the canonical reading"
            );
        }
        assert_eq!(
            sc.at(sc.total).axis,
            crate::cl::angles_to_axis(canonical).unwrap(),
            "the move still ends on the commanded pose"
        );
    }

    #[test]
    fn the_first_posed_move_keeps_canonical_when_the_other_branch_is_nearer_home() {
        // #5013 review finding 2, the guard pinned. With no branch in
        // play yet, the canonical pair is read even where the OTHER
        // branch is the nearer turn from home: canonical A80 B170 sits
        // 250 letter-degrees out, its pair A100 B-10 only 110. The
        // first reading stays canonical, so the home-at-the-start
        // goldens never move.
        let tr = Traverse::default();
        let axis = crate::cl::angles_to_axis([80.0, 170.0, 0.0]).expect("the letters state a direction");
        let canonical = crate::cl::axis_to_angles(axis);
        assert!(
            (canonical[0] - 80.0).abs() < 1e-9 && (canonical[1] - 170.0).abs() < 1e-9,
            "the test axis reads canonical A80 B170: {canonical:?}"
        );
        let pair = crate::cl::nearest_letters(canonical, Some([0.0; 3]));
        assert!(
            (pair[0] - 100.0).abs() < 1e-9 && (pair[1] - (-10.0)).abs() < 1e-9,
            "the other branch IS the nearer turn from home: {pair:?}"
        );
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), Some(600.0)).with_axis(axis),
        );
        let sc = script([("F", &t)], &tr);
        for (k, (read, want)) in sc.segs[0].abc.1.iter().zip(canonical).enumerate() {
            assert!(
                (read - want).abs() < 1e-9,
                "the first posed move left the canonical reading at letter {k}: {read} != {want}"
            );
        }
    }

    #[test]
    fn a_stated_rapid_resolves_the_branch_the_record_commands() {
        // #5013 rework, the reviewer's path, ONE walk: an upright
        // rapid that states the Z column (the opening zeros #3300
        // commands there), a zero-travel rapid that states a lean
        // whose other branch is the nearer turn from home, then a
        // feed with the same axis. The replay's letters are the
        // record's letters, move for move: the opening zeros command
        // home, the stated rapid commands the branch nearest the
        // letters the machine holds, and the feed holds them.
        let tr = Traverse::default();
        let lean = crate::cl::angles_to_axis([80.0, 170.0, 0.0]).expect("the letters state a direction");
        let canonical = crate::cl::axis_to_angles(lean);
        assert!(
            (canonical[0] - 80.0).abs() < 1e-9 && (canonical[1] - 170.0).abs() < 1e-9,
            "the test axis reads canonical A80 B170: {canonical:?}"
        );
        let near = crate::cl::nearest_letters(canonical, Some([0.0; 3]));
        assert!(
            (near[0] - 100.0).abs() < 1e-9 && (near[1] - (-10.0)).abs() < 1e-9,
            "the other branch IS the nearer turn from home: {near:?}"
        );
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 50.0), p(0.0, 0.0, 20.0), None)
                .with_axis([0.0, 0.0, 1.0]),
        );
        t.moves.push(
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 20.0), p(0.0, 0.0, 20.0), None).with_axis(lean),
        );
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 20.0), p(10.0, 0.0, 20.0), Some(1000.0))
                .with_axis(lean),
        );
        let sc = script([("R", &t)], &tr);
        // The opening zeros: home commanded, no turn yet.
        assert_eq!(sc.segs[0].abc, ([0.0; 3], [0.0; 3]), "the upright rapid commands home: {:?}", sc.segs[0].abc);
        // The stated lean rapid commands the branch nearest the held
        // letters - the record writes the same branch on that block.
        for (k, (read, want)) in sc.segs[1].abc.1.iter().zip(near).enumerate() {
            assert!(
                (read - want).abs() < 1e-9,
                "the stated rapid's turn ended at letter {k}: {read} != {want}"
            );
        }
        // The feed holds them: the record and the replay agree.
        for (k, (read, want)) in sc.segs[2].abc.1.iter().zip(near).enumerate() {
            assert!(
                (read - want).abs() < 1e-9,
                "the feed left the commanded branch at letter {k}: {read} != {want}"
            );
        }
        assert_eq!(sc.segs[2].abc.0, sc.segs[2].abc.1, "the feed turned nothing");
    }

    #[test]
    fn leg_windows_meet_at_the_boundary_letters() {
        // Continuity, frame by frame: the pose at the last breath of
        // one seg is the pose at the first of the next, across turns,
        // holds, and resets - the chain a real controller walks.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(2000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(5.0, 0.0, 0.0), Some(500.0))
                .with_axis(crate::cl::angles_to_axis([30.0, 30.0, 0.0]).unwrap()),
        );
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(5.0, 0.0, 0.0),
            p(5.0, 0.0, 8.0),
            None,
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(5.0, 0.0, 8.0),
            p(9.0, 0.0, 8.0),
            Some(500.0),
        ));
        let sc = script([("C", &t)], &tr);
        for i in 0..sc.segs.len() - 1 {
            let a = sc.at(sc.cum[i] - 1e-9);
            let b = sc.at(sc.cum[i]);
            let d = (a.axis[0] * b.axis[0]
                + a.axis[1] * b.axis[1]
                + a.axis[2] * b.axis[2])
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!(d < 0.01, "the head jumped {d} deg across the seg boundary {i}");
        }
        // And every frame states a UNIT vector - the contract pose.rs
        // demands of any axis the stream carries.
        for k in 0..=40 {
            let f = sc.at(sc.total * k as f64 / 40.0);
            let len = f.axis[0] * f.axis[0] + f.axis[1] * f.axis[1] + f.axis[2] * f.axis[2];
            assert!((len - 1.0).abs() < 1e-12, "a non-unit axis at t={k}");
        }
    }

    /// The hand-built segs for the work-line test below: straight
    /// prismatic moves with the stated letters, rotary leg and work
    /// line (the builder writes the same shape).
    fn wseg(op: usize, secs: f64, dwell: f64, abc: ([f64; 3], [f64; 3]), rl: f64, work: Option<WorkTurn>) -> Seg {
        Seg {
            from: p(10.0 * op as f64, 0.0, 10.0),
            to: p(10.0 * (op + 1) as f64, 0.0, 10.0),
            arc: None,
            secs,
            dwell,
            feed: Some(600.0),
            op,
            abc,
            pl: secs,
            rl,
            rot: None,
            work,
        }
    }

    #[test]
    fn script_at_rides_the_work_line_and_none_outside_it() {
        use crate::machine_view::frame_turn;
        // The seeded rotary axis line: an A rotary through the WCS
        // origin - the value shell::sim_script feeds the builder.
        let a_line = WorkTurn { origin: [0.0, 0.0, 0.0], dir: [1.0, 0.0, 0.0] };
        let mut sc = Script {
            ops: vec!["turning".to_owned(), "drill".to_owned()],
            ..Script::default()
        };
        // Op 0 turns the work: a 2 s move tilting the head to -Y (the
        // A letter runs the whole rotary leg), then a 1 s dwell.
        sc.segs = vec![
            // Op 0 turns the work: a 2 s move tilting the head to -Y
            // (the A letter runs the whole rotary leg), then a 1 s
            // dwell.
            wseg(0, 2.0, 1.0, ([0.0; 3], [90.0, 0.0, 0.0]), 2.0, Some(a_line)),
            // Op 1 is prismatic: no work line anywhere in it.
            wseg(1, 1.0, 0.0, ([90.0, 0.0, 0.0], [90.0, 0.0, 0.0]), 0.0, None),
        ];
        sc.cum = vec![3.0, 4.0];
        // The stand runs past the last window: the past-window arm is
        // reachable before the final stand this way.
        sc.total = 4.5;

        // The empty script stands nowhere and carries no line - all
        // three of its entry arms say None.
        let e = Script::default();
        assert_eq!(e.at(0.0).work, None);
        assert_eq!(e.at(99.0).work, None);
        assert_eq!(e.at(f64::NAN).work, None);

        // Before the first window: the start of the rotary op, its
        // line already stated.
        assert_eq!(sc.at(-1.0).work, Some(a_line));
        assert_eq!(sc.at(0.0).work, Some(a_line));

        // Mid-move: the seeded line rides the frame, origin and dir
        // exactly as seeded, and the turn angle read off the frame's
        // axis follows the pose about it - a quarter turn split over
        // the move, growing toward the commanded 90 deg.
        let m1 = sc.at(1.0);
        assert_eq!(m1.work, Some(a_line));
        assert_eq!(m1.work.unwrap().origin, [0.0; 3]);
        assert_eq!(m1.work.unwrap().dir, [1.0, 0.0, 0.0]);
        let g1 = frame_turn(&a_line, m1.axis).unwrap();
        let m2 = sc.at(1.5);
        assert_eq!(m2.work, Some(a_line));
        let g2 = frame_turn(&a_line, m2.axis).unwrap();
        assert!((g1 + std::f64::consts::FRAC_PI_4).abs() < 1e-12, "{g1}");
        assert!((g2 + 3.0 * std::f64::consts::FRAC_PI_8).abs() < 1e-12, "{g2}");
        assert!(g1.abs() < g2.abs(), "the turn follows the pose at the playhead");

        // The dwell window: the move's line still rides the frame,
        // and the pose has arrived at its commanded tilt.
        let d = sc.at(2.5);
        assert_eq!(d.readout, Readout::Dwell(1.0));
        assert_eq!(d.work, Some(a_line));
        let gd = frame_turn(&a_line, d.axis).unwrap();
        assert!((gd + std::f64::consts::FRAC_PI_2).abs() < 1e-12, "{gd}");

        // The prismatic op's window: no work line mid-move.
        assert_eq!(sc.at(3.5).work, None);

        // The past-window arm: the last seg's own line (None here -
        // op 1 is prismatic), still not the final stand.
        let w = sc.at(4.2);
        assert!(!w.done);
        assert_eq!(w.work, None);

        // Past the end: the final stand carries the last seg's line,
        // None on this prismatic program - and a non-finite t walks
        // the same arm.
        assert!(sc.at(5.0).done);
        assert_eq!(sc.at(5.0).work, None);
        assert!(sc.at(f64::NAN).done);
        assert_eq!(sc.at(f64::NAN).work, None);
    }
