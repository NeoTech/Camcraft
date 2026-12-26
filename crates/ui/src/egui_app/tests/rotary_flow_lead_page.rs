//! #6762 part 1b, the property panel: Rotary Flow's Lead in / Lead
//! out tab. The kind shows the tab; on it the "Lead in/out" drop-down
//! (#8079: None, Tangent arc, Tangent line, Half circle) picks a shape
//! (seeding 2 mm), shows its Radius or Length row, applies as one
//! command and undoes; off is the radial plunge and lift. A stored
//! `tangential` lead reads as "Half circle".
//! Asserted structurally per crates/ui/AGENTS.md: labels, roles. No
//! pixels; the one renderer is the opt-in evidence generator for the
//! PR's screenshots.
//! Provenance: our own page law; no vendor material.

use super::*;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{OpParams, OpType};
use egui::accesskit::Role;

use super::super::dialog_tests::page;
use super::super::op_tabs::{SEC_LEADS, has_section};
use super::rotary_flow_page::opened_flow;

fn lead_of(params: &OpParams) -> RotaryLead {
    match params {
        OpParams::RotaryFlow { pass_lead, .. } => *pass_lead,
        _ => panic!("not a Rotary Flow"),
    }
}

fn live(state: &State) -> OpParams {
    let e = model::find_by_name(&state.world, "Op").expect("the op");
    model::operation_of(&state.world, &e).expect("op").params
}

fn on_leads() -> State {
    let mut state = opened_flow();
    state.op_tab = SEC_LEADS;
    state
}

/// The drop-down's shown words.
fn shape(h: &Harness<'static, State>) -> String {
    let n = h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some("Lead in/out"));
    n.value().unwrap_or_default()
}

/// Opens the drop-down and picks `name`.
fn choose(h: &mut Harness<'static, State>, name: &str) {
    h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some("Lead in/out")).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(3);
}

#[test]
fn rotary_flow_has_the_lead_in_lead_out_tab() {
    assert!(has_section(OpType::RotaryFlow, SEC_LEADS), "the kind shows the Lead in / Lead out tab");
    let mut h = page(on_leads());
    h.run();
    assert_eq!(shape(&h), "None", "the seed's lead is off");
    assert!(h.query_by_label("Radius").is_none() && h.query_by_label("Length").is_none(), "no size row while off");
}

/// #8079: the shapes in the order the issue states - off, then the
/// tangent arc first.
#[test]
fn the_tangent_arc_is_offered_first_and_applies_and_undoes() {
    let mut h = page(on_leads());
    h.run();
    h.get_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some("Lead in/out")).click();
    h.run_steps(2);
    let ys: Vec<f32> = ["None", "Tangent arc", "Tangent line", "Half circle"]
        .iter()
        .map(|w| h.get_by_role_and_label(Role::Button, w).rect().center().y)
        .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "None, Tangent arc, Tangent line, Half circle, top down: {ys:?}");
    h.get_by_role_and_label(Role::Button, "Tangent arc").click();
    h.run_steps(3);
    assert_eq!(lead_of(&h.state().op_ui.params), RotaryLead::TangentArc { radius: 2.0 }, "the pick seeds 2 mm");
    h.get_by_role_and_label(Role::Label, "Radius");
    assert_eq!(lead_of(&live(h.state())), RotaryLead::None, "a staged pick must not write the document");
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert_eq!(lead_of(&live(h.state())), RotaryLead::TangentArc { radius: 2.0 }, "Apply commits the lead");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "Apply adds one undoable command");
    assert_eq!(lead_of(&live(h.state())), RotaryLead::None, "one undo turns the lead off");
}

/// #8079: the tangent line shows a Length row and keeps the size set.
#[test]
fn the_tangent_line_shows_its_length_and_a_new_shape_keeps_the_size() {
    let mut h = page(on_leads());
    h.run();
    choose(&mut h, "Tangent arc");
    if let OpParams::RotaryFlow { pass_lead, .. } = &mut h.state_mut().op_ui.params {
        *pass_lead = RotaryLead::TangentArc { radius: 3.5 };
    }
    h.run();
    choose(&mut h, "Tangent line");
    assert_eq!(lead_of(&h.state().op_ui.params), RotaryLead::TangentLine { length: 3.5 });
    h.get_by_role_and_label(Role::Label, "Length");
    assert!(h.query_by_label("Radius").is_none(), "a line has no radius");
}

/// #8079: a stored `tangential` lead (the half circle) opens as "Half
/// circle", with its radius.
#[test]
fn a_stored_tangential_lead_reads_as_half_circle() {
    let mut state = on_leads();
    if let OpParams::RotaryFlow { pass_lead, .. } = &mut state.op_ui.params {
        *pass_lead = RotaryLead::Tangential { radius: 1.5 };
    }
    let mut h = page(state);
    h.run();
    assert_eq!(shape(&h), "Half circle");
    h.get_by_role_and_label(Role::Label, "Radius");
    assert_eq!(lead_of(&h.state().op_ui.params), RotaryLead::Tangential { radius: 1.5 }, "reading changes nothing");
}

/// Evidence for the PR body: the properties panel on the Passes tab
/// (the tab strip) and on the Lead in / Lead out tab with the lead
/// armed, as `<tag>-passes.png` and `<tag>-leads.png` (the half circle);
/// #8079 adds `<tag>-leads-arc.png` and `<tag>-leads-line.png`. "Before" is the
/// generator run with the Rotary Flow arm of `has_section` taken out
/// (`before-passes.png`: no lead tab).
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_6762_FLOW_SHOTS_OUT"]
fn render_rotary_flow_lead_evidence_6762() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_6762_FLOW_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_6762_FLOW_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    let armed_with = |lead: RotaryLead| {
        let mut armed = on_leads();
        if let OpParams::RotaryFlow { pass_lead, .. } = &mut armed.op_ui.params {
            *pass_lead = lead;
        }
        armed
    };
    let armed = armed_with(RotaryLead::Tangential { radius: 2.0 });
    let arc = armed_with(RotaryLead::TangentArc { radius: 2.0 });
    let line = armed_with(RotaryLead::TangentLine { length: 2.0 });
    for (state, name) in [(opened_flow(), "passes"), (armed, "leads"), (arc, "leads-arc"), (line, "leads-line")] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 900.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save image");
    }
}
