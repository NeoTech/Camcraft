//! #3859: the operation page shows the existing 2D Pocket fit warning.
//! Gate map: covers ui::egui_app::op_page and ui::pocket_fit_memo.
//! Provenance: our own MCP pocket-fit fixture and the shipping shell.

use camcraft_app::operation::{self, AreaControls, Containment, OpType};
use camcraft_app::stock::StockShape;

use super::*;
use crate::height_memo::pocket_fit::builds;

#[path = "pocket_pull.rs"]
mod pocket_pull;

const POCKET: &str = "P1";
const TOOL: &str = "EM-1000-4FL";
const WARNING: &str = concat!(
    "P1: the tool 'EM-1000-4FL' is 10.000 mm wide and has no position inside the pocket; ",
    "Generate will refuse it as narrower than the tool - choose a smaller tool or less stock to leave",
);

fn stock_box(width: f64) -> CommandKind {
    CommandKind::SetStock {
        shape: StockShape::Box {
            dx: width,
            dy: width,
            dz: 10.0,
        },
        pos: [0.0; 3],
        yaw_deg: 0.0,
    }
}

fn pocket_page() -> (Harness<'static, ShellUi>, OpParams) {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1000.0))
        .build_ui_state(frame, ShellUi::blank());
    let state = &mut h.state_mut().state;
    rack(state, &[TOOL]);
    let mut params = crate::operations::quick_params(OpType::Pocket.ordinal());
    let OpParams::Pocket {
        top_z,
        bottom_z,
        stock_to_leave,
        ..
    } = &mut params
    else {
        panic!("2D Pocket parameters");
    };
    *top_z = Height::fixed(10.0);
    *bottom_z = Height::fixed(6.0);
    *stock_to_leave = 0.0;
    state.pending.extend([
        stock_box(8.0),
        CommandKind::CreateOperation {
            name: POCKET.into(),
            tool: TOOL.into(),
            src: SrcRef::Stock,
            params: params.clone(),
        },
    ]);
    state.drain_actions();
    crate::actions::target(state, UiTarget::Operation(POCKET.into()));
    h.run_steps(2);
    // Flow slice 14: Geometry is open on first show of the group page.
    h.run_steps(2);
    (h, params)
}

fn boundary(params: &OpParams, containment: Containment) -> CommandKind {
    CommandKind::EditOperationBoundary {
        name: POCKET.into(),
        params: params.clone(),
        area: AreaControls {
            containment: Some(containment),
            ..AreaControls::default()
        },
    }
}

/// The reason as an Issues row. The page has a short mark and the state word, and never the
/// words of the reason (docs/ui/design.md).
fn told_warning(h: &Harness<'static, ShellUi>) -> Option<String> {
    let words: Vec<String> = painted(h).into_iter().map(|(text, _)| text).collect();
    let has = |part: &str| words.iter().any(|w| w.contains(part));
    let row = crate::egui_app::issues_card::rows::collect(&h.state().state)
        .into_iter()
        .map(|r| r.cause)
        .find(|c| c.contains("has no position inside the pocket"));
    assert_eq!(has("Generate will be refused"), row.is_some(), "the band has the state word: {words:?}");
    let pane = h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties");
    assert!(pane.query_by_label_contains("has no position inside the pocket").is_none(), "the page does not say the reason");
    row
}

#[test]
fn pocket_fit_warning_follows_containment_on_the_operation_page() {
    let (mut h, params) = pocket_page();

    for (containment, expected) in [
        (Containment::Outside, None),
        (Containment::Inside, Some(WARNING)),
    ] {
        h.state_mut()
            .state
            .pending
            .push_back(boundary(&params, containment));
        h.run_steps(2);
        let advice = operation::pocket_fit_advice(&h.state().state.world, POCKET);
        assert_eq!(
            advice.as_deref(),
            expected,
            "existing advice for the test fixture"
        );
        assert_eq!(
            told_warning(&h).as_deref(),
            expected,
            "the Issues row for {containment:?}"
        );
    }
}

/// A pocket of 12 mm for a tool of 10, with `leave` on each wall, and its page.
pub(in crate::egui_app::tests) fn pocket_of_12(leave: f64) -> Harness<'static, ShellUi> {
    let (mut h, mut params) = pocket_page();
    h.state_mut().state.pending.push_back(stock_box(12.0));
    if let OpParams::Pocket { stock_to_leave, .. } = &mut params {
        *stock_to_leave = leave;
    }
    h.state_mut().state.pending.push_back(boundary(&params, Containment::Inside));
    h.run_steps(3);
    h
}

/// An edit of the boundary takes no advice away: the stored one stays.
#[test]
fn pocket_fit_advice_stays_while_the_boundary_is_edited() {
    let mut h = pocket_of_12(1.5);
    assert!(told_warning(&h).is_some());
    h.state_mut().state.op_ui.area.containment = None;
    h.run_steps(3);
    assert!(h.state().state.has_page_edits());
    assert!(told_warning(&h).is_some(), "the kind cuts inside of its own");
}

/// The boundary is edited and another tool is picked, which is too wide: the page says so, and a
/// still frame asks for nothing again.
#[test]
fn pocket_fit_advice_sees_a_wide_tool_beside_an_edit_of_the_boundary() {
    let mut h = pocket_of_12(0.0);
    assert_eq!(told_warning(&h), None, "a tool of 10 fits in 12");
    let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(name, _)| *name == "EM-1000-4FL").expect("the tool");
    let wide = camcraft_app::tools::Tool { diameter: 16.0, ..tool };
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddTool { name: "WIDE".into(), tool: wide });
    st.op_ui.area.containment = None;
    h.run_steps(3);
    assert_eq!(told_warning(&h), None, "the edit of the boundary alone says nothing");
    h.state_mut().state.op_ui.tool = "WIDE".into();
    h.run_steps(3);
    assert!(told_warning(&h).is_some_and(|t| t.contains("'WIDE' is 16.000 mm wide")), "{:?}", told_warning(&h));
    let before = builds();
    h.run_steps(3);
    assert_eq!(builds(), before, "still frames keep the warning");
}

/// Generate applies the page first: the advice is that of the numbers on the page, in both ways.
#[test]
fn pocket_fit_advice_reads_the_page_and_not_the_stored_operation() {
    let mut h = pocket_of_12(1.5);
    let leave = |h: &mut Harness<'static, ShellUi>, mm: f64| {
        if let OpParams::Pocket { stock_to_leave, .. } = &mut h.state_mut().state.op_ui.params {
            *stock_to_leave = mm;
        }
        h.run_steps(3);
    };
    assert!(told_warning(&h).is_some_and(|t| t.contains("1.500 mm left on each wall")));
    leave(&mut h, 0.0);
    assert_eq!(told_warning(&h), None, "the page has 0, and Generate takes that");
    leave(&mut h, 1.25);
    assert!(told_warning(&h).is_some_and(|t| t.contains("1.250 mm left on each wall")), "{:?}", told_warning(&h));
    assert!(matches!(model::operation_of(&h.state().state.world, &model::find_by_name(&h.state().state.world, POCKET).expect("op")).expect("op").params, OpParams::Pocket { stock_to_leave, .. } if stock_to_leave == 1.5), "nothing is applied");
}

#[test]
fn pocket_fit_advice_rebuilds_once_per_changed_input() {
    let (mut h, mut params) = pocket_page();
    assert_eq!(told_warning(&h).as_deref(), Some(WARNING));
    let before = builds();
    h.run_steps(3);
    assert_eq!(builds(), before, "still frames keep the warning");

    let check = |h: &mut Harness<'static, ShellUi>, command, changed| {
        let before = builds();
        h.state_mut().state.pending.push_back(command);
        h.run_steps(3);
        assert_eq!(builds(), before + 1, "rebuild once after {changed}");
    };
    check(
        &mut h,
        boundary(&params, Containment::Outside),
        "containment changes to Outside",
    );
    assert_eq!(told_warning(&h), None);
    let before = builds();
    h.run_steps(3);
    assert_eq!(builds(), before, "still frames keep the absent warning");

    check(
        &mut h,
        boundary(&params, Containment::Inside),
        "containment changes to Inside",
    );
    assert_eq!(told_warning(&h).as_deref(), Some(WARNING));
    check(&mut h, stock_box(12.0), "the stock gets wider");
    assert_eq!(told_warning(&h), None);

    let OpParams::Pocket { stock_to_leave, .. } = &mut params else {
        panic!("2D Pocket parameters");
    };
    *stock_to_leave = 1.5;
    check(
        &mut h,
        CommandKind::EditOperationParams {
            name: POCKET.into(),
            params,
        },
        "stock to leave changes",
    );
    assert!(told_warning(&h).is_some_and(|text| text.contains("1.500 mm left on each wall")));

    let (_, tool) = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(name, _)| *name == "EM-0400-2FL")
        .expect("4 mm tool");
    check(
        &mut h,
        CommandKind::ChangeTool {
            name: TOOL.into(),
            tool,
        },
        "the same tool record gets a smaller diameter",
    );
    assert_eq!(told_warning(&h), None);
}
