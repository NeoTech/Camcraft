//! The words that SolidCraft's kit reads by id: the view compass's hover
//! text (#5963) and (#5953) the report card's Delete / Report / Copy
//! details and the viewport status's close and details buttons, and
//! (#5957) the Settings window's search field, its empty result, Restore
//! page defaults and the title bar's close button. This is
//! the shell's one catalog list: the kit keeps only the first list
//! installed, so every id the shell's kit widgets read is here. The kit has no text of its own for them (its host
//! installs the catalog), so without one a button reads its id. #5958: the
//! close button of the kit `Window`'s title row (`ui.close`: the Post
//! dialog, the tool library). #10280: the panel host's `ui.panel_host.*` ids
//! (card buttons and menu, resize handles, scrollbars, refused layout steps).
//! CamCraft installs a small English catalog of its own words. The kit
//! draws a Delete button on its report card and a close button on its
//! status pill and lets a host neither hide nor disable them; an issue
//! cannot be deleted or cleared, so those two ids say so in words (the
//! name a screen reader hears and the hover), and the status line says it
//! again on a click (`issues_card::draw_row`, `workspace::issues_fold`).
//! Provenance: our own words for the ids that the kit's public API asks
//! for; no SolidCraft catalog text copied.

use solidcraft_ui_text::Catalog;

/// The word of the kit window's close button (`ui.close`, #5958): its
/// AccessKit name. The tests find the button by it.
#[cfg(test)]
pub(crate) const KIT_CLOSE: &str = "Close";

/// The ids the view compass, the Issues card, its pill, the kit window's
/// title row, the Settings window and the panel host ask for.
const ENGLISH: &str = r#"{
  "ui.view_compass_tip": "View from {axis}. Click again to reverse. Drag to orbit.",
  "ui.delete": "Delete - not available for issues",
  "ui.crash_card.report": "Report",
  "ui.crash_card.copy_details": "Copy details",
  "ui.viewport_status_clear": "{name} cannot be cleared",
  "ui.viewport_status_clear_hint": "Issues go when their cause is fixed",
  "ui.viewport_status_key": "Details of {name}",
  "prefs.search": "Search settings",
  "prefs.search_empty": "No setting matches",
  "prefs.restore_page_defaults": "Restore page defaults",
  "ui.close": "Close",
  "ui.panel_host.bottom": "Move to the bottom",
  "ui.panel_host.close": "Close panel",
  "ui.panel_host.collapse": "Collapse panel",
  "ui.panel_host.expand": "Expand panel",
  "ui.panel_host.floating": "Float panel",
  "ui.panel_host.focus": "Focus panel",
  "ui.panel_host.focus_target": "Focus {title}",
  "ui.panel_host.header": "Panel header",
  "ui.panel_host.join": "Join as tabs",
  "ui.panel_host.join_target": "Join {title} as a tab",
  "ui.panel_host.left": "Move to the left",
  "ui.panel_host.menu": "Panel actions",
  "ui.panel_host.move_tab_bottom": "Move this tab to the bottom",
  "ui.panel_host.move_tab_floating": "Float this tab",
  "ui.panel_host.move_tab_left": "Move this tab to the left",
  "ui.panel_host.move_tab_right": "Move this tab to the right",
  "ui.panel_host.overflow": "More panels",
  "ui.panel_host.popout": "Move to its own window",
  "ui.panel_host.reset_height": "Reset the height",
  "ui.panel_host.resize": "Drag to change the size of the panel",
  "ui.panel_host.resize_bottom": "Drag to change the bottom edge",
  "ui.panel_host.resize_bottom_left": "Drag to change the bottom left corner",
  "ui.panel_host.resize_left": "Drag to change the left edge",
  "ui.panel_host.resize_right": "Drag to change the right edge",
  "ui.panel_host.resize_top": "Drag to change the top edge",
  "ui.panel_host.resize_top_left": "Drag to change the top left corner",
  "ui.panel_host.resize_top_right": "Drag to change the top right corner",
  "ui.panel_host.right": "Move to the right",
  "ui.panel_host.rule.availability": "That panel is not available now",
  "ui.panel_host.rule.bounds": "A panel cannot take that size",
  "ui.panel_host.rule.capability": "This window cannot do that",
  "ui.panel_host.rule.collection_limit": "That is more than the panel layout can hold",
  "ui.panel_host.rule.duplicate_id": "Two parts of the panel layout have the same name",
  "ui.panel_host.rule.exactly_once": "Each open panel must be in the layout exactly one time",
  "ui.panel_host.rule.feature_disabled": "This panel does not allow that",
  "ui.panel_host.rule.id": "A name in the panel layout is not valid",
  "ui.panel_host.rule.incompatible_tabs": "The size limits of these panels do not fit together",
  "ui.panel_host.rule.lifecycle": "A panel cannot close and change in the same step",
  "ui.panel_host.rule.missing_target": "That place in the layout is no longer there",
  "ui.panel_host.rule.no_space": "There is not enough room for that",
  "ui.panel_host.rule.pin_conflict": "Two pinned panels want the same edge",
  "ui.panel_host.rule.pin_order": "A pinned panel must stay at the outer edge",
  "ui.panel_host.rule.placement": "The panel cannot go there",
  "ui.panel_host.rule.revision": "The panel layout changed meanwhile. Try again",
  "ui.panel_host.rule.schema": "The panel layout cannot be read or written",
  "ui.panel_host.rule.version": "This version of the panel layout is not supported",
  "ui.panel_host.sash": "Drag to share the space between the panels",
  "ui.panel_host.scroll_horizontal": "Scroll the panels sideways",
  "ui.panel_host.scroll_vertical": "Scroll the panels up and down",
  "ui.panel_host.surface": "Panel",
  "ui.panel_host.tab": "Panel tab",
  "ui.panel_host.tabs": "More tabs"
}"#;

static EN: Catalog = Catalog::new("en", "English", ENGLISH);
static CATALOGS: [&Catalog; 1] = [&EN];

/// Install the catalog before the kit reads its first message. The kit's
/// install is process-wide and keeps the first list.
pub(crate) fn ensure_installed() {
    solidcraft_ui_text::install(&CATALOGS);
}

#[cfg(test)]
mod tests {
    /// Every id that the shell's kit widgets draw (the compass tip, the
    /// report card's buttons, the status pill's buttons, the panel host)
    /// reads as words, not as its id: one list holds them all.
    #[test]
    fn every_kit_id_we_draw_reads_as_a_word() {
        super::ensure_installed();
        for id in [
            "ui.view_compass_tip",
            "ui.delete",
            "ui.crash_card.report",
            "ui.crash_card.copy_details",
            "ui.viewport_status_clear",
            "ui.viewport_status_clear_hint",
            "ui.viewport_status_key",
            "prefs.search",
            "prefs.search_empty",
            "prefs.restore_page_defaults",
            "ui.close",
            "ui.panel_host.bottom",
            "ui.panel_host.close",
            "ui.panel_host.collapse",
            "ui.panel_host.expand",
            "ui.panel_host.floating",
            "ui.panel_host.focus",
            "ui.panel_host.focus_target",
            "ui.panel_host.header",
            "ui.panel_host.join",
            "ui.panel_host.join_target",
            "ui.panel_host.left",
            "ui.panel_host.menu",
            "ui.panel_host.move_tab_bottom",
            "ui.panel_host.move_tab_floating",
            "ui.panel_host.move_tab_left",
            "ui.panel_host.move_tab_right",
            "ui.panel_host.overflow",
            "ui.panel_host.popout",
            "ui.panel_host.reset_height",
            "ui.panel_host.resize",
            "ui.panel_host.resize_bottom",
            "ui.panel_host.resize_bottom_left",
            "ui.panel_host.resize_left",
            "ui.panel_host.resize_right",
            "ui.panel_host.resize_top",
            "ui.panel_host.resize_top_left",
            "ui.panel_host.resize_top_right",
            "ui.panel_host.right",
            "ui.panel_host.rule.availability",
            "ui.panel_host.rule.bounds",
            "ui.panel_host.rule.capability",
            "ui.panel_host.rule.collection_limit",
            "ui.panel_host.rule.duplicate_id",
            "ui.panel_host.rule.exactly_once",
            "ui.panel_host.rule.feature_disabled",
            "ui.panel_host.rule.id",
            "ui.panel_host.rule.incompatible_tabs",
            "ui.panel_host.rule.lifecycle",
            "ui.panel_host.rule.missing_target",
            "ui.panel_host.rule.no_space",
            "ui.panel_host.rule.pin_conflict",
            "ui.panel_host.rule.pin_order",
            "ui.panel_host.rule.placement",
            "ui.panel_host.rule.revision",
            "ui.panel_host.rule.schema",
            "ui.panel_host.rule.version",
            "ui.panel_host.sash",
            "ui.panel_host.scroll_horizontal",
            "ui.panel_host.scroll_vertical",
            "ui.panel_host.surface",
            "ui.panel_host.tab",
            "ui.panel_host.tabs",
        ] {
            let text = solidcraft_ui_text::format(id, &[("name", "Issues"), ("axis", "Z"), ("title", "Browser")]);
            assert!(!text.is_empty() && text != id && !text.starts_with("ui."), "{id} reads as its id: {text}");
            assert!(!text.contains('{'), "{id} keeps a placeholder: {text}");
        }
    }

    #[test]
    fn the_kit_reads_our_words_for_its_ids() {
        super::ensure_installed();
        assert_eq!(solidcraft_ui_text::tr_by_id("ui.close"), super::KIT_CLOSE);
        assert_eq!(solidcraft_ui_text::tr_by_id("ui.crash_card.report"), "Report");
        assert_eq!(solidcraft_ui_text::tr_by_id("ui.delete"), "Delete - not available for issues");
        assert_eq!(solidcraft_ui_text::format("ui.viewport_status_clear", &[("name", "Issues")]), "Issues cannot be cleared");
        let hint = solidcraft_ui_text::format("ui.viewport_status_clear_hint", &[("name", "Issues")]);
        assert!(!hint.contains("Esc"), "no key is wired: {hint}");
    }
}
