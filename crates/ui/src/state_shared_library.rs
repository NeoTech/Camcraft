//! #8278: the shared library folder on the State. The folder itself is a
//! setting of the process (`camcraft_app::shared_folder`): machines,
//! posts, fixtures and cut recipes each take a folder of their name in
//! it, unless their own environment variable is set. It is the person's,
//! kept in `prefs.json`, never in a document and never on the history. A
//! change checks the new place first; a refused change keeps the old one.
//! No file is copied or moved: a library is where its folder is.
//! Provenance: our own design from issue #8278, shaped like
//! `state_components_location.rs` (#5396); no HSMWorks material.

use std::path::PathBuf;

use camcraft_app::shared_folder;

use super::super::{FixtureLibDialog, State};

/// The folders in the shared library folder, as the stores name them.
const SHARED_LIBRARIES: [&str; 4] = ["machines", "posts", "fixtures", "recipes"];

impl State {
    /// The shared library folder in force; `None` = each library is in
    /// its default folder.
    #[must_use]
    pub fn shared_library_dir(&self) -> Option<PathBuf> {
        shared_folder::setting()
    }

    /// Put `dir` in force without a check and without a write (the
    /// preferences were read, or the Settings window puts a value back).
    /// The Machines pane resolves its folder and reads its list one time:
    /// a change makes it do both again. An open window of the fixture
    /// library (save or insert) holds the rows and the questions of the
    /// folder before the change, and its Delete and Replace find the file
    /// again at the click: it closes, so that no click acts on the other
    /// library. The cut recipe windows close the same way; they read
    /// `shared_folder::changes` (`cut_recipe_prompts::close_after_folder_change`).
    pub(crate) fn apply_shared_library_dir(&mut self, dir: Option<PathBuf>) {
        if shared_folder::setting() == dir {
            return;
        }
        shared_folder::set(dir);
        self.machines_pane.user_dir = None;
        self.machines_pane.list = None;
        if matches!(self.fixture_lib, Some(FixtureLibDialog::Save(_) | FixtureLibDialog::Insert(_))) {
            self.fixture_lib = None;
        }
    }

    /// Keep the libraries in `dir`, or back in their default folders
    /// (`None`). Refused by name, with the old place kept, when `dir` is
    /// not an absolute folder that exists.
    pub fn set_shared_library_dir(&mut self, dir: Option<PathBuf>) -> Result<String, String> {
        let fail = |why: String| format!("shared library folder not changed: {why}");
        let said = match &dir {
            None => "the libraries are back in their default folders".to_owned(),
            Some(d) if !d.is_absolute() => return Err(fail(format!("{} is not an absolute path", d.display()))),
            Some(d) if !d.is_dir() => return Err(fail(format!("{} is not a folder that exists", d.display()))),
            Some(d) => format!("the shared library folder is now {} ({})", d.display(), SHARED_LIBRARIES.join(", ")),
        };
        self.apply_shared_library_dir(dir);
        self.persist_prefs();
        Ok(said)
    }
}
