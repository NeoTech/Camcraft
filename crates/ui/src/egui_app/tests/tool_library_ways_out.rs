//! Review of #8822 (#8275): no way out of the tool library drops an edit that
//! is not applied without a word. One table: from the open editor, from the
//! Holders page over it and from the form of a holder over it, each way out,
//! with typed numbers and with a picked holder. After each the edit stands,
//! or a question waits and Keep editing gives the edit back.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use super::super::tool_library_assembly::{holder, pick, reference, window};
use super::super::tool_library_editor::{H, click_window_button, draft, library_window, two_tools};
use super::super::*;
use super::{TOOL, keep_editing};
use crate::egui_app::tool_library_dialog::frame::{APPLY, BACK, CANCEL, CLOSE, CLOSE_WINDOW, DELETE, DUPLICATE};
use crate::egui_app::tool_library_dialog::item_actions;
use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, PAGES, holder_shelf};
use crate::state::{CommandKind, ComponentDraft, LibraryPage};

/// The number that the user typed and did not apply.
const TYPED: f64 = 6.125;
const PICK: &str = "BT30 ER20";

type Way = (&'static str, fn(&mut H));

fn esc(h: &mut H) {
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
}

/// The cross of the title row, and the Close of a list page's footer: a list
/// page has both under one name.
fn cross(h: &mut H) {
    close(h, CLOSE_WINDOW, |a, b| a < b);
}

fn footer_close(h: &mut H) {
    close(h, CLOSE, |a, b| a > b);
}

fn close(h: &mut H, label: &str, before: fn(f32, f32) -> bool) {
    let window = library_window(h);
    let found = window.query_all_by_role_and_label(egui::accesskit::Role::Button, label);
    let node = found.reduce(|a, b| if before(b.rect().top(), a.rect().top()) { b } else { a });
    node.unwrap_or_else(|| panic!("a button {label}")).click();
    h.run_steps(3);
}

fn other_tool(h: &H) -> String {
    h.state().state.tool_names().into_iter().find(|n| n != TOOL).unwrap_or_else(|| panic!("a second tool"))
}

fn ribbon(h: &mut H) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Tools").click_accesskit();
    h.run_steps(3);
}

fn undo(h: &mut H) {
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
}

fn redo(h: &mut H) {
    undo(h);
    crate::actions::redo(&mut h.state_mut().state);
    h.run_steps(3);
}

/// Another tool comes into the document: Import and the assistant do that.
fn tool_comes_in(h: &mut H) {
    let st = &h.state().state;
    let next = camcraft_app::tools::catalog().into_iter().find(|(n, t)| {
        model::find_by_name(&st.world, n).is_none() && crate::machine_modes::tool_kind_offered(&st.world, t.kind)
    });
    let (name, tool) = next.unwrap_or_else(|| panic!("the catalog has a third tool"));
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: name.to_owned(), tool });
    h.run_steps(3);
}

/// A new document opens beside this one, and the user comes back to it.
fn new_document_and_back(h: &mut H) {
    let here = h.state().state.document_id();
    crate::actions::new_document(&mut h.state_mut().state);
    h.run_steps(3);
    assert_ne!(h.state().state.document_id(), here, "a new document opens beside this one");
    crate::actions::activate_document(&mut h.state_mut().state, here);
    h.run_steps(3);
}

fn from_properties(h: &mut H) {
    let other = other_tool(h);
    crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, &other, None);
    h.run_steps(3);
}

/// The ways out that each page of the window has.
const EACH_PAGE: [Way; 9] = [
    ("page This document", |h| click_window_button(h, PAGES[0])),
    ("page Library", |h| click_window_button(h, PAGES[1])),
    ("page Holders", |h| click_window_button(h, HOLDERS_PAGE)),
    ("the cross", cross),
    ("Esc", esc),
    ("the Tools button of the ribbon", ribbon),
    ("another tool from Properties", from_properties),
    ("a tool that comes in", tool_comes_in),
    ("a new document", new_document_and_back),
];

const HISTORY: [Way; 2] = [("undo of another command", undo), ("redo of another command", redo)];

const EDITOR: [Way; 5] = [
    ("List", |h| click_window_button(h, BACK)),
    ("Cancel", |h| click_window_button(h, CANCEL)),
    ("Duplicate", |h| click_window_button(h, DUPLICATE)),
    ("Delete", |h| click_window_button(h, DELETE)),
    ("another tool in the rail", |h| {
        let other = other_tool(h);
        library_window(h).get_by_role_and_label(egui::accesskit::Role::Button, &other).click_accesskit();
        h.run_steps(3);
    }),
];

const HOLDERS: [Way; 6] = [
    ("Close", footer_close),
    ("another holder", |h| {
        h.state_mut().state.open_holder_in_library(Some("BT40 ER32"));
        h.run_steps(3);
    }),
    ("New holder", |h| click_window_button(h, holder_shelf::NEW_HOLDER)),
    ("Duplicate a holder", |h| {
        h.state_mut().state.open_holder_in_library(Some("BT40 ER32"));
        h.run_steps(3);
        click_window_button(h, item_actions::DUPLICATE);
    }),
    ("Remove a holder", |h| {
        click_window_button(h, holder_shelf::NEW_HOLDER);
        click_window_button(h, CANCEL);
        let id = camcraft_app::tool_assembly::components(&h.state().state.world).last().map(|r| r.component.id().to_owned());
        let id = id.unwrap_or_else(|| panic!("the new holder"));
        h.state_mut().state.queue_component(crate::state::ComponentAction::DeleteFromDocument { id });
        h.run_steps(3);
    }),
    ("undo of a new holder", |h| {
        click_window_button(h, holder_shelf::NEW_HOLDER);
        undo(h);
    }),
];

const FORM: [Way; 2] = [("List", |h| click_window_button(h, BACK)), ("Cancel", |h| click_window_button(h, CANCEL))];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edit {
    Numbers,
    Holder,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    Editor,
    Holders,
    Form,
}

/// The editor with `edit` in it, and the page `from` over it.
fn at(from: From, edit: Edit) -> H {
    let mut h = window();
    two_tools(&mut h);
    match edit {
        Edit::Numbers => draft(&mut h).diameter = TYPED,
        Edit::Holder => pick(&mut h, PICK),
    }
    h.run_steps(2);
    if from != From::Editor {
        click_window_button(&mut h, HOLDERS_PAGE);
    }
    if from == From::Form {
        click_window_button(&mut h, holder_shelf::NEW_HOLDER);
        assert!(form(&h).is_some(), "the form of the new holder is open");
    }
    assert!(stands(&mut h, edit), "{from:?}: the {edit:?} edit stands before the way out");
    h
}

fn form(h: &H) -> Option<&ComponentDraft> {
    h.state().state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref())
}

/// A question of the window waits for its answer.
fn asks(h: &H) -> bool {
    h.state().state.tool_library.as_ref().is_some_and(|v| v.leave_ask.is_some() || v.tool_delete_ask.is_some())
}

/// The edit is in the editor of its tool, not applied.
fn stands(h: &mut H, edit: Edit) -> bool {
    let open = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()) == Some(TOOL);
    open && match edit {
        Edit::Numbers => draft(h).diameter == TYPED,
        Edit::Holder => holder(h).library.as_deref() == Some(PICK) && reference(h, TOOL).is_none(),
    }
}

fn walk(from: From, ways: impl Iterator<Item = &'static Way>) {
    let mut gone = Vec::new();
    for (name, way) in ways {
        for edit in [Edit::Numbers, Edit::Holder] {
            let mut h = at(from, edit);
            way(&mut h);
            let asked = asks(&h);
            if asked && h.query_by_label(super::KEEP).is_some() {
                keep_editing(&mut h);
            } else if asked {
                esc(&mut h);
            }
            if !stands(&mut h, edit) || asks(&h) {
                gone.push(format!("{name} with {edit:?} (asked: {asked}, status: {})", *h.state().state.status));
            }
        }
    }
    assert!(gone.is_empty(), "from {from:?} the edit is gone after: {gone:#?}");
}

#[test]
fn no_way_out_of_the_editor_drops_an_edit_without_a_word() {
    walk(From::Editor, EACH_PAGE.iter().chain(&HISTORY).chain(&EDITOR));
}

#[test]
fn no_way_out_of_the_holders_page_drops_an_edit_without_a_word() {
    walk(From::Holders, EACH_PAGE.iter().chain(&HISTORY).chain(&HOLDERS));
}

#[test]
fn no_way_out_of_a_holder_form_drops_an_edit_without_a_word() {
    walk(From::Form, EACH_PAGE.iter().chain(&FORM));
}

/// The two tool pages cannot stand over an open editor: the way there asks,
/// and Discard shows the list with nothing stored.
#[test]
fn a_tool_page_opens_only_after_the_answer() {
    for page in [PAGES[0], PAGES[1]] {
        let mut h = at(From::Holders, Edit::Holder);
        click_window_button(&mut h, page);
        assert!(asks(&h), "{page} asks");
        assert_eq!(h.state().state.tool_library.as_ref().map(|v| v.page), Some(LibraryPage::Tools), "the question stands over the editor");
        super::discard(&mut h);
        let v = h.state().state.tool_library.as_ref();
        assert!(v.is_some_and(|v| v.open_tool().is_none() && v.component_edit.is_none()), "{page}: Discard shows the list");
        assert_eq!(reference(&h, TOOL), None, "nothing was stored");
    }
}

/// The form of a holder asks for its own edits; only Cancel drops them.
#[test]
fn the_form_of_a_holder_asks_for_its_own_edits() {
    const NEW: &str = "Typed holder";
    let ways: [Way; 5] = [
        ("List", |h| click_window_button(h, BACK)),
        ("page This document", |h| click_window_button(h, PAGES[0])),
        ("page Library", |h| click_window_button(h, PAGES[1])),
        ("page Holders", |h| click_window_button(h, HOLDERS_PAGE)),
        ("the cross", cross),
    ];
    for (name, way) in &ways {
        let mut h = shell_harness();
        h.run_steps(2);
        ribbon(&mut h);
        click_window_button(&mut h, HOLDERS_PAGE);
        click_window_button(&mut h, holder_shelf::NEW_HOLDER);
        if let Some(d) = h.state_mut().state.tool_library.as_mut().and_then(|v| v.component_edit.as_mut()) {
            d.name = NEW.to_owned();
        }
        h.run_steps(2);
        way(&mut h);
        assert!(asks(&h), "{name} asks while the form has changes");
        assert!(h.query_by_label(&format!("Discard {NEW}")).is_some(), "{name}: the question names the holder");
        keep_editing(&mut h);
        assert_eq!(form(&h).map(|d| d.name.as_str()), Some(NEW), "{name}: Keep editing keeps the form");
        way(&mut h);
        h.get_by_label(&format!("Discard {NEW}")).click();
        h.run_steps(3);
        assert!(form(&h).is_none(), "{name}: Discard closes the form");
    }
}

/// A command that changes the open tool itself reads the form again. An edit
/// that goes with it is named in the status line; Apply is no such case.
#[test]
fn a_command_on_the_open_tool_names_the_edit_that_it_takes() {
    let mut h = at(From::Editor, Edit::Numbers);
    click_window_button(&mut h, APPLY);
    assert!(!h.state().state.status.contains("replaced its unapplied edits"), "Apply took the edit in: {}", *h.state().state.status);
    draft(&mut h).diameter = TYPED + 1.0;
    h.run_steps(2);
    undo(&mut h);
    assert!(draft(&mut h).diameter < TYPED, "the form follows the undo");
    let status = h.state().state.status.to_string();
    assert!(status.contains("EM-0600-4FL changed, which replaced its unapplied edits in the tool form"), "{status}");
}
