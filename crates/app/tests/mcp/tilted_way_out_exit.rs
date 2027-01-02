//! #9883: on a tilting-head machine, the shipped Fanuc and Doosan DNM posts
//! write the safe exit order after a tilted operation past 90 degrees whose
//! straight way up would strike the part, stock, or a fixture:
//!   1. Out along the tool axis (under G43.4) until the straight way up is clear.
//!   2. G49, then Z home (G28 or G53, as `safeRetract` says).
//!   3. Head back to zero.
//!
//! Controls:
//! - Head at 90 degrees or less, plain 3-axis job, and table that turns the part
//!   produce programs with no tool-axis exit move.
//! - Machine travel too short for the exit move is refused by name.
//!
//! Provenance: our own parts and order checks over `tilted_way_out`'s fixtures.
//!
//! Gate map (M4.4): covers assets/posts/fanuc.cps, assets/posts/doosan-dnm.cps,
//! app::operation (tilted_retract, tilted_retract_exit), app::posting_streams.

use super::*;

fn word_val(line: &str, letter: char) -> Option<f64> {
    line.split_whitespace().find_map(|w| w.strip_prefix(letter)?.parse::<f64>().ok())
}

/// Last `(X, Y, Z)` before `end` in a posted program, tracking modal words.
fn last_xyz(lines: &[&str], end: usize) -> [f64; 3] {
    let mut cur = [f64::NAN; 3];
    for l in &lines[..end] {
        let t = l.trim();
        if t.starts_with('(') || t.contains("G28") || t.contains("G53") || t.contains("G49") {
            continue;
        }
        for (k, ch) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if let Some(v) = word_val(t, ch) {
                cur[k] = v;
            }
        }
    }
    assert!(cur.iter().all(|v| v.is_finite()), "last xyz before line {end}: {cur:?}\n{}", lines[..end].join("\n"));
    cur
}

/// Assert the safe exit order in `lines[start..end]`:
///   G00 X.. Y.. Z.. (moves outward along +X, downward along -Z at `tilt_deg`)
///   -> G49 -> retract (`G91 G28 Z0` or `G53 G00 Z..`) -> `B0.`
fn assert_exit_order(lines: &[&str], start: usize, end: usize, retract_word: &str, tilt_deg: f64, label: &str) {
    let seg = &lines[start..end];
    let g49 = seg.iter().position(|l| l.trim() == "G49").unwrap_or_else(|| panic!("{label}: G49 missing:\n{}", seg.join("\n")));
    let up = seg[g49..].iter().position(|l| l.contains(retract_word)).map(|i| g49 + i)
        .unwrap_or_else(|| panic!("{label}: {retract_word} missing after G49:\n{}", seg.join("\n")));
    let zero = seg[up..].iter().position(|l| word_val(l, 'B').is_some_and(|v| v.abs() < 1e-6)).map(|i| up + i)
        .unwrap_or_else(|| panic!("{label}: B0. missing after {retract_word}:\n{}", seg.join("\n")));
    assert!(g49 < up && up < zero, "{label}: wrong order:\n{}", seg.join("\n"));

    // The line right before G49 must be the tool-axis rapid exit move.
    assert!(g49 >= 1, "{label}: no move before G49:\n{}", seg.join("\n"));
    let exit_line = seg[g49 - 1].trim();
    assert!(exit_line.starts_with("G00 ") && word_val(exit_line, 'X').is_some() && word_val(exit_line, 'Z').is_some(),
        "{label}: expected G00 X.. Z.. tool-axis exit before G49, got '{exit_line}':\n{}", seg.join("\n"));
    let from = last_xyz(lines, start + g49 - 1);
    let to = [
        word_val(exit_line, 'X').unwrap_or(from[0]),
        word_val(exit_line, 'Y').unwrap_or(from[1]),
        word_val(exit_line, 'Z').unwrap_or(from[2]),
    ];
    let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    assert!(len > 1.0, "{label}: exit move too short ({len} mm): {from:?} -> {to:?}");
    let (s, c) = tilt_deg.to_radians().sin_cos();
    let dir = [delta[0] / len, delta[1] / len, delta[2] / len];
    assert!((dir[0] - s).abs() < 0.01 && dir[1].abs() < 0.01 && (dir[2] - c).abs() < 0.01,
        "{label}: exit direction {dir:?} does not match tool axis ({s:.4}, 0, {c:.4}) from {from:?} to {to:?}");
}

const EXIT_B_DEG: f64 = 160.0;

/// A tilted-head job at B160 whose entry turn (#9727) and first traverse are
/// clear, whose straight-up retract (#9847) clips the stock block with its
/// spindle nose on an untrusted post, and which posts end-to-end with the
/// #9883 safe exit order on Fanuc and Doosan DNM.
fn exit_job_with(tag: &str, mch_edit: impl FnOnce(&mut Value)) -> Job {
    let mut job = Job { dir: tmp_dir(&format!("tilted_way_out_{tag}")), c: Client::new() };
    let mch = job.dir.join("head.mch");
    let mut m: Value = serde_json::from_str(include_str!("../../../../assets/machines/tilthead.mch")).expect("mch");
    let a = &mut m["kinematics"]["default"]["parts"][0]["parts"][1]["parts"][0];
    let travel = json!({ "min": -185.0, "max": 185.0 });
    a["travel"] = travel.clone();
    a["parts"][0]["travel"] = travel;
    mch_edit(&mut m);
    std::fs::write(&mch, m.to_string()).expect("write mch");
    job.c.ok("load_machine", json!({ "path": mch.display().to_string() }));
    job.c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 60.0 }, "origin": [0.0, 0.0, 0.0] }));
    let definition = json!({
        "kind": "end_mill", "diameter": 10.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0,
        "width": 0.0, "flute_len": 25.0, "shank_d": 10.0, "shank_len": 15.0, "holder_d": 30.0, "holder_len": 30.0,
        "material_group": "aluminum", "rpm": 6000.0, "feed": 600.0, "tool_material": "carbide", "flutes": 4
    });
    job.c.ok("add_tool", json!({ "name": "T10", "definition": definition }));
    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let params = json!({
        "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": EXIT_B_DEG, "origin": [25.0, 0.0, 0.0] },
        "a": [-40.0, 0.0], "b": [40.0, 0.0], "width": 11.0, "stepdown": 2.0,
        "top_z": at(0.0), "bottom_z": at(-2.0), "clearance_z": at(62.0), "retract_z": at(62.0)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T10", "name": "P1", "source": "stock", "params": params }));
    job.c.ok("generate", json!({ "name": "P1" }));
    job
}

fn exit_job(tag: &str) -> Job {
    exit_job_with(tag, |_| {})
}

#[test]
fn the_job_of_9847_clears_tilted_retract_and_exits_along_tool_before_g28() {
    // At default heights, #9847 (`tilted_retract`) is cleared by the safe exit.
    // The entry turn law #9727 (`head_turn_hit`) is independent and still holds.
    let mut default_job = Job::issue("exit_fanuc_default", ISSUE, json!({}));
    assert_eq!(default_job.found(), Vec::new(), "tilted_retract must be cleared on Fanuc");
    assert_eq!(holds(&mut default_job.c), ["head_turn_hit"], "only #9727 remains on default heights");

    // Verify our fixture actually hits #9847 on an untrusted post, then posts on Fanuc.
    let mut held_job = exit_job("exit_fanuc_held");
    let straight = held_job.straight_up_post();
    assert!(!held_job.found().is_empty(), "fixture must trigger tilted_retract on straight-up post");
    let _ = held_job.post(&straight).expect_err("untrusted post must hold");

    let mut job = exit_job("exit_fanuc");
    let nc = job.assert_posts("Fanuc");
    let lines: Vec<&str> = nc.lines().collect();
    let m5 = lines.iter().rposition(|l| l.trim() == "M5").expect("M5");
    let m30 = lines.iter().rposition(|l| l.trim() == "M30").expect("M30");
    assert_exit_order(&lines, m5, m30, "G28 Z0", EXIT_B_DEG, "Fanuc B140 G28");
}

#[test]
fn the_second_part_of_9847_clears_tilted_retract_and_exits_with_g53() {
    for (tag, more, opts) in [
        ("exit_lower", json!({}), json!({})),
        ("exit_lower_1mm", over_stock(LOWER, 1.0), json!({})),
        ("exit_lower_g53", json!({}), json!({ "safeRetract": "G53" })),
    ] {
        let mut job = Job::issue(tag, LOWER, more);
        if opts.as_object().is_some_and(|o| !o.is_empty()) {
            job.c.ok("set_post_options", json!({ "script_options": opts }));
        }
        assert_eq!(job.found(), Vec::new(), "{tag}: tilted_retract must be cleared");
    }

    let mut job = exit_job("exit_g53_order");
    job.c.ok("set_post_options", json!({ "script_options": { "safeRetract": "G53" } }));
    let nc = job.assert_posts("Fanuc");
    let lines: Vec<&str> = nc.lines().collect();
    let m5 = lines.iter().rposition(|l| l.trim() == "M5").expect("M5");
    let m30 = lines.iter().rposition(|l| l.trim() == "M30").expect("M30");
    assert_exit_order(&lines, m5, m30, "G53 G00 Z0.", EXIT_B_DEG, "Fanuc G53");
}

#[test]
fn the_doosan_post_with_clamp_codes_posts_and_exits_along_tool_before_g28() {
    let mut job = exit_job("exit_doosan");
    job.c.ok("select_post", json!({ "post": "Doosan DNM" }));
    job.c.ok("set_post_options", json!({ "script_options": { "rotaryClamp": "M10", "rotaryUnclamp": "M11" } }));
    let nc = job.assert_posts("Doosan DNM");
    let lines: Vec<&str> = nc.lines().collect();
    let m5 = lines.iter().rposition(|l| l.trim() == "M5").expect("M5");
    let m30 = lines.iter().rposition(|l| l.trim() == "M30").expect("M30");
    assert_exit_order(&lines, m5, m30, "G28 Z0", EXIT_B_DEG, "Doosan B140 G28");
}

#[test]
fn two_tilted_operations_with_two_tools_exit_before_change_and_at_end() {
    let mut job = exit_job("exit_two");
    let definition = json!({
        "kind": "end_mill", "diameter": 10.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0,
        "width": 0.0, "flute_len": 25.0, "shank_d": 10.0, "shank_len": 15.0, "holder_d": 30.0, "holder_len": 30.0,
        "material_group": "aluminum", "rpm": 6000.0, "feed": 600.0, "tool_material": "carbide", "flutes": 4
    });
    job.c.ok("add_tool", json!({ "name": "T11", "definition": definition }));
    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let params = json!({
        "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": EXIT_B_DEG, "origin": [25.0, 0.0, 0.0] },
        "a": [-40.0, 0.0], "b": [40.0, 0.0], "width": 11.0, "stepdown": 2.0,
        "top_z": at(0.0), "bottom_z": at(-2.0), "clearance_z": at(62.0), "retract_z": at(62.0)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T11", "name": "P2", "source": "stock", "params": params }));
    job.c.ok("generate", json!({ "name": "P2" }));
    let nc = job.assert_posts("Fanuc");
    let lines: Vec<&str> = nc.lines().collect();
    let m6 = lines.iter().position(|l| l.contains("T02 M6") || l.contains("T17 M6") || (l.contains("M6") && l.contains("T02")))
        .unwrap_or_else(|| panic!("second tool change missing:\n{nc}"));
    let m5_first = lines[..m6].iter().rposition(|l| l.trim() == "M5").expect("first M5");
    assert_exit_order(&lines, m5_first, m6, "G28 Z0", EXIT_B_DEG, "before tool change");

    let m5_last = lines.iter().rposition(|l| l.trim() == "M5").expect("last M5");
    let m30 = lines.iter().rposition(|l| l.trim() == "M30").expect("M30");
    assert_exit_order(&lines, m5_last, m30, "G28 Z0", EXIT_B_DEG, "at program end");
}

#[test]
fn controls_at_or_under_90_plain_and_table_emit_no_extra_exit() {
    let slope = |lean: f64| Part { lean, top: 50.0, under: 50.0 };
    let over_corner = json!({ "clearance_z": { "reference": "fixed", "offset": 70.0 } });
    for (tag, part, more) in [
        ("ctl_b30", slope(-60.0), over_corner),
        ("ctl_b60", slope(-30.0), json!({})),
        ("ctl_b90", Part { lean: 0.0, ..ISSUE }, json!({})),
    ] {
        let mut job = Job::issue(tag, part, more);
        let fanuc = job.assert_posts("Fanuc");
        let straight = job.straight_up_post();
        let old = job.assert_posts(&straight);
        assert_eq!(fanuc, old, "{tag}: program must match before");
    }
    let mut plain = Job::new("ctl_plain", json!({ "builtin": HEAD }), ISSUE);
    plain.c.ok("add_operation", json!({ "kind": "face", "tool": "T16", "name": "F1", "source": "part" }));
    plain.c.ok("generate", json!({ "name": "F1" }));
    let fanuc = plain.assert_posts("Fanuc");
    let straight = plain.straight_up_post();
    assert_eq!(fanuc, plain.assert_posts(&straight), "plain 3-axis must match before");

    for letters in ["AB", "B"] {
        let mut tbl = on_table(&format!("ctl_tbl_{letters}"), letters);
        tbl.c.ok("set_setup_nose_to_axis", json!({ "setup": "Setup1", "nose_to_axis": 200.0 }));
        tbl.c.ok("edit_operation", json!({ "name": "P1", "params": { "clearance_z": { "reference": "fixed", "offset": 100.0 } } }));
        tbl.c.ok("generate", json!({ "name": "P1" }));
        let fanuc = tbl.assert_posts("Fanuc");
        let straight = tbl.straight_up_post();
        assert_eq!(fanuc, tbl.assert_posts(&straight), "table {letters} must match before");
    }
}

#[test]
fn control_short_machine_travel_is_refused_by_name() {
    // Tighten X so the part fits and the pocket fits, but backing out past the
    // part along B120 exceeds the stated X travel.
    let dir = tmp_dir("tilted_way_out_short_travel");
    let mch = dir.join("short.mch");
    let mut m: Value = serde_json::from_str(include_str!("../../../../assets/machines/tilthead.mch")).expect("mch");
    m["kinematics"]["default"]["parts"][0]["parts"][0]["travel"] = json!({ "min": -25.0, "max": 25.0 });
    std::fs::write(&mch, m.to_string()).expect("write mch");
    let mut job = Job::new("short_travel", json!({ "path": mch.display().to_string() }), ISSUE);
    let _ = std::fs::remove_dir_all(&dir);
    job.pocket("P1", "T16", ISSUE, json!({}));
    let why = job.post("Fanuc").expect_err("short travel must refuse");
    assert!(why.contains("tilted retract along tool axis") && why.contains("X") && why.contains("travel"), "{why}");
}
