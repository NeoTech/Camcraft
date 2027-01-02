//! #10170: the card of the chat shows the question that a yes answers, with the name of each fixture, and the
//! Allow counts for that question only.
//! Gate map: covers ui::egui_app::ai_chat (panel, state), app::mcp::live_answers.
//! Provenance: our own tests over our own shell; no external SDKs or vendor material.

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, ActivateSetup, CreateSetup, InsertAccessory};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use serde_json::Value;

use super::super::super::ai_chat::TransportOutput;
use super::{ScriptedTransport, blank_harness, pump_until_confirm, pump_until_idle, seed_postable_face_job, select_provider, submit_prompt, toggle_ai_chat_via_view_door};
use crate::state::State;

/// A post of Setup2 in the block that Setup1 faces.
fn a_post(st: &mut State, x: f64) {
    let (w, h) = (&st.world, &mut st.history);
    let post = Accessory::Block { length: 10.0, width: 10.0, height: 20.0 };
    let place = AccessoryPlacement::At(Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() });
    h.execute(w, InsertAccessory::new(w, &post, Some("Setup2"), place).expect("the post"));
    st.doc_version += 1;
}

#[test]
fn an_allow_is_a_yes_for_the_fixtures_on_the_card_only() {
    for changed in [false, true] {
        let mut h = blank_harness();
        h.run();
        seed_postable_face_job(&mut h);
        let st = &mut h.state_mut().state;
        for name in ["Setup1", "Setup2"] {
            if camcraft_app::setup::def_of(&st.world, name).is_none() {
                st.history.execute(&st.world, CreateSetup::new(&st.world, Some(name), None).expect(name));
            }
        }
        st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("Setup1")).expect("activate"));
        a_post(st, 0.0);
        toggle_ai_chat_via_view_door(&mut h);
        select_provider(&mut h, "Local Prompt-JSON");
        let say = |text: &str| Ok(TransportOutput::AssistantResponse { text: text.to_owned(), envelope: Value::Null, fallback_override: None });
        let call = "```json\n{\"tool\":\"confirm_fixtures_off\",\"arguments\":{\"setup\":\"Setup1\",\"off\":true}}\n```";
        h.state_mut().state.ai_chat.set_transport(ScriptedTransport::new(vec![say(call), say("Done.")]));
        submit_prompt(&mut h, "The fixtures are off");
        pump_until_confirm(&mut h);
        let card = "Your yes answers: These fixtures of other setups stand where Setup1 cuts, or close to it: '";
        assert!(h.query_all_by_label_contains(card).next().is_some(), "the card names them");
        if changed {
            a_post(&mut h.state_mut().state, 15.0);
            h.run_steps(3);
        }
        h.get_by_role_and_label(Role::Button, "Allow").click();
        pump_until_idle(&mut h);
        let stored = camcraft_app::setup::def_of(&h.state().state.world, "Setup1").expect("Setup1").fixtures_off;
        assert_eq!(stored.map(|m| m.len()), (!changed).then_some(1), "another post after the card: {changed}");
    }
}
