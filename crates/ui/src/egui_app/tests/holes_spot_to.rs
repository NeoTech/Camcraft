//! #897: the drill page's spot-to-diameter field - the row shows only for that cycle, it writes the
//! draft, and Apply refuses a spot to a diameter with no diameter by name. Behaviour only: labels,
//! values, commands.
use super::*;

const OP: &str = "Drill";

fn page() -> Harness<'static, ShellUi> {
    page_with_tool("DR-0400")
}

fn page_with_tool(tool: &str) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    if tool == "SPOT90" {
        let base = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0400").unwrap().1;
        let tool = camcraft_app::tools::Tool {
            kind: camcraft_app::tools::ToolKind::SpotDrill, diameter: 8.0, shank_d: 8.0, tip_angle: 90.0,
            flute_len: 35.0, ..base
        };
        st.pending.push_back(CommandKind::AddTool { name: "SPOT90".into(), tool });
        st.drain_actions();
    } else {
        rack(st, &[tool]);
    }
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == OP).unwrap();
    st.pending.push_back(CommandKind::CreateOperation {
        name: OP.into(),
        tool: tool.into(),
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

/// The seeded shell's stock is replaced with a blind bore deeper than the stated floor (safe opt-in).
fn bore_mesh() -> camcraft_app::geometry::Mesh {
    use camcraft_app::geometry::{Mesh, Point3, Triangle};
    let meridian = [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (2.5, 20.0), (2.5, 15.0), (0.0, 15.0)];
    let point = |j: usize, r: f64, z: f64| {
        let a = std::f64::consts::TAU * j as f64 / 64.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut facets = Vec::new();
    for s in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (s[0], s[1]);
        for j in 0..64 {
            let (a1, a2, b1, b2) = (point(j, ra, za), point(j + 1, ra, za), point(j, rb, zb), point(j + 1, rb, zb));
            if ra <= 1e-12 {
                facets.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                facets.push(Triangle::new(a1, a2, b2));
            } else {
                facets.push(Triangle::new(a1, a2, b2));
                facets.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    Mesh::from_facets(facets)
}

/// UI evidence of the real default refusal and the same operation after its opt-in.
#[test]
fn spot_to_floor_refusal_and_opt_in_screenshots() {
    use camcraft_app::drilling::{CycleChoice, Hole};
    use camcraft_app::geo2d::Point2;
    use camcraft_app::operation::Height;
    use camcraft_app::stock::StockShape;
    use egui_kittest::kittest::NodeT;

    let _g = snapshot_guard();
    let mut h = page_with_tool("SPOT90");
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 20.0, dy: 20.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    st.pending.push_back(CommandKind::DeleteByName("Block".into()));
    st.drain_actions();
    assert!(model::find_by_name(&st.world, "Block").is_none(), "{}", st.status);
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("Bore", bore_mesh()));
    st.drain_actions();
    if let OpParams::Drill { holes, top_z, clearance_z, .. } = &mut st.op_ui.params {
        *holes = vec![Hole { xy: Point2::new(0.0, 0.0), radius: 2.5, entry_z: 20.0, floor_z: 17.0, through: false, stepped: false }];
        *top_z = Height::fixed(22.0);
        *clearance_z = Height::fixed(40.0);
    } else {
        panic!("Drill page");
    }
    set_cycle(&mut h, CycleChoice::spot_to(6.3).unwrap());
    let st = &mut h.state_mut().state;
    let params = st.op_ui.params.clone();
    st.history.execute(&st.world, camcraft_app::commands::EditOperationParams::with_source(&st.world, OP, params, SrcRef::Entity("Bore".into())).expect("bore source"));
    st.sync_ops_ui();
    st.drain_actions();
    st.pending.push_back(CommandKind::GenerateOperation(OP.into()));
    st.drain_actions();
    assert!(st.status.contains("see Issues"), "{}", st.status);
    let why = camcraft_app::commands::GenerateOperation::new(&st.world, OP).err().expect("floor refusal").to_string();
    assert!(why.contains("spot at (0, 0) to dia. 6.3 needs 3.150 mm of depth, but the hole has 3.000 mm to its floor"), "{why}");
    h.run_steps(3);
    super::issues_card::open_card(&mut h);
    shot(&mut h, "10427-before.png");

    let opt = h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Allow tip below hole floor");
    opt.click();
    h.run_steps(3);
    assert_eq!(h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Allow tip below hole floor").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
    let st = &mut h.state_mut().state;
    st.apply_operation_params(OP);
    st.drain_actions();
    st.pending.push_back(CommandKind::GenerateOperation(OP.into()));
    st.drain_actions();
    let e = model::find_by_name(&st.world, OP).expect("Drill operation");
    if model::toolpath_of(&st.world, &e).is_none() {
        let why = camcraft_app::commands::GenerateOperation::new(&st.world, OP).err().expect("generation refusal");
        panic!("generation refusal: {why}");
    }
    let path = model::toolpath_of(&st.world, &e).unwrap_or_else(|| panic!("generated path: {}", st.status));
    assert!(path.path.cycles.iter().any(|c| (c.bottom_z - 16.85).abs() < 1e-9), "{:?}", path.path.cycles);
    assert!(path.warnings.is_empty(), "{:?}", path.warnings);
    assert!(st.status.starts_with("Drill is ready:") && st.status.contains("no warnings"), "{}", st.status);
    h.run_steps(3);
    shot(&mut h, "10427-after.png");
}

fn shot(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(out) = std::env::var_os("CAMCRAFT_10427_SHOTS_OUT").map(std::path::PathBuf::from) {
        let _gpu = crate::headless_gpu::gpu_guard();
        std::fs::create_dir_all(&out).expect("screenshot directory");
        let file = out.join(name);
        h.render().expect("render spot screenshot").save(&file).expect("save spot screenshot");
        assert!(std::fs::metadata(file).expect("spot PNG").len() > 1000);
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
    shot(&mut h, "10427-issues.png");
}
