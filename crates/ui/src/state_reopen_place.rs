//! Flow slice 30b (flow v1 step 12, "re-open where you left"): a project
//! opens at the place where it was saved: the same selected row and page,
//! and the same view. The place is view state, so it is not in the
//! project file (a shared job does not carry one user's view, and a look
//! never makes the document unsaved). It is kept per user, next to the
//! preferences, in `places.json`: one entry for each project path, the
//! newest first, at most [`MAX`]. A place that does not fit the document
//! any more (a deleted operation, a broken number) is not used: the
//! project opens as before, framed, on the Setup home.
//! Provenance: our own design (flow v1/v2 design notes); no vendor material.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::{SetupPage, State, UiTarget};
use crate::view_frame::ViewFrame;
use crate::viewport::{Camera, MAX_DIST};

/// How many projects keep a place.
pub(crate) const MAX: usize = 20;

/// The row that was selected, by its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name")]
pub(crate) enum Spot {
    Home,
    Operation(String),
    Tool(String),
    Model(String),
    Setup(String),
}

impl Spot {
    pub(crate) fn of(t: &UiTarget) -> Spot {
        match t {
            UiTarget::Operation(n) => Spot::Operation(n.clone()),
            UiTarget::Tool(n) if !n.is_empty() => Spot::Tool(n.clone()),
            UiTarget::Model(n) => Spot::Model(n.clone()),
            UiTarget::SetupNode(n, _) if !n.is_empty() => Spot::Setup(n.clone()),
            _ => Spot::Home,
        }
    }

    pub(crate) fn target(&self, page: Page) -> UiTarget {
        match self {
            Spot::Home => UiTarget::None,
            Spot::Operation(n) => UiTarget::Operation(n.clone()),
            Spot::Tool(n) => UiTarget::Tool(n.clone()),
            Spot::Model(n) => UiTarget::Model(n.clone()),
            Spot::Setup(n) => UiTarget::SetupNode(n.clone(), page.into()),
        }
    }
}

/// The page of a setup that was open (the Settings page when the row has no pages, or an older file has none).
/// The Post and Machine nodes open their own windows and are never the page of a row (`actions::target`), so
/// they are not kept: a place that comes back opens no window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Page {
    #[default]
    Settings,
    Fixtures,
    Tools,
}

impl From<SetupPage> for Page {
    fn from(p: SetupPage) -> Page {
        match p {
            SetupPage::Fixtures => Page::Fixtures,
            SetupPage::Tools => Page::Tools,
            SetupPage::Settings | SetupPage::Machine | SetupPage::Post => Page::Settings,
        }
    }
}

impl From<Page> for SetupPage {
    fn from(p: Page) -> SetupPage {
        match p {
            Page::Settings => SetupPage::Settings,
            Page::Fixtures => SetupPage::Fixtures,
            Page::Tools => SetupPage::Tools,
        }
    }
}

/// The place of one project: the row, its page and the orbit of the view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Place {
    pub(crate) spot: Spot,
    /// The page of a setup row. A file of an older build has none: Settings.
    #[serde(default)]
    pub(crate) page: Page,
    /// Target X, Y, Z, yaw, pitch and distance of the orbit camera.
    pub(crate) camera: [f64; 6],
}

impl Place {
    /// A camera that can be used: every number finite, a distance above zero
    /// and within the one limit of the camera.
    pub(crate) fn camera_ok(&self) -> bool {
        self.camera.iter().all(|v| v.is_finite()) && self.camera[5] > 0.0 && self.camera[5] <= MAX_DIST
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Places {
    entries: Vec<(String, Place)>,
}

/// The file of the places: beside the preferences file. `None` when the
/// session keeps no preferences file (tests, a browser build).
pub(crate) fn file_of(prefs: Option<&Path>) -> Option<PathBuf> {
    prefs?.parent().map(|d| d.join("places.json"))
}

/// The key of a project: its path, made absolute where the file exists.
fn key_of(project: &Path) -> String {
    std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf()).to_string_lossy().into_owned()
}

/// The kept places. No file is no places; a file that cannot be read or does not parse is an error that names
/// it, so that a read says so in the log and a write leaves the file as it is (like the panel setups file).
fn read_all(file: &Path) -> Result<Places, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{} is not valid: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Places::default()),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

/// The place kept for `project`, if any.
pub(crate) fn read(file: &Path, project: &Path) -> Option<Place> {
    let key = key_of(project);
    match read_all(file) {
        Ok(all) => all.entries.into_iter().find(|(k, _)| *k == key).map(|(_, p)| p),
        Err(why) => {
            diag_warn!("no place is used - the file is kept as it is: {why}");
            None
        }
    }
}

/// Keep `place` for `project`: it becomes the newest entry; the oldest
/// entries past [`MAX`] go. The write is atomic (temp file, then rename). A
/// file that cannot be read is not written over: it is kept as it is.
pub(crate) fn write(file: &Path, project: &Path, place: Place) -> Result<(), String> {
    // A number that is not finite would be written as `null`, and then no place of any project could be read.
    if !place.camera_ok() {
        return Err("the camera of the place cannot be used".to_owned());
    }
    let key = key_of(project);
    let mut all = read_all(file).map_err(|why| format!("the file is kept as it is: {why}"))?;
    all.entries.retain(|(k, _)| *k != key);
    all.entries.insert(0, (key, place));
    all.entries.truncate(MAX);
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    camcraft_app::machine::store::write_atomic(file, &text).map_err(|e| format!("{e:?}"))
}

impl State {
    /// The place of the window now.
    pub(crate) fn place_now(&self) -> Place {
        let c = &self.cam;
        let page = match &self.ui_target {
            UiTarget::SetupNode(_, p) => (*p).into(),
            _ => Page::default(),
        };
        Place { spot: Spot::of(&self.ui_target), page, camera: [c.target[0], c.target[1], c.target[2], c.yaw, c.pitch, c.dist] }
    }

    /// After a save: keep the place for `project`. A failed write is logged
    /// and changes nothing else (the save itself stands).
    pub(crate) fn remember_place(&mut self, project: &Path) {
        let Some(file) = file_of(self.prefs_store.as_deref()) else { return };
        if let Err(why) = write(&file, project, self.place_now()) {
            diag_warn!("the place of {} was not kept: {why}", project.display());
        }
    }

    /// After an open: go to the place kept for `project`, when it still fits
    /// the document, all of it: a row that is gone, or a camera that cannot
    /// be used, leaves the project as it opens (framed, on the Setup home).
    /// View state only: no command, no unsaved mark.
    pub(crate) fn restore_place(&mut self, project: &Path) {
        let Some(place) = file_of(self.prefs_store.as_deref()).and_then(|f| read(&f, project)) else { return };
        let t = place.spot.target(place.page);
        if !place.camera_ok() || (t != UiTarget::None && !t.resolves_in(&self.world)) {
            return;
        }
        let [x, y, z, yaw, pitch, dist] = place.camera;
        // The orbit was kept in the frame of the machine of the project: take that frame now, or the next frame
        // of the viewport finds another one and puts the home view back (`view_frame::sync`).
        let kept = Camera { target: [x, y, z], yaw, pitch, dist, frame: ViewFrame::of(self), ..self.cam };
        // A place on the Setup home fits every document: a file that was replaced by another part may have
        // nothing at the kept view. Then the project opens framed.
        if t == UiTarget::None && crate::view_clear::scene_box(self).is_some_and(|b| !crate::view_clear::sees(&kept, b)) {
            return;
        }
        self.cam = kept;
        if t != UiTarget::None {
            crate::actions::target(self, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: usize) -> Place {
        Place { spot: Spot::Operation(format!("Op{n}")), page: Page::Settings, camera: [1.0, 2.0, 3.0, 0.5, 0.25, 90.0 + n as f64] }
    }

    #[test]
    fn a_place_round_trips_and_the_newest_wins() {
        let dir = std::env::temp_dir().join(format!("camcraft-places-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("places.json");
        let _ = std::fs::remove_file(&file);
        let job = dir.join("job.camproj");
        assert_eq!(read(&file, &job), None, "no place before a save");
        assert!(write(&file, &job, place(1)).is_ok());
        assert!(write(&file, &job, place(2)).is_ok());
        assert_eq!(read(&file, &job), Some(place(2)), "the newest place of a project");
        for n in 0..MAX + 3 {
            assert!(write(&file, &dir.join(format!("other{n}.camproj")), place(n)).is_ok());
        }
        assert_eq!(read(&file, &job), None, "the oldest entries past MAX go");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_camera_is_not_used() {
        let mut p = place(1);
        assert!(p.camera_ok());
        p.camera[5] = 0.0;
        assert!(!p.camera_ok(), "a distance of zero");
        p.camera[5] = 10.0;
        p.camera[0] = f64::NAN;
        assert!(!p.camera_ok(), "a number that is not finite");
    }

    #[test]
    fn a_spot_names_the_row_and_comes_back_as_its_target() {
        for t in [UiTarget::Operation("Pocket1".into()), UiTarget::Tool("EM-6".into()), UiTarget::Model("Block".into())] {
            assert_eq!(Spot::of(&t).target(Page::Settings), t);
        }
        assert_eq!(Spot::of(&UiTarget::SetupNode("Setup1".into(), SetupPage::Post)), Spot::Setup("Setup1".into()));
        assert_eq!(Spot::of(&UiTarget::Stock), Spot::Home, "a page with no row of its own opens the Setup home");
        assert_eq!(Spot::of(&UiTarget::Tool(String::new())), Spot::Home);
    }

    #[test]
    fn a_distance_past_the_limit_of_the_camera_is_not_used() {
        let mut p = place(1);
        p.camera[5] = MAX_DIST;
        assert!(p.camera_ok(), "the limit itself");
        p.camera[5] = MAX_DIST * 1.000_001;
        assert!(!p.camera_ok(), "one step past it");
    }

    #[test]
    fn a_file_of_an_older_build_has_no_page_and_reads_as_settings() {
        let old = r#"{"entries":[["/job.camproj",{"spot":{"kind":"Setup","name":"Setup1"},"camera":[0,0,0,1,0.5,90]}]]}"#;
        let all: Places = serde_json::from_str(old).expect("an older file reads");
        assert_eq!(all.entries[0].1.page, Page::Settings);
        assert_eq!(all.entries[0].1.spot.target(all.entries[0].1.page), UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
        for page in [SetupPage::Fixtures, SetupPage::Tools, SetupPage::Settings] {
            assert_eq!(SetupPage::from(Page::from(page)), page, "{page:?}");
        }
        for window in [SetupPage::Post, SetupPage::Machine] {
            assert_eq!(Page::from(window), Page::Settings, "{window:?} is a window, not a page: a place never opens it");
        }
    }

    #[test]
    fn a_broken_file_is_an_error_that_names_it_and_a_write_leaves_it_as_it_is() {
        let dir = std::env::temp_dir().join(format!("camcraft-places-broken-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("places.json");
        std::fs::write(&file, "[1, 2").expect("the broken file");
        let why = read_all(&file).err().expect("a broken file is an error");
        assert!(why.contains("places.json"), "{why}");
        assert_eq!(read(&file, &dir.join("job.camproj")), None);
        let refused = write(&file, &dir.join("job.camproj"), place(1)).expect_err("not written over");
        assert!(refused.contains("kept as it is"), "{refused}");
        assert_eq!(std::fs::read_to_string(&file).expect("still there"), "[1, 2");
        let _ = std::fs::remove_file(&file);
        assert!(read_all(&file).is_ok_and(|p| p.entries.is_empty()), "no file is no places");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_camera_that_cannot_be_used_is_not_written() {
        let dir = std::env::temp_dir().join(format!("camcraft-places-nan-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("places.json");
        let _ = std::fs::remove_file(&file);
        let mut p = place(1);
        p.camera[0] = f64::NAN;
        assert!(write(&file, &dir.join("job.camproj"), p).is_err());
        assert!(!file.exists(), "nothing is written");
        assert!(write(&file, &dir.join("job.camproj"), place(2)).is_ok());
        assert!(read_all(&file).is_ok(), "the file stays readable");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
