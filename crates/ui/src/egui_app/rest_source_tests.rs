//! #2033: the "Rest stock from" row of the Rest machining group. The
//! previous-operations mode hides the previous tool rows, keeps the
//! allowance, and commits through `EditOperationParams` on Apply.
//! Provenance: our own page law over `camcraft_app::machining2d::RestSource`.

use camcraft_app::machining2d::RestSource;

use super::*;

const TOOL_ROWS: [&str; 3] = ["Prev. tool Ø", "Prev. corner rad.", "Prev. stock left"];

fn entered() -> RestParams {
    RestParams {
        source: RestSource::EnteredTool,
        previous_tool_diameter: 8.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    }
}

#[test]
fn the_source_row_switches_the_mode_hides_the_tool_rows_and_commits_on_apply() {
    let mut h = page(opened_pocket(PocketStrategy::Auto, Some(entered())));
    h.run();
    assert_eq!(h.query_all_by_label("Rest stock from").count(), 1, "the mode row shows while rest is on");
    for row in TOOL_ROWS {
        assert!(h.query_by_label(row).is_some(), "{row} shows for the entered tool");
    }

    on_row(&h, "Rest stock from", Role::ComboBox).click();
    h.run();
    h.get_by_label("Previous operations").click();
    h.run();
    assert_eq!(draft_rest(h.state()).map(|r| r.source), Some(RestSource::PreviousOperations));
    assert_eq!(live_rest(h.state()), Some(entered()), "the mode waits for Apply");
    for row in TOOL_ROWS {
        assert!(h.query_by_label(row).is_none(), "{row} hides: the previous operations are read, not a tool");
    }
    assert!(h.query_by_label("Rest allowance").is_some(), "the allowance stays");

    click_apply(&mut h);
    let want = RestParams { source: RestSource::PreviousOperations, ..entered() };
    assert_eq!(live_rest(h.state()), Some(want), "Apply commits the mode");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live_rest(st), Some(entered()), "undo restores the entered tool");
}

#[test]
fn the_previous_operations_mode_applies_without_a_previous_tool() {
    // No previous tool at all (0 mm, not larger than the 4 mm tool).
    let stored = RestParams { source: RestSource::PreviousOperations, previous_tool_diameter: 0.0, ..entered() };
    let mut h = page(opened_pocket(PocketStrategy::Auto, Some(stored)));
    h.run();
    for row in TOOL_ROWS {
        assert!(h.query_by_label(row).is_none(), "{row} is hidden on a stored previous-operations pocket");
    }
    set_row_number(&mut h, "Rest allowance", "0.2");
    click_apply(&mut h);
    assert_eq!(live_rest(h.state()), Some(RestParams { allowance: 0.2, ..stored }));
}

/// #5857: the switch is the group edit that MCP's `rest` applies: on
/// starts from the same defaults (`"rest": {}`), off clears the group
/// (`"rest": null`).
#[test]
fn the_switch_applies_the_same_group_edit_as_mcp() {
    use camcraft_app::operation::rest_op::edit::RestEdit;
    let mut h = page(opened_pocket(PocketStrategy::Auto, None));
    h.run();
    on_row(&h, "Rest machining", Role::CheckBox).click();
    h.run();
    let armed = RestEdit::arm().apply(None, Some(4.0));
    assert_eq!(draft_rest(h.state()), armed, "on: the defaults for the mounted 4 mm tool");
    assert_eq!(armed.map(|r| (r.source, r.previous_tool_diameter)), Some((RestSource::EnteredTool, 8.0)));
    on_row(&h, "Rest machining", Role::CheckBox).click();
    h.run();
    assert_eq!(draft_rest(h.state()), RestEdit::Off.apply(armed, Some(4.0)), "off: the group is cleared");
    assert_eq!(draft_rest(h.state()), None);
}

fn fold_rest_group(h: &mut Harness<'static, State>) {
    let title = h
        .query_all_by_label("Rest machining")
        .find(|n| n.accesskit_node().role() != Role::CheckBox)
        .expect("the group title");
    title.click();
    h.run_steps(2);
}

/// #6369: a folded or off group still names its active rest source.
#[test]
fn a_closed_rest_group_shows_its_source_for_a_prior_tool_and_for_the_stock() {
    let tool_line = format!("Rest from entered tool \u{d8} {}", units::len(8.0, Unit::Millimeters, 3));
    let mut h = page(opened_pocket(PocketStrategy::Auto, Some(entered())));
    h.run();
    assert!(h.query_by_label(&tool_line).is_none(), "an open group draws its rows, not the summary");
    fold_rest_group(&mut h);
    assert!(h.query_by_label(&tool_line).is_some(), "folded, the prior tool and its diameter show");
    assert!(h.query_by_label("Rest stock from").is_none(), "the rows are folded away");

    let stock = RestParams { source: RestSource::PreviousOperations, ..entered() };
    let mut h = page(opened_pocket(PocketStrategy::Auto, Some(stock)));
    h.run();
    fold_rest_group(&mut h);
    assert!(
        h.query_by_label("Rest from previous operations: no earlier operation has cut a path").is_some(),
        "folded, the stock source shows"
    );
    assert!(h.query_by_label(&tool_line).is_none(), "the entered tool is not read in that mode");

    let mut h = page(opened_pocket(PocketStrategy::Auto, None));
    h.run();
    assert!(h.query_by_label("Off: no rest source").is_some(), "an off group says so");
}

/// #6369: the Heights tab shows top, floor and the step together, each in its own field,
/// and they follow the draft. No line says them a second time.
#[test]
fn the_heights_tab_shows_top_floor_and_max_depth_per_pass_together() {
    let mut h = page(opened_pocket(PocketStrategy::Auto, None));
    h.run();
    h.state_mut().op_tab = sec_index("Heights");
    h.run();
    assert!(h.query_by_label("Top Z").is_some(), "the Heights tab is open");
    let len = |v: f64| format!("{} mm", units::len(v, Unit::Millimeters, 3));
    let shows = |h: &Harness<'static, State>, v: f64| h.query_all_by(|n| n.role() == Role::SpinButton && n.value() == Some(len(v))).next().is_some();
    for v in [10.0, 5.0, 2.0] {
        assert!(shows(&h, v), "{v} of the opened pocket stands in a field");
    }
    let line = |h: &Harness<'static, State>| h.get_by_label_contains("Max depth per pass").accesskit_node().value().unwrap_or_default();
    assert!(line(&h).ends_with("Max depth per pass 2.000"), "{}", line(&h));
    if let OpParams::Pocket { stepdown, bottom_z, .. } = &mut h.state_mut().op_ui.params {
        *stepdown = 1.0;
        *bottom_z = Height::fixed(4.0);
    }
    h.run_steps(2);
    assert!(shows(&h, 4.0) && shows(&h, 1.0), "the fields follow the draft");
    assert!(line(&h).contains("Floor 4.000") && line(&h).ends_with("1.000"), "{}", line(&h));
    if let OpParams::Pocket { stepdown, floor_stock, .. } = &mut h.state_mut().op_ui.params {
        (*stepdown, *floor_stock) = (0.0, f64::NAN);
    }
    h.run_steps(2);
    assert!(line(&h).contains("(floor stock not finite)") && line(&h).ends_with("not set"), "{}", line(&h));
}

#[path = "rest_sources_page_tests.rs"]
mod rest_sources_page_tests;
