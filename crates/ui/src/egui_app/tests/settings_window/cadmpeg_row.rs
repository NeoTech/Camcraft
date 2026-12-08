//! #1876: the "cadmpeg program" row in Settings > Tools and import. A path
//! that the converter can start is kept in `prefs.json` at once; a relative
//! path and a path that is no program are refused by name and change
//! nothing; an empty field clears the path (PATH is searched again).
//! Provenance: our own tests over our own window; no vendor material.

use egui::{Event, Key, Modifiers};

use super::*;

const ROW: &str = "cadmpeg program";

/// Select the field's text, type `text` and press Enter.
fn enter(h: &mut H, text: &str) {
    h.get_by_role_and_label(Role::TextInput, ROW).click();
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    if text.is_empty() {
        h.input_mut().events.push(Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    } else {
        h.get_by_role_and_label(Role::TextInput, ROW).type_text(text);
    }
    h.run();
    h.input_mut().events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn the_cadmpeg_path_row_keeps_refuses_and_clears() {
    let dir = temp_dir("cadmpeg-row");
    let file = dir.join(prefs::FILE_NAME);
    let program = dir.join("cadmpeg-test-program");
    std::fs::write(&program, b"#!/bin/sh\n").expect("write the stand-in program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("make it runnable");
    }
    let program = program.to_string_lossy().into_owned();
    let mut h = open_on(&dir, Section::Tools);
    let dirty = h.state().state.history.is_dirty();

    enter(&mut h, &program);
    assert_eq!(prefs::load(&file).0.cadmpeg_path.as_deref(), Some(program.as_str()), "kept at once: {}", h.state().state.status);

    enter(&mut h, "bin/cadmpeg");
    let said = h.state().state.status.clone();
    assert!(said.contains("must be absolute"), "{said}");
    assert_eq!(prefs::load(&file).0.cadmpeg_path.as_deref(), Some(program.as_str()), "a refusal keeps the path");

    let gone = dir.join("no-such-program").to_string_lossy().into_owned();
    enter(&mut h, &gone);
    let said = h.state().state.status.clone();
    assert!(said.contains("no-such-program") && said.contains("not a program file"), "{said}");
    assert_eq!(prefs::load(&file).0.cadmpeg_path.as_deref(), Some(program.as_str()), "a refusal keeps the path");

    enter(&mut h, "");
    assert_eq!(prefs::load(&file).0.cadmpeg_path, None, "an empty field clears the path: {}", h.state().state.status);
    assert_eq!(h.state().state.history.is_dirty(), dirty, "a setting is not an unsaved change");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}
