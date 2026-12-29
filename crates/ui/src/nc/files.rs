//! #2221 file acquisition. Provenance: CamCraft's file_pick, drop and
//! bounded regular file readers. The open file is never rewritten.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::state::State;
use camcraft_app::nc_sim::playback::MAX_BYTES;

const NC: &[&str] = &["nc", "tap", "gcode", "ngc", "i"];

pub(crate) fn accepts(path: &Path) -> bool {
    path.extension().is_some_and(|ext| NC.iter().any(|x| ext.eq_ignore_ascii_case(x)))
}

pub(crate) fn pick(state: &mut State, library: bool) {
    let dialog = crate::file_dialog::FileDialog::new();
    let dialog = if library {
        dialog.set_title("Load tool library").add_filter("CamCraft tools", &["camtools"])
    } else {
        dialog.set_title("Open G-code").add_filter("NC programs", NC)
    };
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = dialog.pick_file() {
        open_path(state, path, library);
    }
    #[cfg(target_arch = "wasm32")]
    {
        use crate::file_pick::{self, PickFor};
        let purpose = if library { PickFor::NcLibrary } else { PickFor::Nc };
        *state.status = file_pick::chooser_status(purpose, true);
        file_pick::open(&dialog, purpose, state.document_id());
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn open_path(state: &mut State, path: PathBuf, library: bool) {
    use camcraft_app::data_dir::{RegularFileReadError, read_bounded_regular_file};
    match read_bounded_regular_file(&path, MAX_BYTES) {
        Ok(bytes) => open_bytes(state, path, bytes, library),
        Err(err) => {
            let why = match err {
                RegularFileReadError::NotRegular => "choose a regular file".into(),
                RegularFileReadError::TooLarge => "file exceeds 16 MiB".into(),
                RegularFileReadError::Io(e) => e.to_string(),
            };
            state.fail("Open G-code", "file not loaded", format!("{}: {why}", path.display()));
        }
    }
}

pub(crate) fn drop_file(_ctx: &egui::Context, state: &mut State, file: &Arc<dyn egui::DroppedFile + Send + Sync>) {
    let path = file.path().to_owned();
    #[cfg(not(target_arch = "wasm32"))]
    if path.is_absolute() && path.exists() {
        open_path(state, path, false);
    } else {
        match file.bytes() {
            Ok(bytes) => open_bytes(state, path, bytes, false),
            Err(why) => state.fail("Open G-code", "drop refused", format!("{}: {why}", path.display())),
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        use crate::file_pick::{self, PickFor, PickedFile};
        let name = path.to_string_lossy().into_owned();
        if let Some(web) = file.web_file()
            && let Some(why) = file_pick::too_big_for_pick(PickFor::Nc, &name, web.size())
        {
            state.fail("Open G-code", "drop refused", why);
            return;
        }
        let ctx = _ctx.clone();
        let owner = Some(state.document_id());
        let file = Arc::clone(file);
        wasm_bindgen_futures::spawn_local(async move {
            let bytes = file.bytes_async().await;
            file_pick::deliver(PickedFile { purpose: PickFor::Nc, owner, name, bytes });
            ctx.request_repaint();
        });
    }
}

pub(crate) fn open_bytes(state: &mut State, path: PathBuf, bytes: Vec<u8>, library: bool) {
    let result = if bytes.len() as u64 > MAX_BYTES {
        Err("file exceeds 16 MiB".into())
    } else if !library && !accepts(&path) {
        Err("choose an .nc, .tap, .gcode, .ngc or .i file".into())
    } else {
        String::from_utf8(bytes).map_err(|_| "file must be UTF-8 text".to_string())
    };
    match result {
        Err(why) => state.fail("Open G-code", "file not loaded", format!("{}: {why}", path.display())),
        Ok(text) if library => match super::load_library(state, &text) {
            Ok(()) => state.clear_reason("Open G-code"),
            Err(why) => state.fail("Open G-code", "library not loaded", why),
        },
        Ok(text) => {
            state.nc.job.cancel();
            let setup = super::Setup::new(state, path, text);
            state.clear_reason("Open G-code");
            if !setup.has_stock {
                state.fail(
                    "Open G-code",
                    "no stock in the active setup",
                    "Add stock to the active setup before playback".to_string(),
                );
            }
            state.nc.setup = Some(setup);
        }
    }
}
