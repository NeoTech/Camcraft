//! The measured cases of a cut deeper than the flutes (21 Dec): a contour 34 mm
//! deep with a 10 mm mill that has 15 mm of flutes, through the real generator
//! and the real post. The row's way out must be one that works.
//! Gate map: covers ui::egui_app::issues_card (causes, op_rows).
//! Provenance: our own cases; no HSMWorks material involved.

use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType};
use camcraft_app::tools::Tool;
use camcraft_app::{machining2d::{Lead, Side}, sketch, stock::StockShape};

use super::*;
use crate::egui_app::issues_card::causes::STEPDOWN_FIELD;
use crate::egui_app::issues_card::rows::{Fix, IssueRow, collect};
use crate::operation_state::Word;

fn dxf() -> String {
    let (x, y) = (20.0, 15.0);
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n{}\n20\n{}\n10\n{x}\n20\n{}\n10\n{x}\n20\n{y}\n10\n{}\n20\n{y}\n0\nENDSEC\n0\nEOF\n",
        -x, -y, -y, -x
    )
}

/// The word, the row and the post of a 34 mm deep contour.
fn case(stepdown: f64, shank_d: f64) -> (Word, Option<IssueRow>, bool) {
    let mut st = job(stepdown, shank_d);
    let e = model::find_by_name(&st.world, "O1").expect("op");
    let word = crate::operation_state::OperationState::of(&st.world, &e).word;
    let row = collect(&st).into_iter().find(|r| r.op.as_deref() == Some("O1"));
    (word, row, camcraft_app::posting::post_setup_unwritten(&st.world).is_ok())
}

/// The job of [`case`], generated.
fn job(stepdown: f64, shank_d: f64) -> State {
    let mut st = State::new();
    st.run(CommandKind::SetStock { shape: StockShape::Box { dx: 80.0, dy: 60.0, dz: 40.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let plate = ImportDxf::from_bytes(&st.world, None, "plate.dxf", dxf().as_bytes(), &DxfOptions::default()).expect("dxf");
    st.history.execute(&st.world, plate);
    let chain = sketch::find(&st.world, "plate").expect("sketch").1.data.chains().by_layer("cut")[0].id();
    let base = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("tool").1;
    let tool = Tool { diameter: 10.0, corner_r: 0.0, flute_len: 15.0, shank_d, shank_len: 35.0, holder_d: 40.0, holder_len: 40.0, ..base };
    st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, "T", tool).expect("tool"));
    let at = |v| Height::of(HeightReference::TopOfStock, v);
    let mut params = camcraft_app::operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown: step, lead, side, .. } = &mut params {
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (at(20.0), at(10.0), at(0.0), at(-34.0));
        (*step, *lead, *side) = (stepdown, Lead::None, Side::Outside);
    }
    let src = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(chain) }]);
    st.run(CommandKind::CreateOperation { name: "O1".into(), tool: "T".into(), src, params });
    st.run(CommandKind::GenerateOperation("O1".into()));
    st.settle();
    st
}

/// A: steps within the flutes and a shank of the cutter's diameter. It posts,
/// and no row speaks of the flutes.
#[test]
fn a_deep_cut_in_small_steps_posts_without_a_row() {
    let (word, row, posts) = case(10.0, 10.0);
    assert!(posts);
    assert_eq!(word, Word::UpToDate);
    assert!(row.is_none_or(|r| r.say.quiet && r.cause.contains("flute length")), "a quiet row at most");
}

/// C and E: a step deeper than the flutes is refused, also with a shank thinner
/// than the cutter. The way out is the stepdown.
#[test]
fn a_step_deeper_than_the_flutes_sends_to_the_stepdown() {
    for (stepdown, shank_d) in [(34.0, 10.0), (20.0, 9.0)] {
        let (word, row, posts) = case(stepdown, shank_d);
        let row = row.expect("a row");
        assert!(!posts && word == Word::PostRefused && row.say.stops);
        assert_eq!(row.title(), "O1: the shank of T goes into uncut stock (flutes 15 mm, the cut is 34 mm deep).");
        assert!(row.subtitle().contains("take steps of at most 15 mm, or use longer flutes"), "{}", row.subtitle());
        assert!(!row.subtitle().contains("neck"), "a neck does not help here: {}", row.subtitle());
        assert_eq!(row.fix, Fix::Field("O1".into(), STEPDOWN_FIELD));
    }
}

/// F1: a shank wider than the cutter, also in small steps. The way out is the
/// tool, or a wider channel.
#[test]
fn a_wide_shank_sends_to_the_tool() {
    let (word, row, posts) = case(10.0, 12.0);
    let row = row.expect("a row");
    assert!(!posts && word == Word::PostRefused);
    assert!(row.subtitle().contains("use a tool with at least 34 mm of flutes, give the tool a neck, or clear the stock wider first"), "{}", row.subtitle());
    assert!(!row.subtitle().contains("steps"), "smaller steps do not help here: {}", row.subtitle());
    assert_eq!(row.fix.label(), "Choose tool");
}

/// A neck: the flutes, a neck a little thinner than the cutter up to `top`, then the shank. Read from the tool.
fn necked(st: &mut State, name: &str, top: f64) {
    necked_op(st, name, "O1", top);
}

fn necked_op(st: &mut State, name: &str, op: &str, top: f64) {
    use camcraft_app::spun::SpunPoint;
    let e = model::find_by_name(&st.world, name).expect("tool");
    let t = model::tool_of(&st.world, &e).expect("record");
    let (r, rn, rs) = (t.diameter * 0.5, t.diameter * 0.5 - 0.5, t.shank_d * 0.5);
    let (f, end) = (t.flute_len, t.flute_len + t.shank_len);
    let p = SpunPoint::line;
    let pts = vec![p(0.0, 0.0), p(0.0, r), p(f, r), p(f, rn), p(top, rn), p(top, rs), p(end, rs), p(end, 0.0)];
    st.history.execute(&st.world, camcraft_app::commands::SetToolCutter::new(&st.world, name, Some(pts)).expect("a neck"));
    st.run(CommandKind::GenerateOperation(op.into()));
    st.settle();
}

/// The neck that the row names works: in uncut stock (10 mm cutter, 12 mm shank, 15 mm flutes, 34 mm deep) a
/// neck to 40 mm lets the post pass, where the same tool without it is refused.
#[test]
fn the_neck_that_the_words_name_posts_in_uncut_stock() {
    let mut st = job(10.0, 12.0);
    assert!(camcraft_app::posting::post_setup_unwritten(&st.world).is_err(), "the setup: refused without a neck");
    necked(&mut st, "T", 40.0);
    assert!(camcraft_app::posting::post_setup_unwritten(&st.world).is_ok(), "with a neck the post passes");
}

/// The same beside the finished part: the seed's 6 mm cutter gets a 8 mm shank; a neck lets the post pass.
#[test]
fn the_neck_that_the_words_name_posts_beside_the_part() {
    let mut h = super::super::pane_fold::seeded();
    let st = &mut h.state_mut().state;
    let e = model::find_by_name(&st.world, "EM-0600-4FL").expect("the seed's tool");
    let mut t = model::tool_of(&st.world, &e).expect("record");
    t.shank_d = t.diameter + 2.0;
    st.run(CommandKind::ChangeTool { name: "EM-0600-4FL".into(), tool: t.clone() });
    st.run(CommandKind::GenerateOperation("Contour1".into()));
    assert!(camcraft_app::posting::post_setup_unwritten(&st.world).is_err(), "the setup: refused with a wide shank");
    let top = (t.flute_len + t.shank_len - 2.0).min(40.0);
    necked_op(st, "EM-0600-4FL", "Contour1", top);
    assert!(camcraft_app::posting::post_setup_unwritten(&st.world).is_ok(), "with a neck the post passes beside the part");
}
