//! A hole list of more than eight rows folds behind "Show all", scrolls
//! when it is open, and has one Clear beside Detect holes that drops the
//! whole list as one step to undo. A short list has no fold.
//! Provenance: our own page law; no vendor material consulted.

use egui_kittest::kittest::Queryable;

use super::*;

/// The plate's recognised holes, repeated and moved until there are `n`.
fn many(part: &str, n: usize) -> Vec<Hole> {
    let h = model_page(part, "Drill");
    let found = recognised(h.state());
    (0..n)
        .map(|i| {
            let mut hole = found[i % found.len()];
            hole.xy.x += 100.0 * (i / found.len()) as f64;
            hole
        })
        .collect()
}

/// A Drill "Op" with these holes in the document, open on its Geometry tab.
fn page_with(holes: Vec<Hole>) -> Harness<'static, State> {
    let mut h = model_page(PLATE, "Drill");
    let st = h.state_mut();
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    let OpParams::Drill { .. } = op.params else { panic!("a Drill") };
    let mut next = op.params;
    if let OpParams::Drill { holes: list, .. } = &mut next {
        *list = holes;
    }
    st.pending.push_back(CommandKind::PickedHole(crate::hole_pick::Picked {
        name: "Op".into(),
        params: next.clone(),
        said: "test list".into(),
        what: "hole list",
        new_source: None,
    }));
    st.drain_actions();
    st.sync_ops_ui();
    h.run();
    h
}

#[test]
fn a_short_list_is_open_and_has_one_clear_beside_detect_holes() {
    let mut h = page_with(many(PLATE, 3));
    assert!(h.query_by_label("Selected holes: 3").is_some());
    assert!(h.query_by_label("Show all").is_none(), "three rows need no fold");
    assert!(h.query_by_label("Remove 3").is_some());
    assert_eq!(h.query_all_by_label("Clear").count(), 1);
    h.get_by_label("Clear").click();
    h.run_steps(4);
    h.state_mut().drain_actions();
    h.run_steps(4);
    assert!(stored(h.state()).is_empty(), "Clear drops every hole");
    assert!(h.query_by_label("Clear").is_none(), "an empty list has no Clear");
    assert!(h.query_by_label("Selected holes: 0").is_some());
    let st = h.state_mut();
    st.history.undo(&st.world);
    assert_eq!(stored(h.state()).len(), 3, "one undo brings all three back");
}

#[test]
fn a_long_list_folds_shows_all_and_clears_in_one_step() {
    let mut h = page_with(many(PLATE, 12));
    assert!(h.query_by_label("12 holes").is_some(), "the count stands on the line that folds");
    assert!(h.query_by_label("Selected holes: 12").is_none(), "the count is not said twice");
    assert!(h.query_by_label("Remove 1").is_none(), "a long list is folded");
    h.get_by_label("Show all").click();
    h.run_steps(4);
    assert!(h.query_by_label("Remove 1").is_some(), "Show all opens the rows");
    assert!(h.query_by_label("Fold list").is_some());
    assert_eq!(h.query_all_by_label("Clear").count(), 1);
    h.get_by_label("Fold list").click();
    h.run_steps(4);
    assert!(h.query_by_label("Remove 1").is_none(), "Fold list closes it again");
    h.get_by_label("Clear").click();
    h.run_steps(4);
    h.state_mut().drain_actions();
    h.run_steps(4);
    assert!(stored(h.state()).is_empty());
    let st = h.state_mut();
    st.history.undo(&st.world);
    assert_eq!(stored(h.state()).len(), 12, "one undo brings the whole list back");
}

#[test]
fn clear_on_a_page_with_waiting_edits_keeps_the_change_in_the_draft() {
    let mut h = page_with(many(PLATE, 3));
    {
        let st = &mut h.state_mut();
        if let OpParams::Drill { dwell, .. } = &mut st.op_ui.params {
            *dwell += 1.0;
        }
    }
    h.run();
    h.get_by_label("Clear").click();
    h.run();
    assert_eq!(stored(h.state()).len(), 3, "the document keeps the holes until Apply");
    let OpParams::Drill { holes, dwell, .. } = &h.state().op_ui.params else { panic!("a Drill") };
    assert!(holes.is_empty() && *dwell > 0.0, "the draft is cleared and the other edit stays");
}
