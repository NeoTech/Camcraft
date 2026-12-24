//! #2428: the update check preference and cached release survive a restart.
//! Provenance: our own tests of the app preferences file.

use camcraft_app::prefs::{self, FILE_NAME, FORMAT, ViewPrefs};
use camcraft_app::schema::ColorVision;

use super::dir;

#[test]
fn update_check_preference_and_timestamp_survive_a_restart() {
    let def = ViewPrefs::default();
    assert!(def.check_for_updates);
    assert_eq!(def.last_update_check_utc, None);
    assert!(!def.to_json().contains("checkForUpdates"));
    assert!(!def.to_json().contains("lastUpdateCheckUtc"));

    let older = format!("{{\"format\":\"{FORMAT}\",\"colorVision\":\"tritan\"}}");
    let (p, notes) = ViewPrefs::from_json(&older).expect("an older file reads");
    assert!(p.check_for_updates);
    assert_eq!(p.last_update_check_utc, None);
    assert!(notes.is_empty());

    let path = dir("updates").join(FILE_NAME);
    let disabled = ViewPrefs {
        check_for_updates: false,
        last_update_check_utc: Some(1_795_348_123),
        ..ViewPrefs::default()
    };
    prefs::save(&path, &disabled).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back, disabled);

    let bad_ts = format!(
        "{{\"format\":\"{FORMAT}\",\"colorVision\":\"deutan\",\"checkForUpdates\":false,\"lastUpdateCheckUtc\":\"not-a-number\"}}"
    );
    let (recovered, notes) = ViewPrefs::from_json(&bad_ts).expect("partial recovery");
    assert_eq!(recovered.color_vision, ColorVision::Deutan);
    assert!(!recovered.check_for_updates);
    assert_eq!(recovered.last_update_check_utc, None);
    assert_eq!(notes.len(), 1);
}

#[test]
fn last_known_release_survives_alongside_the_check_timestamp_and_clears_when_disabled() {
    let release = camcraft_app::update_check::ReleaseInfo {
        version: "99.2.0".into(),
        release_notes_url: "https://github.com/NeoTech/Camcraft/releases/tag/v99.2.0".into(),
    };
    let path = dir("known-release").join(FILE_NAME);
    let chosen = ViewPrefs {
        last_update_check_utc: Some(1_795_348_123),
        last_known_release: Some(release.clone()),
        ..ViewPrefs::default()
    };
    prefs::save(&path, &chosen).expect("save");
    assert_eq!(prefs::load(&path), (chosen.clone(), None));
    let text = std::fs::read_to_string(&path).expect("read");
    let json: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(json["lastKnownRelease"]["version"], "99.2.0");
    assert_eq!(json["lastKnownRelease"]["releaseNotesUrl"].as_str(), Some(release.release_notes_url.as_str()));
    let disabled = ViewPrefs { check_for_updates: false, ..chosen };
    let (back, notes) = ViewPrefs::from_json(&disabled.to_json()).expect("disabled prefs");
    assert!(notes.is_empty());
    assert_eq!(back.last_update_check_utc, disabled.last_update_check_utc);
    assert!(back.last_known_release.is_none());
    let stale = serde_json::json!({
        "format": FORMAT, "checkForUpdates": false, "lastKnownRelease": release,
    }).to_string();
    assert!(ViewPrefs::from_json(&stale).expect("stale disabled cache").0.last_known_release.is_none());
}

#[test]
fn malformed_known_release_is_ignored_without_losing_other_preferences() {
    for release in [
        serde_json::json!("not an object"),
        serde_json::json!({"version":"99.0.0-rc.1","releaseNotesUrl":"https://github.com/NeoTech/Camcraft/releases/tag/v99.0.0"}),
        serde_json::json!({"version":"99.0.0","releaseNotesUrl":"https://example.com/release"}),
    ] {
        let text = serde_json::json!({
            "format": FORMAT, "colorVision": "tritan", "lastUpdateCheckUtc": 123, "lastKnownRelease": release,
        }).to_string();
        let (back, notes) = ViewPrefs::from_json(&text).expect("other preferences survive");
        assert!(back.last_known_release.is_none());
        assert_eq!(back.color_vision, ColorVision::Tritan);
        assert_eq!(back.last_update_check_utc, Some(123));
        assert!(notes.iter().any(|n| n.contains("lastKnownRelease")), "{notes:?}");
    }
}
