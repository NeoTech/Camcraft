//! #8278: the "Shared library folder" row of Settings > Tools and import.
//! One folder (a network drive, a folder of a sync service) for the user
//! machines, posts, fixtures and cut recipes, so that two PCs use the same
//! libraries. The row shows the folder in force, picks a new one with the
//! folder dialog and goes back to the default folders. The change is made
//! through `State::set_shared_library_dir`, which refuses a place that is
//! not a folder, by name. As each row of the window, it is kept on Apply
//! or OK and taken back on Cancel. Desktop only: a browser has no folder
//! dialog. The help says that nothing is copied, and that the posts of the
//! folder are for the MCP tools: the post library of the Post process
//! window lists the installed posts, not this folder.
//!
//! Provenance: our own row, specced from issue #8278 and shaped like the
//! "Change location..." buttons of the tool library (#5396); our own
//! wording. No vendor material.

use egui::Ui;

use crate::egui_app::layout::small_button;
use crate::state::{ErrorScope, State};

/// The row's label.
pub(crate) const SHARED_LIBRARY: &str = "Shared library folder";
/// The buttons of the row.
pub(crate) const CHOOSE: &str = "Choose folder...";
pub(crate) const DEFAULT_FOLDERS: &str = "Default folders";
/// What the row shows when no folder is set.
pub(crate) const NOT_SET: &str = "Not set: each library is in its default folder";

/// The row's help. It says what a person can not see from the row: that
/// no file is copied (the old machines, fixtures and recipes seem gone
/// after the pick), and that the post library of the Post process window
/// does not list the posts of this folder.
pub(crate) const HELP: &str = "One folder for the machines, posts, fixtures and cut recipes, for example on a network drive. \
Each library takes a folder of its name in it. Nothing is copied or moved: the libraries that you have now stay in their old folders. \
Copy their files yourself if you want them here. The posts in this folder are for the MCP tools; the post library of the Post process window lists the installed posts. \
A library whose environment variable is set stays where the variable says.";

/// Draw the row; a pick or "Default folders" changes the folder at once.
pub(crate) fn row(ui: &mut Ui, state: &mut State) {
    let mut ask: Option<Option<std::path::PathBuf>> = None;
    crate::egui_app::settings_rows::block(ui, SHARED_LIBRARY, Some(HELP), |ui| {
        let now = state.shared_library_dir();
        ui.vertical(|ui| {
            match &now {
                Some(dir) => ui.label(dir.display().to_string()),
                None => ui.weak(NOT_SET),
            };
            ui.horizontal(|ui| {
                if small_button(ui, CHOOSE).on_hover_text("keep the libraries in another folder").clicked()
                    && let Some(dir) = crate::file_dialog::FileDialog::new().set_title("Choose the shared library folder").pick_folder()
                {
                    ask = Some(Some(dir));
                }
                if now.is_some() && small_button(ui, DEFAULT_FOLDERS).clicked() {
                    ask = Some(None);
                }
            });
        });
    });
    if let Some(dir) = ask {
        match state.set_shared_library_dir(dir) {
            Ok(said) => *state.status = said,
            Err(why) => state.refuse(ErrorScope::Setup, why),
        }
    }
}
