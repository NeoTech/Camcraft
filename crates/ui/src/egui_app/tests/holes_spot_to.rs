//! #897: the drill page's spot-to-diameter field - the row shows only for that cycle, it writes the
//! draft, and Apply refuses a spot to a diameter with no diameter by name. Behaviour only: labels,
//! values, commands.
use super::*;

const OP: &str = "Drill";

fn page() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    rack(st, &["DR-0400"]);
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == OP).unwrap();
    st.pending.push_back(CommandKind::CreateOperation {
        name: OP.into(),
        tool: "DR-0400".into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Operation(OP.into()));
    st.op_tab = super::super::op_tabs::SEC_PASSES;
    h.run_steps(3);
    h
}

fn set_cycle(h: &mut Harness<'static, ShellUi>, c: camcraft_app::drilling::CycleChoice) {
    match &mut h.state_mut().state.op_ui.params {
        OpParams::Drill { cycle, .. } => *cycle = c,
        _ => panic!("a drill page"),
    }
    h.run_steps(3);
}

#[test]
fn the_spot_diameter_row_shows_only_for_a_spot_to() {
    let _g = snapshot_guard();
    let mut h = page();
    assert_eq!(h.query_all_by_label("Spot diameter").count(), 0, "no row on a plain drill");
    assert_eq!(h.query_all_by_label("Allow tip below hole floor").count(), 0);
    set_cycle(&mut h, crate::operations::cycle_from_index(11));
    assert_eq!(h.query_all_by_label("Spot diameter").count(), 1, "text {:?}", structural::painted(&h));
    assert_eq!(h.query_all_by_label("Allow tip below hole floor").count(), 1);
    set_cycle(&mut h, camcraft_app::drilling::CycleChoice::Spot);
    assert_eq!(h.query_all_by_label("Spot diameter").count(), 0, "the row leaves with the cycle");
    assert_eq!(h.query_all_by_label("Allow tip below hole floor").count(), 0);
    // A spot cycle never pecks: the Peck depth row stays for the drilling cycles only.
    assert_eq!(h.query_all_by_label("Peck depth").count(), 0, "no peck row on a plain Spot");
    set_cycle(&mut h, crate::operations::cycle_from_index(11));
    assert_eq!(h.query_all_by_label("Peck depth").count(), 0, "no peck row on a spot to a diameter");
    set_cycle(&mut h, camcraft_app::drilling::CycleChoice::Peck);
    assert_eq!(h.query_all_by_label("Peck depth").count(), 1, "the peck row stays on a Peck cycle");
}

#[test]
fn the_spot_floor_opt_in_rides_apply_and_undo() {
    let _g = snapshot_guard();
    let mut h = page();
    let choice = crate::operations::cycle_from_index(11);
    let stated = match choice {
        camcraft_app::drilling::CycleChoice::SpotTo { .. } => camcraft_app::drilling::CycleChoice::spot_to(4.0).unwrap().with_tip_below_hole_floor(true),
        _ => panic!("spot to"),
    };
    set_cycle(&mut h, stated);
    let st = &mut h.state_mut().state;
    st.apply_operation_params(OP);
    st.drain_actions();
    let e = model::find_by_name(&st.world, OP).expect("operation");
    assert!(matches!(model::operation_of(&st.world, &e).expect("operation").params, OpParams::Drill { cycle, .. } if cycle.allows_tip_below_hole_floor()));
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    assert!(matches!(model::operation_of(&st.world, &e).expect("operation").params, OpParams::Drill { cycle, .. } if !cycle.allows_tip_below_hole_floor()));
}

#[test]
fn apply_refuses_a_spot_to_with_no_diameter_and_takes_one_with_a_diameter() {
    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, crate::operations::cycle_from_index(11));
    let st = &mut h.state_mut().state;
    st.apply_operation_params(OP);
    st.drain_actions();
    assert!(st.status.contains("needs a diameter"), "refused by name: {}", st.status);

    let stated = camcraft_app::drilling::CycleChoice::SpotTo { mouth_um: 4000, allow_tip_below_hole_floor: false };
    set_cycle(&mut h, stated);
    let st = &mut h.state_mut().state;
    st.apply_operation_params(OP);
    st.drain_actions();
    assert_eq!(st.status, format!("{OP}: 1 edit applied"));
    let e = model::find_by_name(&st.world, OP).expect("the operation");
    match model::operation_of(&st.world, &e).expect("operation").params {
        OpParams::Drill { cycle, .. } => assert_eq!(cycle, stated),
        _ => panic!("a drill operation"),
    }
}

/// The solid-law fixture yields the two gouges and two rapids in the issue.
/// The UI displays those real findings; opt in to save PNGs with CAMCRAFT_10427_SHOTS_OUT.
#[test]
fn spot_to_two_gouges_and_two_rapids_in_issues() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath};
    use camcraft_app::geometry::{Point3, cube};
    use camcraft_app::verify::{Cutter, SolidLaw, SpotCone, ToolGeom, Warning, solid_hits_spotted};
    use egui_kittest::kittest::Queryable;

    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, camcraft_app::drilling::CycleChoice::spot_to(5.5).unwrap());
    let st = &mut h.state_mut().state;
    st.apply_operation_params(OP);
    st.drain_actions();
    let cone = SpotCone { xy: camcraft_app::geo2d::Point2::new(0.0, 0.0), mouth_z: 12.0, tip_z: 9.25, radius: 2.75 };
    let g = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 12.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 10.0, holder_len: 60.0 };
    let cutter = Cutter { tip_angle: 90.0, ..Cutter::flat(&g) };
    let law = SolidLaw { step: 0.25, allow: 0.01, hole_walls: false };
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 14.0), Point3::new(0.0, 0.0, 9.25), Some(80.0)),
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 12.1), Point3::new(4.0, 0.0, 12.1), None),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 14.0), Point3::new(0.0, 0.0, 9.25), Some(80.0)),
        Move::new(MoveKind::Rapid, Point3::new(4.0, 0.0, 12.1), Point3::new(0.0, 0.0, 12.1), None),
    ]);
    let outside = cube(Point3::new(2.4, -0.5, 12.05), Point3::new(2.8, 0.5, 12.85));
    let warnings = solid_hits_spotted(&path, &outside.facets, &cutter, &law, &[], &[cone]);
    assert_eq!(warnings, [Warning::Gouge { at: 0 }, Warning::RapidInPart { at: 1 },
        Warning::Gouge { at: 2 }, Warning::RapidInPart { at: 3 }]);
    let st = &mut h.state_mut().state;
    let e = model::find_by_name(&st.world, OP).expect("Drill operation");
    let mut op = model::operation_of(&st.world, &e).expect("Drill params");
    op.stamp = Some(camcraft_app::operation::op_stamp(&st.world, &op, OP).expect("fixture stamp"));
    e.entity_view(&st.world).set(op);
    e.entity_view(&st.world).set(camcraft_app::schema::Toolpath::new(path, warnings));
    st.doc_version += 1;
    h.run_steps(3);
    super::issues_card::open_card(&mut h);
    let row = crate::egui_app::issues_card::rows::collect(&h.state().state).into_iter().find(|r| r.operation() == Some(OP)).expect("Drill's warning row");
    let title = row.title().to_owned();
    h.get_by_role_and_label(egui::accesskit::Role::DisclosureTriangle, &title).click();
    h.run_steps(3);
    let text = structural::painted(&h);
    for line in ["the tool cuts into the finished part, on 2 moves", "the tool meets the part on a rapid move, on 2 moves"] {
        assert!(text.iter().any(|(s, _)| s == line), "{line}: {text:?}");
    }
    if let Some(out) = std::env::var_os("CAMCRAFT_10427_SHOTS_OUT").map(std::path::PathBuf::from) {
        let _gpu = crate::headless_gpu::gpu_guard();
        std::fs::create_dir_all(&out).expect("screenshot directory");
        let file = out.join("10427-issues.png");
        h.render().expect("render warnings").save(&file).expect("save warning screenshot");
        assert!(std::fs::metadata(file).expect("warning PNG").len() > 1000);
    }
}
