//! The `check` suite of `camcraft-simview` (#2586): the `camcraft-sim`
//! binary run as a user runs it, each exit code and finding pinned.
//! Provenance: our own test layout (AGENTS.md "New tests join a directory
//! suite"); each module keeps its own provenance and Gate map.

mod bundle_cmd;
mod catalog;
mod cl_cmd;
mod exits;
mod findings;
mod g10_frame;
// #2588: `--job`.
mod job;
mod job_drill;
mod job_project;
mod job_shapes;
mod linuxcnc_dialect;
// #4124: the shipped machine files that nest their head under Z.
mod shipped_nested;
// #9517: a part of the generated machine model that has no body.
mod model_bodies;
// #3641: a `.mch` that states a URDF machine model.
mod urdf;
mod urdf_mill;
// #2587: what the window shows, and (feature `window`) the window itself.
mod viewer;
// #2587: the 3D playback, with no UI and in the window.
mod playback;
// #2587: the sections cut at an A index.
mod indexed_play;
// #2587: the machine at the playhead.
mod machine_pose;
// #9456: the tools of a run as the window lists them, with no UI.
mod tool_rows;
// #9060: the tool length between the tip and the spindle nose.
mod gauge;
// #9456: what the window reads out at the playhead.
mod readout;
// #9456: the path of the tool, with no UI.
mod path;
#[cfg(feature = "window")]
mod window;
// #9456: the cards over the 3D view.
#[cfg(feature = "window")]
mod window_cards;
#[cfg(feature = "window")]
mod window_contrast;
// #9456: the view cube of the 3D view.
#[cfg(feature = "window")]
mod window_cube;
// #9456: the path of the tool follows the playhead and the eye.
#[cfg(feature = "window")]
mod window_follow;
// #9456: the key to the lines of the path, in the ribbon.
#[cfg(feature = "window")]
mod window_key;
// #9456: the layout of the window.
#[cfg(feature = "window")]
mod window_layout;
#[cfg(feature = "window")]
mod window_look;
// #9456: what a screen reader gets of the window.
#[cfg(feature = "window")]
mod window_names;
// #9456: the path of the tool over the picture.
#[cfg(feature = "window")]
mod window_path;
#[cfg(feature = "window")]
mod window_playback;
// #9456: the top bar and the ribbon.
#[cfg(feature = "window")]
mod window_ribbon;
#[cfg(feature = "window")]
mod window_machine;
// #9456: the drawing of a tool in its pop-up.
#[cfg(feature = "window")]
mod window_tool_drawing;
// #9456: the pop-up of a tool.
#[cfg(feature = "window")]
mod window_tool_popup;
// #9456: the tool list of the window.
#[cfg(feature = "window")]
mod window_tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The repository root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A path under the repository root, as a string.
pub fn at(rel: &str) -> String {
    root().join(rel).to_string_lossy().into_owned()
}

/// The test machine with a part tree, strokes and a spindle body.
pub fn tree_mch() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vmc-tree.mch").to_string_lossy().into_owned()
}

/// Write `body` to a temporary file named for this process and `name`.
pub fn tmp(name: &str, body: &str) -> String {
    let p = std::env::temp_dir().join(format!("cc-simview-{}-{name}", std::process::id()));
    std::fs::write(&p, body).expect("write fixture");
    p.to_string_lossy().into_owned()
}

/// Run `camcraft-sim check` with `args`.
pub fn check(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_camcraft-sim")).arg("check").args(args).output().expect("spawn")
}

/// The stdout and stderr of `o`, for a failure message.
pub fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A fanuc-style 3-axis program: one 10 mm tool cuts a 2 mm slot
/// from X-30 to X30 at Y0. `extra` goes after the slot (line 12 on).
pub fn program(extra: &str) -> String {
    format!(
        "%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-2. F300.\nG1 X30. F600.\n{extra}G0 Z10.\nM5\nM30\n%\n"
    )
}

/// The stock and tool arguments that fit [`program`].
pub const STOCK: &str = "-40,-20,-10,40,20,0";
pub const TOOLS: &str = "T1=10:flute=20:holder=40x50:center-cut";

// #4723: the `--passive-m` flag.
mod passive_m;

// #9044: the corner smoothing words in the report.
mod smoothing;

// #5091: the `--indexed-a` flag.
mod indexed_a;

// #5120: the indexed-A sections judged against the stock and the travel.
mod indexed_judge;

// #4784: the `--comp` flag (the stated D reading of a G41/G42 program).
mod comp_reading;

// #7967: a straight plunge that the tool cannot make.
mod entry;

// #9516: the fixture law of a run that states no fixture.
mod no_fixture;

// #2587: the play seed of a posted program (no world, no UI).
mod play_seed;

// #9519: the cutter ends of the T map.
mod tmap_ends;

// #9577: a tool of the T map that is no cylinder (`form`).
mod tmap_form;

// #9518: the tool length compensation (`G43 H`, `G49`, `--length-comp`).
mod length_comp;
