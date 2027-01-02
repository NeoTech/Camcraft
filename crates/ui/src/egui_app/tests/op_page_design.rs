//! #9679: the design of each operation page is a text file,
//! `crates/ui/tests/design/<kind>.txt`, and each page that is drawn is
//! compared with it. The text is read from the live layout: the header, each
//! group in its order, each row with its label, its control and the field
//! that the control really edits (the test edits it), and the columns and
//! gaps in points. No number of the document is in the text, so a change of
//! a generator or of a seed leaves the files as they are.
//!
//! A design that changes on purpose:
//! `CAMCRAFT_DESIGN_FILES=write cargo test -p camcraft-ui --lib op_page_design`
//! writes the files again, and the diff of the pull request shows the change.
//!
//! The rows are those of a new operation of each kind with all its groups
//! open. A row that another choice shows is not in the file.
//! Gate map: covers ui::egui_app::op_page, ui::egui_app::layout, ui::egui_app::params_page, ui::egui_app::heights_page,
//! ui::egui_app::feeds_page, ui::egui_app::op_tabs, ui::egui_app::tool_cutting_rows.
//! Provenance: our own layout law over the AccessKit tree; no vendor material.

use std::path::PathBuf;

use camcraft_app::operation::OpType;

use super::*;
use crate::egui_app::op_page::table::{PAGES, page_of};

#[path = "op_page_design/read.rs"]
mod read;
#[path = "op_page_design/text.rs"]
mod text;
#[path = "op_page_design/trial_tests.rs"]
mod trial_tests;

use read::Design;

type H = Harness<'static, ShellUi>;

/// The variable that writes the files in place of the comparison.
const WRITE: &str = "CAMCRAFT_DESIGN_FILES";

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/design")
}

/// A new operation of `kind` on its page, each group open, in a window with
/// room for all of them (a page that does not fit folds its first groups).
fn page(kind: OpType) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 3600.0)).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    // The seed has an end mill only.
    let fits = kind.info().tool_kinds;
    let tool = camcraft_app::tools::catalog().into_iter().filter(|(_, t)| fits.first() == Some(&t.kind) && t.tip_form.is_sharp()).min_by(|a, b| a.0.cmp(b.0));
    let (tool, _) = tool.expect("the catalog has a tool for the kind");
    let state = &mut h.state_mut().state;
    rack(state, &[tool]);
    let made = state.next_operation_name(kind.info().label).expect("a free name");
    crate::actions::add_operation_with(state, kind.ordinal(), tool);
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    assert!(camcraft_app::model::find_by_name(&state.world, &made).is_some(), "{kind:?}: no operation: {}", *state.status);
    crate::actions::target(state, UiTarget::Operation(made));
    h.run_steps(3);
    assert_eq!(h.state().state.op_ui.params.kind(), kind, "the page shows the kind");
    for group in page_of(kind).expect("a kind of the table").groups {
        h.state_mut().state.op_groups.set_open(kind, group.id.section(), true);
    }
    h.run_steps(4);
    h
}

fn check(kind: OpType, file: &str) {
    let mut h = page(kind);
    let design = Design::read(&mut h, kind);
    let now = text::write(&design);
    let path = folder().join(format!("{file}.txt"));
    if std::env::var(WRITE).is_ok_and(|v| v == "write") {
        std::fs::create_dir_all(folder()).expect("the design folder");
        std::fs::write(&path, &now).expect("the design file");
    }
    let faults = design.faults();
    assert!(faults.is_empty(), "{kind:?}: the page breaks a rule of each page:\n{}", faults.join("\n"));
    let old = OLD_PARTS.iter().find(|(k, _)| *k == kind).map_or(&[][..], |(_, parts)| *parts);
    let drawn = design.old_parts();
    let new: Vec<_> = drawn.iter().filter(|p| !old.contains(&p.as_str())).collect();
    let gone: Vec<_> = old.iter().filter(|p| !drawn.contains(**p)).collect();
    assert!(new.is_empty(), "{kind:?}: the page draws an old part, use the rows and cards of the page: {new:?}");
    assert!(gone.is_empty(), "{kind:?}: these old parts are gone, take them out of `OLD_PARTS`: {gone:?}");
    let held = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    let changed = text::changed_lines(&held, &now);
    assert!(
        changed.is_empty(),
        "{kind:?}: the page is not the design of tests/design/{file}.txt (- the file, + the page):\n{}\n\
         If the change is wanted, write the files again with {WRITE}=write and show the diff to a UI owner.",
        changed.join("\n")
    );
}

/// The old parts that pages still draw (#9679): the fold headers of egui and
/// the old height editors (`height_editor`). The list only gets shorter: a
/// part that is gone leaves it, and no part comes to it.
const OLD_PARTS: &[(OpType, &[&str])] = &[
    (OpType::Face, &["height Clearance Z", "height Cut Z"]),
    (OpType::Pocket, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Drill, &["height Clearance Z", "height R plane (feed starts here)"]),
    (OpType::Adaptive2D, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Finish3D, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Slot, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Circular, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Bore, &["height Clearance Z", "height R plane (feed starts here)"]),
    (OpType::Thread, &["height Clearance Z", "height R plane (feed starts here)"]),
    (OpType::Pocket3D, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Chamfer2D, &["height Clearance Z", "height Top Z"]),
    (OpType::Deburr, &["height Clearance Z", "height Window Bottom Z", "height Window Top Z"]),
    (OpType::Trace, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Engrave, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::VCarve, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::Offset2D, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::TrochoidalSlot, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
    (OpType::SlotUndercut, &["height Bottom Z", "height Clearance Z", "height Top Z"]),
];

/// One test for each kind, so that a failure names the page, and the list of
/// the files.
macro_rules! designs {
    ($($file:ident: $kind:ident,)*) => {
        const FILES: &[(OpType, &str)] = &[$((OpType::$kind, stringify!($file)),)*];
        $(#[test]
        fn $file() {
            check(OpType::$kind, stringify!($file));
        })*
    };
}

designs! {
    contour: Contour,
    face: Face,
    pocket: Pocket,
    drill: Drill,
    adaptive_2d: Adaptive2D,
    finish_3d: Finish3D,
    slot: Slot,
    circular: Circular,
    bore: Bore,
    thread: Thread,
    pocket_3d: Pocket3D,
    chamfer_2d: Chamfer2D,
    deburr: Deburr,
    trace: Trace,
    engrave: Engrave,
    v_carve: VCarve,
    offset_2d: Offset2D,
    trochoidal_slot: TrochoidalSlot,
    slot_undercut: SlotUndercut,
}

/// A kind that comes on the page needs its file, and no file stays for a
/// kind that left.
#[test]
fn each_page_of_the_table_has_a_design_file() {
    for page in PAGES {
        assert!(FILES.iter().any(|(kind, _)| *kind == page.kind), "{:?} has no design file: add it to `designs!`", page.kind);
    }
    assert_eq!(FILES.len(), PAGES.len(), "a design for each page, and no more");
    if std::env::var(WRITE).is_ok() {
        return;
    }
    for entry in std::fs::read_dir(folder()).expect("tests/design").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let known = name.strip_suffix(".txt").is_some_and(|n| FILES.iter().any(|(_, file)| *file == n));
        assert!(known, "tests/design/{name} is the design of no page");
    }
}
