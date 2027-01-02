//! Pins of the comparison of the two paths of #8658: the turns stay only where the path
//! is the other path and our turns, move for move.
//! Provenance: our own fixtures; no vendor material.

use super::*;

/// A change of the path of the run with the turns, for a law that says nothing.
type Change = fn(&mut Toolpath);

/// The first arc of the first turn.
fn turn(t: &Toolpath) -> usize {
    (1..t.moves.len() - 1).find(|&i| is_turn(&t.moves[i - 1..])).expect("a turn")
}

fn last_feed(t: &Toolpath) -> usize {
    t.moves.iter().rposition(|m| m.feed.is_some()).expect("a feed")
}

#[test]
fn a_path_that_is_not_the_other_path_and_our_turns_gives_the_other_path() {
    let one = Bench::new(TURN, 1, &[]).job();
    let main = member::run_job(without(&one)).expect("a path");
    let ours = member::run_job(one.clone()).expect("a path");
    assert!(turns(&ours.0) > 0 && only_turns(&ours.0, &main.0));
    let changes: [(&str, Change); 10] = [
        ("a moved move", |t| { let i = last_feed(t); t.moves[i].to.x += 0.001; }),
        ("a changed feed", |t| { let i = last_feed(t); t.moves[i].feed = Some(1.0); }),
        ("a changed feed of a turn", |t| { let i = turn(t); t.moves[i].feed = Some(1.0); }),
        ("a missing move", |t| { let i = last_feed(t); t.moves.remove(i); }),
        ("a missing last move", |t| { t.moves.pop(); }),
        ("a move in another order", |t| { let i = last_feed(t); t.moves.swap(i, i - 1); }),
        ("an extra line", |t| { let m = t.moves[last_feed(t)]; t.moves.push(m); }),
        ("an extra flat arc at no landing", |t| { let i = turn(t); let (a, b) = (t.moves[i], t.moves[i + 1]); t.moves.extend([a, b]); }),
        ("half a turn", |t| { let i = turn(t); t.moves.remove(i + 1); }),
        ("something beside the moves", |t| t.probes.push(crate::cl::ProbeTouch { index: 0, measure: None, target: Point3::new(0.0, 0.0, 0.0) })),
    ];
    for (what, change) in changes {
        let (made, runs) = answer(&one, |turned, mut t| {
            if turned {
                change(&mut t);
            }
            Ok((t, vec![]))
        });
        assert_eq!((runs, made.map(|(t, _)| t)), (2, Ok(main.0.clone())), "{what}");
    }
}

/// A square window with a square island in a drawing, cut inside and outside, beside one
/// item. A flat turn of the window crosses a lead of the island, which the path without
/// the turns does not, so `clear_of_cuts` (#10214) plans the island again.
fn island() -> Bench {
    let mut b = Bench { world: new_world(), history: History::default() };
    for (name, at) in [("blank", ([-30.0, -30.0, 0.0], [30.0, 30.0, 20.0])), ("item", ([14.385, -10.381, -10.0], [15.893, -9.017, 13.556]))] {
        b.history.execute(&b.world, ImportModel::from_mesh(name, Mesh { facets: solid(at, 0.0).into(), ..Mesh::default() }));
    }
    b.call("set_stock", json!({ "from_model": "blank" }));
    b.call("set_raw_stock_only", json!({ "on": true }));
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (layer, [x0, y0, x1, y1]) in [("window", [-22.596, -21.755, 22.596, 21.755]), ("island", [-10.81, -9.936, 8.575, 12.258])] {
        s += &format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n");
        for [x, y] in [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] {
            s += &format!("10\n{x}\n20\n{y}\n");
        }
    }
    s += "0\nENDSEC\n0\nEOF\n";
    b.history.execute(&b.world, ImportDxf::from_bytes(&b.world, None, "d.dxf", s.as_bytes(), &DxfOptions { name: Some("drawing".into()), ..DxfOptions::default() }).expect("the drawing"));
    b.call("add_tool", json!({ "name": "t", "definition": { "kind": "end_mill", "diameter": 6.0, "corner_r": 0.0, "flutes": 2, "flute_len": 40.0, "shank_d": 6.0, "shank_len": 30.0, "holder_d": 28.0, "holder_len": 20.0, "rpm": 9000.0, "feed": 800.0, "material_group": "aluminum", "tool_material": "carbide" } }));
    let z = |z: f64| json!({ "reference": "fixed", "offset": z });
    b.call("add_operation", json!({ "kind": "2D Contour", "tool": "t", "source": "drawing", "name": "C", "params": {
        "side": "auto", "stock_to_leave": 0.0, "stepdown": 2.0, "climb": false, "tolerance": 0.01, "tab_count": 0, "entry": "plunge", "helix_radius": 2.525,
        "lead": { "linear": null, "arc": { "radius": 7.026 } }, "links": { "level": "keep_down", "transition": "helix", "approach": { "plunge_height": 0.0, "helix_cw": false } },
        "top_z": z(20.0), "bottom_z": z(12.0), "retract_z": z(25.0), "clearance_z": z(35.0) } }));
    let ids = b.call("list_features", json!({ "model": "drawing", "kinds": ["chains"], "limit": 100 }));
    let pick = |layer: &str, side: &str| {
        let chain = ids["chains"].as_array().expect("chains").iter().find(|c| c["layer"] == json!(layer)).expect("the chain");
        json!({ "model": "drawing", "id": chain["id"], "side": side })
    };
    b.call("set_operation_geometry", json!({ "operation": "C", "picks": [pick("window", "inside"), pick("island", "outside")] }));
    b.keep_off(&["item"]);
    b
}

/// The second contour is planned again only beside the turns of the first one.
#[test]
fn a_second_contour_planned_again_for_a_turn_gives_mains_path() {
    let one = island().job();
    let main = member::run_job(without(&one)).expect("a path");
    let ours = member::run_job(one.clone()).expect("a path");
    assert!(turns(&ours.0) > 0 && !only_turns(&ours.0, &main.0), "control: the island has another path");
    assert_eq!(run_job(one.clone()), Ok(main.clone()));
    // With no note to tell of it, the comparison of the paths still does.
    let (made, runs) = answer(&one, |_, mut t| {
        t.notes.clear();
        Ok((t, vec![]))
    });
    assert_eq!((runs, made.map(|(t, _)| t.moves)), (2, Ok(main.0.moves)));
}
