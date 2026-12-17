//! Icon appearance preference persistence (#6646).

use camcraft_app::prefs::IconAppearance;

use super::*;

#[test]
fn no_file_is_a_quiet_default_start() {
    let (preferences, note) = prefs::load(&dir("none").join(FILE_NAME));
    assert_eq!(preferences, ViewPrefs::default());
    assert_eq!(note, None, "a first run says nothing");
}

#[test]
fn icon_appearance_survives_and_unknown_values_fall_back_alone() {
    let path = dir("icon-appearance").join(FILE_NAME);
    let chosen = ViewPrefs {
        icon_appearance: IconAppearance::Monochrome,
        ..ViewPrefs::default()
    };
    prefs::save(&path, &chosen).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(back.icon_appearance, IconAppearance::Monochrome);
    assert_eq!(note, None);
    assert!(
        std::fs::read_to_string(&path)
            .expect("read")
            .contains("\"iconAppearance\": \"monochrome\""),
        "the explicit user choice rides prefs.json"
    );
    std::fs::write(
        &path,
        r#"{"format":"camcraft-prefs/1","iconAppearance":"neon","colorVision":"tritan"}"#,
    )
    .expect("write unknown value");
    let (back, note) = prefs::load(&path);
    assert_eq!(back.icon_appearance, IconAppearance::Colour);
    assert_eq!(
        back.color_vision,
        ColorVision::Tritan,
        "the other setting survives"
    );
    assert!(
        note.expect("note")
            .contains("icon appearance 'neon' is not known")
    );
}
