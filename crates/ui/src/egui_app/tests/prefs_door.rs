//! #877: the theme and the colour-vision mode are the user's
//! preferences, not the document's. A pick is written to the per-user
//! file at once, survives a restart, is not an unsaved change, and
//! neither File > New nor opening a project (even an older one that
//! still names a theme) changes it. A corrupt file starts at the
//! defaults with a status note. The tests point the store at a temp
//! folder: a headless State never touches the user's real file.
//! Provenance: our own tests over our own shell; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::state (state_prefs).

use std::path::PathBuf;

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::prefs::{self, FILE_NAME};
use camcraft_app::schema::{ColorVision, ThemeRef};

use crate::state::{CommandKind, State};

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-prefs-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn light() -> ThemeRef {
    ThemeRef::Named("light".into())
}

#[test]
fn a_pick_survives_new_open_and_a_restart() {
    let d = temp_dir("keep");
    let store = d.join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    assert_eq!(theme_of(&state.world), ThemeRef::Dark, "no file yet: the default");
    run(&mut state, CommandKind::SelectTheme(light()));
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Deutan));
    let (saved, _) = prefs::load(&store);
    assert_eq!((saved.theme, saved.color_vision), (light(), ColorVision::Deutan), "written at the pick");
    assert!(!state.history.is_dirty(), "a preference is not an unsaved change");

    run(&mut state, CommandKind::NewDocument);
    assert_eq!(theme_of(&state.world), light(), "File > New keeps the theme");
    let old = d.join("old.camproj");
    std::fs::write(&old, r#"{"version": 41, "theme": {"named": "dark"}, "entities": []}"#).expect("old project");
    run(&mut state, CommandKind::OpenProjectFile(old));
    assert_eq!(theme_of(&state.world), light(), "an older file's theme key does not win");
    assert_eq!(color_vision_of(&state.world), ColorVision::Deutan);

    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert_eq!(theme_of(&restarted.world), light(), "the theme survives a restart");
    assert_eq!(color_vision_of(&restarted.world), ColorVision::Deutan, "so does the colour-vision mode");
}

/// The language lives in a thread-local, so keep these tests on one thread
/// and restore both `CURRENT` and `FROM_ENV` on the way out - neither a later
/// test nor a failed assertion may leave `ZhCn` or an override behind.
static LANG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct LangGuard((camcraft_i18n::Lang, bool));
impl LangGuard {
    fn new() -> Self {
        Self(camcraft_i18n::state_for_test())
    }
}
impl Drop for LangGuard {
    fn drop(&mut self) {
        camcraft_i18n::restore_for_test(self.0);
    }
}

#[test]
fn a_language_pick_is_written_and_survives_a_restart() {
    let _serial = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _lang = LangGuard::new();
    let store = temp_dir("language-ui").join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectLanguage("zh-CN".into()));
    assert_eq!(camcraft_i18n::lang(), camcraft_i18n::Lang::ZhCn);
    let (saved, note) = prefs::load(&store);
    assert_eq!(note, None);
    assert_eq!(saved.language.as_deref(), Some("zh-CN"), "written at the pick");

    // Prove the restart really reads the stored tag: reset the language
    // first, or the assertion would pass on the language left by the pick.
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert_eq!(camcraft_i18n::lang(), camcraft_i18n::Lang::ZhCn, "the tag survives a restart");
}

/// #4259: an unrelated save (theme, colour vision, update poll) must not
/// erase a stored language tag, nor pin the current one when the person
/// never picked a language.
#[test]
fn an_unrelated_save_keeps_the_stored_language() {
    let _serial = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _lang = LangGuard::new();
    let store = temp_dir("keep-language").join(FILE_NAME);
    let stated = prefs::ViewPrefs {
        language: Some("zh-CN".into()),
        ..prefs::ViewPrefs::default()
    };
    prefs::save(&store, &stated).expect("a file with a language");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    // No language pick in this session: a theme save keeps the stored tag.
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language.as_deref(), Some("zh-CN"), "an unrelated save keeps the language");
}

/// #4259: a CAMCRAFT_LANG override is for one run only. A save while it is
/// in force must not erase a previously stored language.
#[test]
fn an_environment_override_does_not_erase_a_stored_language() {
    let _serial = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _lang = LangGuard::new();
    let store = temp_dir("env-language").join(FILE_NAME);
    let stated = prefs::ViewPrefs {
        language: Some("zh-CN".into()),
        ..prefs::ViewPrefs::default()
    };
    prefs::save(&store, &stated).expect("a file with a language");
    // Pose the override through the pure seam: no process environment is
    // touched, and LangGuard restores both CURRENT and FROM_ENV on exit.
    camcraft_i18n::init_from_reader(|k| (k == "CAMCRAFT_LANG").then(|| "zh-CN".to_owned()));
    assert!(camcraft_i18n::env_override(), "the override is in force");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language.as_deref(), Some("zh-CN"), "the override does not erase the stored tag");
}

#[test]
fn an_unshipped_language_tag_is_refused_by_name() {
    let mut state = State::new();
    run(&mut state, CommandKind::SelectLanguage("xx-ZZ".into()));
    assert!(state.status.contains("xx-ZZ") && state.status.contains("not shipped"), "{}", state.status);
}

#[test]
fn a_corrupt_preferences_file_starts_dark_and_says_why() {
    let store = temp_dir("corrupt").join(FILE_NAME);
    std::fs::write(&store, "{ not json").expect("corrupt file");
    let mut state = State::new();
    state.load_prefs_from(store);
    assert_eq!(theme_of(&state.world), ThemeRef::Dark);
    assert_eq!(color_vision_of(&state.world), ColorVision::Off);
    assert!(state.status.contains("preferences ignored"), "{}", state.status);
}

#[test]
fn a_headless_state_keeps_its_picks_in_memory() {
    let mut state = State::new();
    run(&mut state, CommandKind::SelectTheme(light()));
    assert_eq!(theme_of(&state.world), light());
    assert!(state.prefs_path().is_none(), "no store: the user's file is never written by a test");
}

/// #1873, #1876: the cadmpeg path has its own setter, so a pick that
/// writes the preferences keeps the path that the file states.
#[test]
fn a_pick_keeps_the_stated_cadmpeg_path() {
    let store = temp_dir("cadmpeg").join(FILE_NAME);
    let stated = prefs::ViewPrefs { cadmpeg_path: Some("/opt/cad/cadmpeg".into()), ..prefs::ViewPrefs::default() };
    prefs::save(&store, &stated).expect("a file with the path");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, note) = prefs::load(&store);
    assert_eq!(note, None);
    assert_eq!(saved.theme, light(), "the pick is written");
    assert_eq!(saved.cadmpeg_path.as_deref(), Some("/opt/cad/cadmpeg"), "the path is still there");
}

/// #3812: no control sets the external MCP servers yet, so a pick keeps
/// those of the file. A refused entry stays too, byte for byte: a save
/// never removes text that the app did not change.
#[test]
fn a_pick_keeps_the_external_mcp_servers() {
    let store = temp_dir("mcp-servers").join(FILE_NAME);
    let rows = serde_json::json!([
        {"args": ["mcp"], "command": "solidcraft-cli", "id": "solidcraft"},
        {"args": ["--tokenizer=bpe"], "command": "x", "id": "refused"},
        {"command": "y", "id": "other"},
    ]);
    // The list as the writer prints it: two-space indent, one level deep.
    let pretty = serde_json::to_string_pretty(&rows).expect("json").replace('\n', "\n  ");
    let block = format!("\"externalMcpServers\": {pretty}");
    let text = format!("{{\n  \"format\": \"{}\",\n  {block}\n}}", prefs::FORMAT);
    std::fs::write(&store, &text).expect("a file with servers");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.theme, light(), "the pick is written");
    let ids: Vec<_> = saved.external_mcp_servers.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["solidcraft", "other"], "the refused entry is not used");
    let written = std::fs::read_to_string(&store).expect("read back");
    assert!(written.contains(&block), "the stated list is kept byte for byte:\n{written}");
}
