//! #6384: the Classic Cut 2S separation requirement shows when the post is chosen, not at the post
//! step: a state word on the Post pane, the reason as a row of the Issues card with a link to the
//! setting. The tests drive the real Post page and the real card.
//! Gate map: covers ui::egui_app::issues_card (separation_reason, rows), ui::egui_app::pages
//! (post_section) and state::State.
//! Provenance: our own tests over our own synthetic punch and cutoff examples; no HSMWorks material.

use super::super::issues_card::open_card;
use super::super::pane_fold::H;
use super::super::{CommandKind, Harness, Queryable, ShellUi, Vec2, frame};
use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::egui_app::issues_card::separation_reason::NEEDS_SEPARATION;
use crate::state::{SetupPage, UiTarget};
use camcraft_app::{post::options::OptionValue, posting::agie, schema::PostRef};
use egui::accesskit::Role;
use std::path::{Path, PathBuf};
use std::{fs, time::{SystemTime, UNIX_EPOCH}};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A saved project made from an original Agie example script, opened in the shell with its Post
/// page up. No post is chosen and no option is set yet.
fn open(tag: &str, script_file: &str, meshes: &[&str]) -> (Fixture, H) {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("camcraft-sep-{tag}-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let fixture = Fixture(dir);
    let project = fixture.0.join("job.camproj");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/agie");
    let script = fs::read_to_string(example.join(script_file)).unwrap();
    let (operations, _) = script.split_once("cam.generate();").unwrap();
    let mut operations = operations.to_owned();
    for mesh in meshes {
        let abs = serde_json::to_string(&example.join(mesh)).unwrap();
        operations = operations.replace(&format!("\"examples/agie/{mesh}\""), &abs);
    }
    let save_as = serde_json::to_string(&project).unwrap();
    let result = camcraft_app::script::run(&format!("{operations}\ncam.save({save_as});"));
    assert!(result.ok && result.errors.is_empty(), "{:?}", result.errors);

    let mut shell = ShellUi::blank();
    let st = &mut shell.state;
    st.pending.push_back(CommandKind::OpenProjectFile(project.clone()));
    st.settle();
    assert_eq!(st.project_path.as_ref(), Some(&project), "{}", st.status);
    st.ui_target = UiTarget::SetupNode(String::new(), SetupPage::Post);
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 1100.0)).build_ui_state(frame, shell);
    h.run();
    (fixture, h)
}

fn punch(tag: &str) -> (Fixture, H) {
    open(tag, "punch.camscript", &["punch.obj"])
}

fn choose_classic(h: &mut H) {
    h.state_mut().state.pending.push_back(CommandKind::SelectPostNamed(agie::POST.into()));
    h.state_mut().state.settle();
    h.run();
}

fn set_separation(h: &mut H, mm: f64) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SetPostScriptOptions {
        setup: st.post_options_target(),
        post: PostRef::Named(agie::POST.into()),
        overrides: [("separationLengthMm".into(), OptionValue::Float(mm))].into(),
    });
    st.settle();
    h.run();
}

fn word_shown(h: &H) -> bool {
    h.query_all_by_label(NEEDS_SEPARATION).count() > 0
}

fn row_of(h: &H) -> Option<rows::IssueRow> {
    rows::collect(&h.state().state).into_iter().find(|r| matches!(r.fix, Fix::SetSeparation(_)))
}

#[test]
fn choosing_classic_2s_with_zero_separation_shows_the_word_and_its_reason_and_the_fix_clears_it() {
    let (_fixture, mut h) = punch("zero");
    // Another post is in force: nothing to say.
    assert!(!word_shown(&h), "no word before the post is chosen");
    assert!(row_of(&h).is_none(), "no row before the post is chosen");

    // The default of the post is zero: the word shows on the pane, the reason is in the card.
    choose_classic(&mut h);
    assert!(word_shown(&h), "the Classic 2S post is chosen and the separation is zero");
    let row = row_of(&h).expect("the Issues row");
    assert_eq!(row.level, Level::Note);
    assert_eq!(row.fix, Fix::SetSeparation(String::new()));
    assert!(row.cause.contains("separationLengthMm") && row.cause.contains("1.0 mm for this closed contour"), "{}", row.cause);
    // The pane says only the word: the sentence is not on the page while the card is folded.
    assert_eq!(h.query_all_by_label_contains("closed contour").count(), 0, "no reason on the pane");
    assert_eq!(h.state().state.checks_cache.separation.len(), 1);

    // The row's fix opens the Post page, where the setting is.
    h.state_mut().state.ui_target = UiTarget::Operation("Punch1".into());
    h.run();
    open_card(&mut h);
    h.get_by_role_and_label(Role::Button, "Set separation").click();
    h.run_steps(3);
    assert_eq!(h.state().state.ui_target, UiTarget::SetupNode(String::new(), SetupPage::Post));

    // After the fix the word and the row are gone.
    set_separation(&mut h, 1.0);
    assert!(!word_shown(&h), "one millimetre is what a closed contour needs");
    assert!(row_of(&h).is_none());
    // Zero again: back. Undo of the setting is a document edit too.
    set_separation(&mut h, 0.0);
    assert!(word_shown(&h) && row_of(&h).is_some());
    // Another post: not this post's business.
    h.state_mut().state.pending.push_back(CommandKind::SelectPostBuiltin);
    h.state_mut().state.settle();
    h.run();
    assert!(!word_shown(&h) && row_of(&h).is_none(), "only the Classic 2S post has this requirement");
}

#[test]
fn a_suppressed_job_has_no_requirement() {
    let (_fixture, mut h) = punch("suppressed");
    choose_classic(&mut h);
    assert!(word_shown(&h));
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SuppressOperation { name: "Punch1".into(), suppressed: true });
    st.settle();
    h.run();
    assert!(!word_shown(&h) && row_of(&h).is_none(), "a suppressed operation is not posted");
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SuppressOperation { name: "Punch1".into(), suppressed: false });
    st.settle();
    h.run();
    assert!(word_shown(&h));
}

#[test]
fn an_open_cutoff_needs_zero_so_one_millimetre_is_the_gap_on_either_side() {
    for (tag, script, mesh) in [
        ("cutl", "cutoff-lower.camscript", "cutoff-lower.obj"),
        ("cutu", "cutoff-upper.camscript", "cutoff-upper.obj"),
    ] {
        let (_fixture, mut h) = open(tag, script, &[mesh]);
        choose_classic(&mut h);
        // The post default is zero, which an open cut accepts.
        assert!(!word_shown(&h), "{tag}: zero is right for an open cutoff");
        assert!(row_of(&h).is_none());
        set_separation(&mut h, 1.0);
        assert!(word_shown(&h), "{tag}: one millimetre is right for a closed contour only");
        let row = row_of(&h).expect("the Issues row");
        assert!(row.cause.contains("to zero for an open cutoff"), "{}", row.cause);
    }
}

#[test]
fn the_gap_is_computed_once_for_each_edit_revision_and_replaced_not_grown() {
    let (_fixture, mut h) = punch("cache");
    choose_classic(&mut h);
    assert!(word_shown(&h));
    let built = h.state().state.checks_cache.separation.built();
    for _ in 0..10 {
        h.run();
    }
    let _ = row_of(&h);
    assert_eq!(h.state().state.checks_cache.separation.built(), built, "no work on idle frames");
    set_separation(&mut h, 1.0);
    assert!(h.state().state.checks_cache.separation.built() > built, "an edit computes it again");
    assert_eq!(h.state().state.checks_cache.separation.len(), 0, "the slot holds the current revision's gap only");
}
