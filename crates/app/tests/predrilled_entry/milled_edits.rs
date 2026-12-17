//! #6483: cache invalidation for edits to a milled opener, using our own pocket fixture.

use super::*;
use camcraft_app::commands::ChangeTool;
use camcraft_app::operation::{OpStatus, status_of};
use camcraft_app::tools::ToolKind;

#[test]
fn changing_only_the_openers_kind_invalidates_the_pocket() {
    let (world, mut h) = roughing_job(false);
    let pocket = model::find_by_name(&world, "P1").expect("pocket");
    assert_eq!(status_of(&world, &pocket), OpStatus::Ok);

    // Keep the diameter, flat profile and cached moves. The tool kind
    // alone now excludes this operation as a milled starter.
    let mut tool = model::find_by_name(&world, OPENER)
        .and_then(|e| model::tool_of(&world, &e))
        .expect("opener");
    tool.kind = ToolKind::Counterbore;
    h.execute(
        &world,
        ChangeTool::new(&world, OPENER, tool).expect("change kind"),
    );
    assert_eq!(status_of(&world, &pocket), OpStatus::Stale);
    h.undo(&world);
    assert_eq!(status_of(&world, &pocket), OpStatus::Ok);
}

#[test]
fn narrowing_the_bore_invalidates_the_pocket_and_refuses_strict_regeneration() {
    let (world, mut h) = world();
    create(&world, &mut h, "B1", "EM-0400-2FL", bore(3.0));
    generate(&world, &mut h, "B1");
    let params = only(waterline(pocket(true)));
    create(&world, &mut h, "P1", "EM-0400-2FL", params);
    let path = generate(&world, &mut h, "P1");
    assert_eq!(centre_plunges(&path), vec![16.0, FLOOR]);
    let pocket = model::find_by_name(&world, "P1").expect("pocket");
    let edit = EditOperationParams::new(&world, "B1", bore(2.05)).expect("narrow the bore");
    h.execute(&world, edit);
    // The pocket depends on the cached moves, which change at regeneration.
    let opener = model::find_by_name(&world, "B1").expect("bore");
    assert_eq!(status_of(&world, &opener), OpStatus::Stale);
    let error = posting::program_ops(&world).expect_err("stale bore");
    assert!(
        error.contains("B1: inputs moved since generation"),
        "{error}"
    );
    generate(&world, &mut h, "B1");
    assert_eq!(status_of(&world, &pocket), OpStatus::Stale);
    let error = posting::program_ops(&world).expect_err("stale pocket");
    assert!(
        error.contains("P1: inputs moved since generation"),
        "{error}"
    );
    let why = GenerateOperation::new(&world, "P1")
        .err()
        .expect("narrow bore must refuse the plunge")
        .to_string();
    assert!(
        why.contains("entry refused: pre-drilled only is on") && why.contains("4.100 mm across"),
        "{why}"
    );
    assert_eq!(status_of(&world, &pocket), OpStatus::Stale);
}
