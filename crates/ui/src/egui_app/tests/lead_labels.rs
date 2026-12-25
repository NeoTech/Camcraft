//! #8812: the 2D Contour lead drop-downs use the rotary lead words; the
//! stored names stay.
//! Gate map: covers ui::egui_app::fields::LEADS and
//! ui::egui_app::approach_page (Lead out list).
//! Provenance: our own regression contract (issue #8812, rule 6 of #8079).

use camcraft_app::machining2d::Lead;
use camcraft_app::operation::OpParams;
use camcraft_app::project::LeadDto;

use super::contour_page::contour;
use crate::egui_app::op_page;
use crate::egui_app::op_tabs::SEC_LEADS;

#[test]
fn the_lead_in_list_reads_the_rotary_words_in_the_stored_order() {
    assert_eq!(
        super::super::fields::LEADS,
        ["None", "Tangent line", "Tangent arc", "Half circle", "Perpendicular"],
        "index 1..3 stay Linear, Arc, Tangential: only the words change"
    );
}

#[test]
fn the_lead_out_list_reads_the_same_words() {
    assert_eq!(
        super::super::approach_page::LEAD_OUTS,
        ["Same as lead-in", "None", "Tangent line", "Tangent arc", "Half circle", "Perpendicular"]
    );
}

#[test]
fn the_stored_lead_names_are_unchanged() {
    for (dto, json) in [
        (LeadDto::Linear { length: 8.0 }, r#"{"linear":{"length":8.0}}"#),
        (LeadDto::Arc { radius: 5.0 }, r#"{"arc":{"radius":5.0}}"#),
        (LeadDto::Tangential { radius: 5.0 }, r#"{"tangential":{"radius":5.0}}"#),
    ] {
        assert_eq!(serde_json::to_string(&dto).expect("serialises"), json, "a saved project keeps its tag");
        let back: LeadDto = serde_json::from_str(json).expect("a project saved before the rename loads");
        assert_eq!(back, dto);
    }
}

#[test]
fn the_folded_leads_summary_reads_the_same_words() {
    let mut h = contour();
    for (lead, want) in [
        (Lead::Linear { length: 8.0 }, "Tangent line"),
        (Lead::Arc { radius: 5.0 }, "Tangent arc"),
        (Lead::Tangential { radius: 5.0 }, "Half circle"),
    ] {
        let OpParams::Contour { lead: slot, .. } = &mut h.state_mut().state.op_ui.params else { panic!("a Contour draft") };
        *slot = lead;
        let got = op_page::group_summary(&h.state().state, SEC_LEADS);
        assert!(got.starts_with(want), "{lead:?}: {got}");
    }
}
