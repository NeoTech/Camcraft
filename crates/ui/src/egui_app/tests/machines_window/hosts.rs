//! #6570: the hover words of the primary action in the Machines window.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and ui::egui_app::machines_pane.

use super::*;
use crate::egui_app::machines_pane::CANNOT_ASSIGN;
use crate::shortcut_keys::chord;

/// The words that the last frame painted.
fn painted(h: &H) -> Vec<String> {
    let (mut texts, mut todo) = (Vec::new(), h.output().shapes.iter().map(|s| s.shape.clone()).collect::<Vec<_>>());
    while let Some(s) = todo.pop() {
        match s {
            egui::Shape::Vec(v) => todo.extend(v),
            egui::Shape::Text(t) => texts.push(t.galley.text().to_owned()),
            _ => {}
        }
    }
    texts
}

/// Hover the button `label` and read whether `words` show.
fn hover_shows(h: &mut H, label: &str, words: &str) {
    let at = h.get_by_role_and_label(Role::Button, label).rect().center();
    h.input_mut().events.push(Event::PointerMoved(at + Vec2::new(3.0, 0.0)));
    h.run_steps(2);
    h.input_mut().events.push(Event::PointerMoved(at));
    h.run_steps(90);
    let texts = painted(h);
    assert!(texts.iter().any(|t| t == words), "{label}: {words:?} not in the hover");
    h.input_mut().events.push(Event::PointerMoved(egui::pos2(2.0, 2.0)));
    h.run_steps(30);
    let texts = painted(h);
    assert!(words.starts_with("Cannot") || !texts.iter().any(|t| t == words), "{words:?} shows on the hover only");
}

/// The primary action says on hover why it is shut, or that an undo takes it
/// back.
#[test]
fn the_primary_action_says_its_reason_or_its_undo_on_hover() {
    let undo = format!("Make this the setup's machine ({} undoes it)", chord("Z"));
    {
        let mut h = library_page();
        open_groups(&mut h);
        let done = h.state().state.history.done_len();
        hover_shows(&mut h, "Use for Setup1", library::PICK_FIRST);
        click_machine(&mut h, "Lathe");
        hover_shows(&mut h, "Use for Setup1", &undo);
        // The hover layer does not take the click.
        let at = h.get_by_role_and_label(Role::Button, "Use for Setup1").rect().center();
        click_steps(&mut h, at);
        assert_eq!(mounted(&h), camcraft_app::posting::builtin_path("Lathe"), "the window");
        hover_shows(&mut h, "Use for Setup1", "Cannot assign: it is already this setup's machine");
        click_steps(&mut h, at);
        assert_eq!(h.state().state.history.done_len(), done + 1, "one mount, and a shut button takes no click");
    }
}

/// While a draft has the detail's place, the reason that shuts the action
/// stays in view with the name of the machine it is about.
#[test]
fn the_reason_stays_in_view_while_a_draft_is_open() {
    let dir = user_dir("library_reason");
    std::fs::write(dir.join("broken.mch"), "{}").expect("write");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    open_groups(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    click_machine(&mut h, "Lathe");
    act(&mut h, "Duplicate");
    h.get_by_label("Close editor");
    h.get_by_label("Lathe - Cannot assign: it is already this setup's machine");
    let bad = h.state().state.machines_pane.list.as_ref().and_then(|l| l.iter().find(|e| !e.is_valid()).cloned()).expect("listed");
    click_label(&mut h, &row_label(&bad));
    h.get_by_label(&format!("{} - {CANNOT_ASSIGN}", bad.name));
    // The folder of a broken file is a machine of the user's own, so the page
    // opened on "Favourites" (#7699): "All" shows the shipped machines again.
    act(&mut h, "All");
    click_machine(&mut h, "Haas DM-1");
    assert_eq!(h.query_all_by_label_contains("Cannot assign").count(), 0, "nothing shuts it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The detail card names where the machine comes from: shipped, or a file.
#[test]
fn the_detail_names_the_source() {
    let mut h = library_page();
    click_machine(&mut h, "Haas DM-1");
    h.get_by_label("built-in");
}

/// While a draft has the detail's place, the footer is the editor's (Save
/// machine, Save machine as..., Close editor); "Use for" comes back with the
/// detail card.
#[test]
fn the_footer_is_the_editors_while_a_draft_is_open() {
    let mut h = library_at(Vec2::new(1280.0, 720.0), None);
    open_groups(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    click_machine(&mut h, "Lathe");
    act(&mut h, "Duplicate");
    for label in ["Save machine", "Save machine as...", "Close editor"] {
        assert_eq!(h.query_all_by_role_and_label(Role::Button, label).count(), 1, "{label} stands once");
    }
    assert!(h.query_by_role_and_label(Role::Button, "Use for Setup1").is_none());
    act(&mut h, "Close editor");
    if h.query_by_label("Discard edits").is_some() {
        act(&mut h, "Discard edits");
    }
    assert!(h.state().state.machines_pane.editor.is_none(), "it closes");
}

/// Save as gives the machine the typed name, so the copy is not in the list
/// under the name of the shipped one. A name typed in the Model field stays,
/// and an accepted file name reads as Duplicate's: "<name> copy".
#[test]
fn save_as_names_the_machine_and_never_replaces_a_typed_name() {
    use super::super::machines_edit::read_json;
    for (model, file, want) in [(None, Some("shop-haas"), "shop-haas"), (Some("Shop mill"), Some("shop-2"), "Shop mill"), (None, None, "Haas DM-1 copy")] {
        let dir = user_dir("save_as_name");
        let mut h = library_at(Vec2::new(1366.0, 768.0), Some(dir.clone()));
        open_groups(&mut h);
        click_machine(&mut h, "Haas DM-1");
        act(&mut h, "Edit machine");
        if let Some(text) = model {
            type_into(&mut h, "Model", text);
        }
        act(&mut h, "Save machine as...");
        if let Some(text) = file {
            type_into(&mut h, "File name", text);
        }
        act(&mut h, "Write file");
        let files: Vec<_> = std::fs::read_dir(&dir).expect("folder").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mch")).collect();
        assert_eq!(files.len(), 1, "{want}: {files:?}");
        // The file spells the shipped name in capitals: the words are the same.
        assert_eq!(read_json(&files[0]).pointer("/general/model").and_then(|v| v.as_str()).map(str::to_lowercase), Some(want.to_lowercase()));
        let names: Vec<String> = h.state().state.machines_pane.list.iter().flat_map(|l| l.iter().map(|e| e.name.clone())).collect();
        assert_eq!(names.iter().filter(|n| n.eq_ignore_ascii_case("Haas DM-1")).count(), 1, "{want}: the shipped one stays, once");
        assert!(names.iter().any(|n| n.eq_ignore_ascii_case(want)), "{want} is in the list");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A file name that is taken asks first; a save that writes nothing keeps the name.
#[test]
fn a_save_as_that_writes_nothing_keeps_the_name() {
    let dir = user_dir("save_as_taken");
    std::fs::write(dir.join("taken.mch"), "{}").expect("write");
    let mut h = library_at(Vec2::new(1366.0, 768.0), Some(dir.clone()));
    open_groups(&mut h);
    // A folder with a broken file opens the page on Favourites (#7699).
    act(&mut h, "All");
    click_machine(&mut h, "Haas DM-1");
    act(&mut h, "Edit machine");
    act(&mut h, "Save machine as...");
    type_into(&mut h, "File name", "taken");
    act(&mut h, "Write file");
    let model = |h: &H| h.state().state.machines_pane.editor.as_ref().map(|e| e.draft.model());
    assert_eq!(model(&h).map(|m| m.to_lowercase()).as_deref(), Some("haas dm-1"));
    assert_eq!(std::fs::read_to_string(dir.join("taken.mch")).ok().as_deref(), Some("{}"), "nothing was written");
    act(&mut h, "Replace file");
    let written = super::super::machines_edit::read_json(&dir.join("taken.mch"));
    assert_eq!(written.pointer("/general/model").and_then(|v| v.as_str()), Some("taken"), "the replaced file names the machine; draft: {:?}, status: {:?}, prompt: {:?}", model(&h), h.state().state.machines_pane.editor.as_ref().and_then(|e| e.status.clone()), h.state().state.machines_pane.editor.as_ref().map(|e| e.prompt.clone()));
    let _ = std::fs::remove_dir_all(&dir);
}
