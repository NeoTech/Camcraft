//! State and snapshot types for the Settings preference hold.
//! Provenance: CamCraft's Settings implementation.

use std::sync::atomic::{AtomicBool, Ordering};

use camcraft_app::schema::{ColorVision, ThemeRef};
use camcraft_app::update_check::ReleaseInfo;
use camcraft_app::view::{Antialias, LineWidth, UiScale};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SettingValues {
    pub(crate) theme: ThemeRef,
    pub(crate) color_vision: ColorVision,
    pub(crate) icon_appearance: camcraft_app::prefs::IconAppearance,
    pub(crate) ui_scale: UiScale,
    pub(crate) line_width: LineWidth,
    pub(crate) antialias: Antialias,
    pub(crate) ground_shadow: bool,
    pub(crate) ambient_occlusion: bool,
    pub(crate) show_gizmo_names: bool,
    pub(crate) import_tool_holders: bool,
    pub(crate) ai_offline_only: bool,
    pub(crate) check_for_updates: bool,
    pub(crate) reopen_last_project: bool,
    pub(crate) regenerate_linked: bool,
    pub(crate) debug_v2_paths: bool,
    pub(crate) debug_op_graph: bool,
    pub(crate) viewport_toolbar: Option<Vec<String>>,
    pub(crate) mouse_mapping: Option<String>,
    /// #7558: the wheel and zoom settings.
    pub(crate) wheel: camcraft_app::prefs::WheelPrefs,
    pub(crate) cadmpeg: Option<Option<String>>,
}

#[derive(Clone, Debug)]
pub struct SettingsSnapshot {
    pub(crate) values: SettingValues,
    pub(crate) update_notice: Option<ReleaseInfo>,
    pub(crate) cadmpeg_file: Option<String>,
}

#[derive(Debug, Default)]
pub struct PrefsHold {
    pub(crate) on: bool,
    pub(crate) keys: bool,
    pub(crate) keys_drawn: bool,
    pub(crate) cadmpeg_draft: Option<String>,
    pub(crate) base: Option<SettingValues>,
    pub(crate) seen: Option<SettingValues>,
    pub(crate) prefs: AtomicBool,
    pub(crate) view: AtomicBool,
    pub(crate) cadmpeg: Option<Option<String>>,
    pub(crate) wrote_cadmpeg: bool,
}

impl PrefsHold {
    pub(crate) fn skip_prefs(&self) -> bool {
        if self.on {
            self.prefs.store(true, Ordering::Relaxed);
        }
        self.on
    }

    pub(crate) fn skip_view(&self) -> bool {
        if self.on {
            self.view.store(true, Ordering::Relaxed);
        }
        self.on
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn hold_cadmpeg(&mut self, path: Option<String>) -> bool {
        if self.on {
            self.cadmpeg = Some(path);
        }
        self.on
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn cadmpeg(&self) -> Option<&Option<String>> {
        self.cadmpeg.as_ref()
    }
}
