//! When the clear verdict of a fixture is worked out again, and how long a path may be.
//! Provenance: our own tests over our own scene.

use super::*;

/// What the replay reads is in its key: each input, changed alone, moves the key (and so the verdict is worked
/// out again); a command that changes none of them leaves it. The inputs: the path, the operation, the tool, its
/// holder, the machine, and for each fixture its name, definition, shape and pose.
#[test]
fn each_input_of_the_replay_moves_the_key_and_nothing_else_does() {
    use camcraft_app::commands::{ChangeTool, DeleteEntity, MoveFixture, SetFixtureFixed, SetToolBody};
    use camcraft_app::fixture_clear::clear_key;
    let base = || {
        let (mut state, (x0, y0, x1)) = face_world();
        add_fixture(&mut state, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
        select(&mut state, "Face1");
        (state, (x0, y0, x1))
    };
    let key = |s: &State| clear_key(&s.world, "Face1");
    let (state, _) = base();
    let k0 = key(&state);
    // A document version that moves, and a change that the replay does not read, keep the key.
    let mut same = base().0;
    same.doc_version += 7;
    same.history.execute(&same.world, ImportModel::from_mesh("Spare", Mesh::from_facets(cube(p(900.0, 900.0, 0.0), p(910.0, 910.0, 10.0)))));
    assert_eq!(key(&same), k0, "a version that moves and a model that is no fixture: same key");

    type Change = Box<dyn Fn(&mut State, (f64, f64, f64))>;
    let changes: Vec<(&str, Change)> = vec![
        ("the pose of a fixture", Box::new(|s, (x0, y0, _)| {
            let at = Location { pos: p(x0 + 5.0, y0, 0.0), ..Location::default() };
            s.history.execute(&s.world, MoveFixture::new(&s.world, "ClampFar", at).expect("move"));
        })),
        ("the definition of a fixture", Box::new(|s, _| {
            let fixed = model::find_by_name(&s.world, "ClampFar").and_then(|e| camcraft_app::fixture::def_of(&s.world, &e)).is_some_and(|d| d.fixed);
            s.history.execute(&s.world, SetFixtureFixed::new(&s.world, "ClampFar", !fixed).expect("fixed"));
        })),
        ("the shape of a fixture", Box::new(|s, (x0, y0, x1)| {
            s.history.execute(&s.world, DeleteEntity::new(&s.world, "ClampFar").expect("delete"));
            add_fixture(s, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 270.0, 21.0));
        })),
        ("a fixture more", Box::new(|s, (x0, y0, x1)| add_fixture(s, "ClampTwo", p(x0, y0 - 600.0, -5.0), p(x1, y0 - 580.0, 21.0)))),
        ("the machine", Box::new(|s, _| {
            s.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
            s.settle();
        })),
        ("the holder of the tool", Box::new(|s, _| {
            s.history.execute(&s.world, SetToolBody::library(&s.world, "EM-0400-2FL", "BT40 ER32", None, None).expect("holder"));
        })),
        ("the tool", Box::new(|s, _| {
            let e = model::find_by_name(&s.world, "EM-0400-2FL").expect("tool");
            let t = model::tool_of(&s.world, &e).expect("record");
            s.history.execute(&s.world, ChangeTool::new(&s.world, "EM-0400-2FL", camcraft_app::tools::Tool { shank_d: t.shank_d + 0.5, ..t }).expect("tool"));
        })),
        ("the path", Box::new(|s, _| {
            let e = model::find_by_name(&s.world, "Face1").expect("op");
            let mut op = model::operation_of(&s.world, &e).expect("params");
            if let OpParams::Face { stepover, .. } = &mut op.params {
                *stepover = 4.0;
            }
            s.pending.push_back(CommandKind::EditOperationParams { name: "Face1".into(), params: op.params });
            s.pending.push_back(CommandKind::GenerateOperation("Face1".into()));
            s.settle();
        })),
    ];
    for (what, change) in &changes {
        let (mut s, at) = base();
        change(&mut s, at);
        assert_ne!(key(&s), k0, "{what}: the key must move");
    }
}

/// A path of more than `MAX_MOVES` moves gives no verdict: the fixture stays solid.
#[test]
fn a_path_that_is_too_long_gives_no_verdict() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::fixture_clear::MAX_MOVES;
    use camcraft_app::schema::Toolpath;
    let (mut state, (x0, y0, x1)) = face_world();
    add_fixture(&mut state, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
    assert_eq!(camcraft_app::fixture_clear::clear_of(&state.world, "Face1"), vec!["ClampFar".to_owned()], "the setup: clear");
    for (n, listed) in [(MAX_MOVES, 1), (MAX_MOVES + 1, 0)] {
        let w = &state.world;
        let e = model::find_by_name(w, "Face1").expect("op");
        let moves: Vec<Move> = (0..n).map(|i| Move::new(MoveKind::Feed, p(i as f64 * 1e-4, 1.0, 19.5), p(i as f64 * 1e-4 + 1e-4, 1.0, 19.5), Some(1200.0))).collect();
        let mut op = model::operation_of(w, &e).expect("op");
        e.entity_view(w).set(Toolpath::new(ClPath::new(moves), Vec::new()));
        op.stamp = Some(camcraft_app::operation::op_stamp(w, &op, "Face1").expect("stamp"));
        e.entity_view(w).set(op);
        assert_eq!(camcraft_app::fixture_clear::clear_of(&state.world, "Face1").len(), listed, "{n} moves");
    }
}

/// The cost of the clear verdict, for 50,000 to 500,000 moves and three fixtures: the first read (the selection),
/// a command that changes nothing of it, and a change of a fixture. Evidence only (`--ignored --nocapture`).
#[test]
#[ignore = "measurement: run by hand with --ignored --nocapture"]
fn the_cost_of_the_clear_verdict_of_a_long_path() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::schema::Toolpath;
    use std::time::Instant;
    for n in [50_000_usize, 100_000, 500_000] {
        let (mut state, (x0, y0, x1)) = face_world();
        add_fixture(&mut state, "ClampA", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
        add_fixture(&mut state, "ClampB", p(x0, y0 - 400.0, -5.0), p(x1, y0 - 380.0, 21.0));
        add_fixture(&mut state, "ClampC", p(x0, y0 - 500.0, -5.0), p(x1, y0 - 480.0, 21.0));
        let w = &state.world;
        let e = model::find_by_name(w, "Face1").expect("op");
        let moves: Vec<Move> = (0..n)
            .map(|i| {
                let (row, col) = (i / 1000, i % 1000);
                let (a, b) = (col as f64 * 0.06, (col + 1) as f64 * 0.06);
                let y = (row as f64 * 0.1).min(59.0);
                Move::new(MoveKind::Feed, p(if row % 2 == 0 { a } else { 60.0 - a }, y, 19.5), p(if row % 2 == 0 { b } else { 60.0 - b }, y, 19.5), Some(1200.0))
            })
            .collect();
        let mut op = model::operation_of(w, &e).expect("op");
        e.entity_view(w).set(Toolpath::new(ClPath::new(moves), Vec::new()));
        op.stamp = Some(camcraft_app::operation::op_stamp(w, &op, "Face1").expect("stamp"));
        e.entity_view(w).set(op);
        state.doc_version += 1;
        let t = Instant::now();
        let first = state.fixtures_clear_of("Face1");
        let selection = t.elapsed();
        state.doc_version += 1;
        let t = Instant::now();
        let _ = state.fixtures_clear_of("Face1");
        let nothing = t.elapsed();
        let t = Instant::now();
        for _ in 0..1000 {
            let _ = state.fixtures_clear_of("Face1");
        }
        let frame = t.elapsed() / 1000;
        let at = camcraft_app::schema::Location { pos: p(x0 + 5.0, y0 - 300.0, 0.0), ..Default::default() };
        state.history.execute(&state.world, camcraft_app::commands::MoveFixture::new(&state.world, "ClampA", at).expect("move"));
        state.doc_version += 1;
        let t = Instant::now();
        let _ = state.fixtures_clear_of("Face1");
        let moved = t.elapsed();
        eprintln!("COST {n} moves: listed {}; selection {selection:?}; a command that changes nothing of it {nothing:?}; a frame {frame:?}; a fixture moved {moved:?}", first.len());
    }
}
