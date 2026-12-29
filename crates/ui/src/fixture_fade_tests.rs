//! The fixtures fade while an operation is selected (flow walk 4).
//! Provenance: our own tests over our own scene.

use egui_kittest::kittest::Queryable;

use super::FADED_CLASS;
use crate::egui_app::test_harness::Harness;
use crate::egui_app::world;
use crate::state::{CommandKind, State};

/// A seeded demo document (stock, one selected Contour) with the built-in
/// vise placed through its dialog.
pub(crate) fn with_vise() -> State {
    let mut state = State::new();
    world::seed(&mut state);
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    let mut h = Harness::builder().with_size(egui::Vec2::new(900.0, 1000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            crate::egui_app::fixture_library_dialog::window(ui.ctx(), st);
        },
        state,
    );
    h.run();
    h.run();
    h.get_by_label("Place").click();
    h.run();
    h.run();
    std::mem::take(h.state_mut())
}

/// [`with_vise`] and a face pass above the jaws of the vise (the demo's jaws stand 11 mm over the stock): its path is
/// clear of the vise. (The demo's contour cuts down the whole block beside the jaws and strikes the vise: that one
/// stays solid.)
pub(crate) fn with_vise_and_a_clear_pass() -> State {
    use camcraft_app::operation::{Height, OpParams, SrcRef};
    let mut state = with_vise();
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(55.0),
        cut_z: Height::fixed(44.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    state.pending.push_back(CommandKind::CreateOperation { name: "TopFace".into(), tool: "EM-0600-4FL".into(), src: SrcRef::Stock, params });
    state.pending.push_back(CommandKind::GenerateOperation("TopFace".into()));
    state.pending.push_back(CommandKind::Select(Some("TopFace".into())));
    state.settle();
    state.ui_target = crate::state::UiTarget::Operation("TopFace".into());
    state
}

fn vise_part(state: &State) -> Option<crate::viewport::GpuPart> {
    let scene = world::collect(state);
    let names: Vec<String> = camcraft_app::model::model_entities(&state.world).into_iter().map(|(n, _)| n).collect();
    let at = names.iter().position(|n| n.starts_with("Vise"))?;
    scene.parts.into_iter().nth(at)
}

#[test]
fn with_an_operation_selected_the_vise_is_drawn_faded_and_translucent() {
    let state = with_vise_and_a_clear_pass();
    assert!(super::operation(&state).is_some(), "the demo's operation is selected");
    let part = vise_part(&state).expect("the vise part");
    assert!(part.stock, "the vise draws in the translucent pass");
    assert!(!part.verts.is_empty() && part.classes.iter().all(|c| *c == FADED_CLASS));
    assert!(crate::viewport::is_overlay(&part), "after the stock, never replaced by the traced stock");
}

/// The demo's contour cuts down the whole block, beside the jaws: a replay of its path finds the vise in the way.
/// The vise stays solid, with its checked path.
#[test]
fn a_vise_that_the_selected_path_cuts_into_stays_solid() {
    let state = with_vise();
    assert!(super::operation(&state).is_some(), "the demo's operation is selected");
    let part = vise_part(&state).expect("the vise part");
    assert!(!part.stock && part.classes.is_empty(), "an opaque model part: the path strikes it");
}

#[test]
fn with_nothing_selected_the_vise_stays_opaque() {
    let mut state = with_vise();
    state.pending.push_back(CommandKind::Select(None));
    state.settle();
    state.ui_target = crate::state::UiTarget::None;
    assert!(super::operation(&state).is_none(), "no operation selected");
    let part = vise_part(&state).expect("the vise part");
    assert!(!part.stock && part.classes.is_empty(), "an opaque model part");
}
