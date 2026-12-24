//! #8278: the "Shared library folder" row of the Tools and import page, as
//! it is drawn with no folder set: its label, the line that says so and
//! the pick button; "Default folders" has nothing to put back. What the
//! folder does (each library reads and writes there, a restart keeps it,
//! Cancel takes it back) is pinned in `crates/ui/tests/shared_library_folder.rs`,
//! a binary of its own, because the folder is a setting of the process.
//! Provenance: our own test over our own row; no vendor material.

use super::*;
use crate::egui_app::settings_moved::shared_library::{CHOOSE, DEFAULT_FOLDERS, HELP, NOT_SET, SHARED_LIBRARY};

#[test]
fn the_shared_library_row_says_that_no_folder_is_set_and_offers_the_pick() {
    let dir = temp_dir("shared-library-row");
    let h = open_on(&dir, Section::Tools);
    assert!(h.query_by_label(SHARED_LIBRARY).is_some(), "the row's label shows");
    assert!(h.query_by_label(NOT_SET).is_some(), "no folder is set");
    assert!(h.query_by_label(CHOOSE).is_some(), "the pick is offered");
    assert!(h.query_by_label(DEFAULT_FOLDERS).is_none(), "there is nothing to put back");
}

/// The row's help says the two things that the row itself does not show:
/// no library is copied to the new folder, and the posts of the folder are
/// for the MCP tools - the post library of the Post process window lists
/// the installed posts. The window's name is read from its title.
#[test]
fn the_help_of_the_row_says_that_nothing_is_copied_and_who_reads_the_posts() {
    assert!(HELP.contains("Nothing is copied or moved"), "{HELP}");
    assert!(HELP.contains("stay in their old folders"), "{HELP}");
    assert!(HELP.contains("posts in this folder are for the MCP tools"), "{HELP}");
    let window = crate::egui_app::post_process_window::TITLE;
    assert!(HELP.contains(&format!("the post library of the {window} window lists the installed posts")), "{HELP}");
    let guide = include_str!("../../../../../../docs/user-guide/start-options.md");
    let guide = guide.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(guide.contains("The posts in the shared folder are for the MCP tools"), "the guide says the same");
    assert!(guide.contains(&format!("The post library of the **{window}** window lists the installed posts")), "the guide says the same");
}
