//! The theme and colour-vision preferences on the State (issue #877):
//! read once at startup from the per-user `camcraft_app::prefs` file,
//! written back on every pick. They are the person's, not the
//! document's: a pick is not on the history (Ctrl+Z never undoes it),
//! it does not mark the document changed, and neither New nor Open
//! touches it. Each pick is still validated before it is set - a missing
//! or corrupt theme file and a colour-vision mode that fails its gate on
//! the live theme are refused by name on the status line.
//! Provenance: our own wiring over our own `app::prefs`, shaped like
//! `state_recent.rs` (#662); no HSMWorks material.

use flecs_ecs::prelude::World;
use std::path::{Path, PathBuf};

use camcraft_app::commands::{check_theme, color_vision_of, color_vision_set, theme_of, theme_set};
use camcraft_app::prefs::{self, ViewPrefs};
use camcraft_app::schema::{ColorVision, ThemeRef};
use camcraft_i18n::Lang;

use super::{ErrorScope, State, titled};
use crate::egui_app::{colorvision, theme, theme_files};

impl State {
    /// Startup: the per-user preferences file (the real window only - the
    /// headless suites never touch the user's file).
    pub(crate) fn load_prefs(&mut self) {
        let Some(path) = prefs::store_path() else {
            diag_warn!("preferences: no config folder - the theme and colour vision last for this session only");
            return;
        };
        self.load_prefs_from(path);
    }

    /// Read the preferences from `path`, wear them, and keep writing back
    /// there. A stored colour-vision mode is gated against the theme it
    /// lands on, as a pick is; one that fails stays Off, named.
    pub fn load_prefs_from(&mut self, path: PathBuf) {
        let (stored, note) = prefs::load(&path);
        self.prefs_store = Some(path);
        self.import_tool_holders = !stored.skip_tool_holders;
        self.ai_chat.offline_only = stored.ai_offline_only;
        self.component_lib.custom = stored.component_library_dir.map(PathBuf::from);
        self.reload_component_library();
        self.check_for_updates = stored.check_for_updates;
        self.show_start_tip = stored.show_start_tip;
        self.viewport_toolbar = stored.viewport_toolbar;
        self.last_update_check_utc = stored.last_update_check_utc;
        if !self.check_for_updates {
            self.update_available = None;
        }
        theme_set(&self.world, &stored.theme);
        let tokens = theme_files::resolve(&mut self.theme_cache, &stored.theme)
            .map_or_else(|_| theme::current(), |(t, _)| t);
        let mut notes: Vec<String> = note.into_iter().collect();
        // #853: CAMCRAFT_LANG wins for one run (set at shell startup).
        // Otherwise a stored tag wins; no stored tag leaves the language
        // that startup chose from the system locale. An unknown stored tag
        // stays a status note, never an unreadable preferences file.
        if !camcraft_i18n::env_override()
            && let Some(tag) = &stored.language
        {
            match Lang::from_tag(tag) {
                Some(lang) => {
                    camcraft_i18n::set_lang(lang);
                }
                None => notes.push(format!("language '{tag}' is not shipped - using the system locale")),
            }
        }
        match colorvision::gate(stored.color_vision, &tokens) {
            Some(why) => notes.push(format!("colour vision {} not restored: {why}", stored.color_vision.label())),
            None => color_vision_set(&self.world, stored.color_vision),
        }
        if !notes.is_empty() {
            self.status = notes.join("; ");
        }
    }

    /// Where the preferences are written back, if anywhere.
    #[must_use]
    pub fn prefs_path(&self) -> Option<&Path> {
        self.prefs_store.as_deref()
    }

    pub(crate) fn persist_prefs(&self) {
        let Some(path) = &self.prefs_store else { return };
        // #1873, #3812: the cadmpeg path is kept by its own setter
        // (`set_cadmpeg_path`, #1876) and no control sets the external MCP
        // servers yet, so a save keeps what the file states: the external
        // MCP servers as its text, refused entries included.
        let stated = prefs::load(path).0;
        let now = ViewPrefs {
            theme: theme_of(&self.world),
            color_vision: color_vision_of(&self.world),
            skip_tool_holders: !self.import_tool_holders,
            ai_offline_only: self.ai_chat.offline_only,
            cadmpeg_path: stated.cadmpeg_path,
            // #853 / #4259: keep what the file states unless a pick in this
            // session actually changed the pinned language. An environment
            // override is for one run only and never writes back; a save
            // triggered by theme/colour-vision/update must not erase a stored
            // tag, nor silently pin "en" for someone who follows the locale.
            language: if camcraft_i18n::env_override() || !self.language_pinned {
                stated.language
            } else {
                Some(camcraft_i18n::lang().tag().to_owned())
            },
            component_library_dir: self.component_lib.custom.as_ref().map(|p| p.to_string_lossy().into_owned()),
            check_for_updates: self.check_for_updates,
            show_start_tip: self.show_start_tip,
            last_update_check_utc: self.last_update_check_utc,
            viewport_toolbar: self.viewport_toolbar.clone(),
            external_mcp_servers: stated.external_mcp_servers,
            external_mcp_servers_stated: stated.external_mcp_servers_stated,
        };
        // The refusal is logged where it happens (app::prefs::save); the
        // choice in force stays right for this session either way.
        let _ = prefs::save(path, &now);
    }

    /// Choose the theme. The cheap existence law (`check_theme`) and the
    /// full parse - which the app cannot name (layering: the JSON reader
    /// lives on the surface side) - both run HERE, so a corrupt theme is a
    /// visible refusal at the pick and is never set or stored. The look
    /// itself lands on the next `sync_theme`.
    pub(super) fn select_theme(&mut self, next: ThemeRef) {
        if let ThemeRef::File(path) = &next
            && let Err(why) = &*self.theme_cache.get(Path::new(path))
        {
            self.refuse(ErrorScope::Setup, format!("theme not selected: {why}"));
            return;
        }
        if let Err(why) = check_theme(&next) {
            self.refuse(ErrorScope::Setup, format!("theme not selected: {why}"));
            return;
        }
        if theme_of(&self.world) != next {
            theme_set(&self.world, &next);
            self.persist_prefs();
        }
        self.status = format!("theme: {}", theme_label(&self.world));
    }

    /// Choose the colour-vision remap, `select_theme`'s twin: the surface
    /// owns the palette and the gate (layering - app holds only the
    /// reference), so the gate runs HERE against the live table and a
    /// failing mode is a visible refusal at the pick.
    pub(super) fn select_color_vision(&mut self, next: ColorVision) {
        if let Some(why) = colorvision::gate(next, &theme::current()) {
            self.refuse(ErrorScope::Setup, format!("colour vision not selected: {why}"));
            return;
        }
        if color_vision_of(&self.world) != next {
            color_vision_set(&self.world, next);
            self.persist_prefs();
        }
        self.status = format!("colour vision: {}", next.label());
    }

    /// #853: choose the interface language. The tag is parsed here and an
    /// unknown tag is refused by name; a known tag is set for this run and
    /// written to the preferences file. An environment override stays in
    /// force and is never replaced by a pick.
    pub(super) fn select_language(&mut self, tag: &str) {
        if camcraft_i18n::env_override() {
            self.status = "language is set by CAMCRAFT_LANG for this run".to_owned();
            return;
        }
        let Some(next) = Lang::from_tag(tag) else {
            self.refuse(ErrorScope::Setup, format!("language '{tag}' is not shipped"));
            return;
        };
        // A deliberate pick pins the language even if it was already in
        // force (e.g. the system locale chose it): the person asked for it,
        // so a later unrelated save must keep it.
        self.language_pinned = true;
        if camcraft_i18n::lang() != next {
            camcraft_i18n::set_lang(next);
        }
        self.persist_prefs();
        self.status = format!("language: {}", next.native_name());
    }

    /// #2428: spawn the once-per-day GitHub release check on native desktop startup.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn start_update_check(&mut self, wake: crate::update_check::WakeFn) {
        if self.browser_build {
            return;
        }
        self.update_watcher.spawn_if_due(
            self.check_for_updates,
            self.last_update_check_utc,
            crate::build_info::VERSION,
            wake,
        );
    }

    /// #2428: non-blocking poll of the one-shot update check result.
    pub(crate) fn poll_update_check(&mut self) {
        let Some(outcome) = self.update_watcher.poll() else {
            return;
        };
        if let Some(ts) = outcome.checked_at_utc {
            self.last_update_check_utc = Some(ts);
            self.persist_prefs();
        }
        if self.check_for_updates {
            self.update_available = outcome.update;
        }
    }

    #[cfg(test)]
    pub(crate) fn install_update_rx_for_test(
        &mut self,
        rx: std::sync::mpsc::Receiver<crate::update_check::CheckOutcome>,
    ) {
        self.update_watcher.install_rx_for_test(rx);
    }
}

/// What the status line calls the document's theme: built-ins by name,
/// a file by path - the `post_label` law, one truth for what the screen
/// wears. (The switcher's row labels may read richer for a discovered
/// file; the reference is the law, the label is furniture.)
#[must_use]
pub fn theme_label(world: &World) -> String {
    match theme_of(world) {
        ThemeRef::Dark => "Dark".to_owned(),
        ThemeRef::Named(name) => titled(&name),
        ThemeRef::File(path) => path,
    }
}

/// #1876: the cadmpeg program of a native CAD import. The per-user file is
/// its one record: the converter reads it there (`cadmpeg::Settings::
/// from_prefs`), so the setter writes it there at once and keeps the
/// file's other keys. Desktop only: a browser cannot start a program.
#[cfg(not(target_arch = "wasm32"))]
impl State {
    /// The cadmpeg path that the preferences file states, if any.
    pub(crate) fn cadmpeg_path(&self) -> Option<String> {
        self.prefs_store.as_deref().and_then(|p| prefs::load(p).0.cadmpeg_path)
    }

    /// Keep `text` as the cadmpeg path; empty text clears it (an import
    /// then searches PATH). A path that the converter could not start is
    /// refused by name and changes nothing. True when the path was kept.
    pub(crate) fn set_cadmpeg_path(&mut self, text: &str) -> bool {
        let Some(store) = self.prefs_store.clone() else {
            self.refuse(ErrorScope::Setup, "cadmpeg path not kept: this session has no preferences file".into());
            return false;
        };
        let path = match checked_cadmpeg_path(text) {
            Ok(path) => path,
            Err(why) => {
                self.refuse(ErrorScope::Setup, format!("cadmpeg path not kept: {why}"));
                return false;
            }
        };
        let (mut stated, _) = prefs::load(&store);
        stated.cadmpeg_path.clone_from(&path);
        if let Err(why) = prefs::save(&store, &stated) {
            self.refuse(ErrorScope::Setup, format!("cadmpeg path not kept: {why}"));
            return false;
        }
        self.status = match path {
            Some(p) => format!("cadmpeg path set: {p}"),
            None => "cadmpeg path cleared: an import searches PATH for cadmpeg".to_owned(),
        };
        true
    }
}

/// The path that `text` states, checked as the converter checks it
/// (`cadmpeg::runnable`). The one stricter rule: the path must be absolute,
/// because the converter would read a relative path against the working
/// folder of each launch.
#[cfg(not(target_arch = "wasm32"))]
fn checked_cadmpeg_path(text: &str) -> Result<Option<String>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let path = Path::new(text);
    if !path.is_absolute() {
        return Err(format!("the cadmpeg path must be absolute ({text})"));
    }
    if !camcraft_app::geometry::import::cadmpeg::runnable(path) {
        return Err(format!("{text} is not a program file"));
    }
    Ok(Some(text.to_owned()))
}
