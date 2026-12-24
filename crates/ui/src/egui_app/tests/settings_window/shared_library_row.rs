//! #8278: the "Shared library folder" row of the Tools and import page, as
//! it is drawn with no folder set: its label, the line that says so and
//! the pick button; "Default folders" has nothing to put back. What the
//! folder does (each library reads and writes there, a restart keeps it,
//! Cancel takes it back) is pinned in `crates/ui/tests/shared_library_folder.rs`,
//! a binary of its own, because the folder is a setting of the process.
//! Provenance: our own test over our own row; no vendor material.

use super::*;
use crate::egui_app::settings_moved::shared_library::{CHOOSE, DEFAULT_FOLDERS, NOT_SET, SHARED_LIBRARY};

#[test]
fn the_shared_library_row_says_that_no_folder_is_set_and_offers_the_pick() {
    let dir = temp_dir("shared-library-row");
    let h = open_on(&dir, Section::Tools);
    assert!(h.query_by_label(SHARED_LIBRARY).is_some(), "the row's label shows");
    assert!(h.query_by_label(NOT_SET).is_some(), "no folder is set");
    assert!(h.query_by_label(CHOOSE).is_some(), "the pick is offered");
    assert!(h.query_by_label(DEFAULT_FOLDERS).is_none(), "there is nothing to put back");
}
