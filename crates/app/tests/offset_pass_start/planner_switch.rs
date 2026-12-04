//! #4055 and #4878 pins of the one planner switch (`CAMCRAFT_PLANNER`): the
//! default names no kind, so each kind runs on the old planner and the
//! output does not move; the setting names kinds, a kind that it does not
//! name keeps the old planner, an unknown name gives a warning, and a named
//! kind that the path kernel does not plan yet is refused by name.
//! The golden is the #3750 baseline (recorded on origin/main 138a592a1).

use super::{PassStart, fig8_world, offset_op_entered};
use super::Entry3D;
use crate::common::{gen_to_cltext, write_golden};
use camcraft_app::pathkernel::{PLANNER_ENV, PlannerEngine};
use camcraft_app::operation::{
    KERNEL_KINDS, KindInfo, OpType, PHASE1_KINDS, PlannerSelection, check_engine, planner_engine_for, planner_selection,
};

/// The process of this test run has no switch set: the gate never sets it.
fn assert_default_process() {
    assert!(std::env::var_os(PLANNER_ENV).is_none(), "{PLANNER_ENV} is set: unset it to run the default pins");
    assert!(planner_selection().kinds().is_empty());
    for k in KindInfo::ALL {
        assert_eq!(planner_engine_for(k.ty), PlannerEngine::Old, "{}", k.ty);
    }
}

fn select(value: &str) -> PlannerSelection {
    let (sel, diags) = PlannerSelection::parse(Some(value));
    assert!(diags.is_empty(), "{value}: {diags:?}");
    sel
}

/// #4878 rule 4: not set, empty or "old" names no kind; each kind runs on
/// the old planner.
#[test]
fn switch_default_passes_each_phase1_kind_to_the_old_planner() {
    assert_eq!(PlannerSelection::parse(None), (PlannerSelection::default(), vec![]));
    for value in ["", "old", " OLD ", ","] {
        assert!(select(value).kinds().is_empty(), "{value:?}");
    }
    assert_default_process();
    assert_eq!(PHASE1_KINDS.len(), 16);
    for kind in PHASE1_KINDS {
        assert_eq!(check_engine(kind, PlannerEngine::Old), Ok(()), "{kind}");
    }
}

/// #4878: the setting names operation kinds, by type name, label or short
/// name; case and separators do not count. Each kind's type name gives
/// that kind back.
#[test]
fn switch_names_select_operation_kinds() {
    let sel = select("pocket,offset");
    assert_eq!(sel.kinds(), [OpType::Pocket, OpType::Offset2D]);
    assert_eq!(select(" 2D Pocket , Offset2D,offset_2d").kinds(), [OpType::Pocket, OpType::Offset2D]);
    assert_eq!(select("trochoidal_slot,v-carve,pocket3d").kinds(), [OpType::TrochoidalSlot, OpType::VCarve, OpType::Pocket3D]);
    // "new" names the kinds that the kernel plans, and no other kind.
    assert_eq!(select("new").kinds(), KERNEL_KINDS);
    for k in KindInfo::ALL {
        assert_eq!(select(&format!("{:?}", k.ty)).kinds(), [k.ty], "{}", k.ty);
    }
}

/// #4878 rule 1: an unknown name gives a warning, and the old planner runs
/// for it; the known names of the same setting still count.
#[test]
fn switch_unknown_name_warns_and_keeps_the_old_planner() {
    let (sel, diags) = PlannerSelection::parse(Some("pocket,fast"));
    assert_eq!(sel.kinds(), [OpType::Pocket]);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert!(diags[0].contains(PLANNER_ENV) && diags[0].contains("\"fast\"") && diags[0].contains("old planner"), "{}", diags[0]);
    let (sel, diags) = PlannerSelection::parse(Some("fast"));
    assert!(sel.kinds().is_empty());
    assert_eq!(diags.len(), 1);
    for k in KindInfo::ALL {
        assert_eq!(sel.engine_for(k.ty), PlannerEngine::Old, "{}", k.ty);
    }
}

/// #4878 rule 2: a kind that the setting does not name runs on the old
/// planner, also when other kinds are named (this replaces the #4055
/// rule that refused each unmoved phase-1 kind under "new").
#[test]
fn switch_unnamed_kind_keeps_the_old_planner() {
    for value in ["pocket", "new"] {
        let sel = select(value);
        assert_eq!(sel.engine_for(OpType::Pocket), PlannerEngine::New, "{value}");
        for k in KindInfo::ALL.iter().filter(|k| k.ty != OpType::Pocket) {
            let engine = sel.engine_for(k.ty);
            assert_eq!(engine, PlannerEngine::Old, "{value}: {}", k.ty);
            assert_eq!(check_engine(k.ty, engine), Ok(()), "{value}: {}", k.ty);
        }
    }
}

/// #4878 rule 3: a named kind that the kernel does not plan is refused by
/// name, never a silent fallback - a phase-1 kind and a kind outside
/// phase 1 alike.
#[test]
fn switch_named_kind_the_kernel_cannot_plan_is_refused() {
    let sel = select("offset,pocket3d,drill");
    for kind in [OpType::Offset2D, OpType::Pocket3D, OpType::Drill] {
        assert_eq!(sel.engine_for(kind), PlannerEngine::New, "{kind}");
        let e = check_engine(kind, sel.engine_for(kind)).expect_err("refused by name, never a silent fallback");
        let text = e.to_string();
        assert!(text.contains(&format!("the new path planner does not plan {kind} yet")), "{text}");
        assert!(text.contains(PLANNER_ENV), "{text}");
    }
}

#[test]
fn switch_new_refuses_a_kind_it_does_not_plan_yet() {
    for kind in [OpType::Offset2D, OpType::Pocket3D] {
        let e = check_engine(kind, PlannerEngine::New).expect_err("refused by name, never a silent fallback");
        let text = e.to_string();
        assert!(text.contains(&format!("the new path planner does not plan {kind} yet")), "{text}");
        assert!(text.contains(PLANNER_ENV), "{text}");
    }
    // #3752: the 2D Pocket is the first kind that the kernel plans.
    assert_eq!(KERNEL_KINDS, [OpType::Pocket]);
    assert_eq!(check_engine(OpType::Pocket, PlannerEngine::New), Ok(()));
    // #4878: a kind outside phase 1 is refused under the kernel too; it
    // reaches the kernel only when the setting names it.
    assert!(check_engine(OpType::Drill, PlannerEngine::New).is_err());
    assert_eq!(check_engine(OpType::Drill, PlannerEngine::Old), Ok(()));
}

/// The golden of the #3750 baseline: the 2D Offset Inside with a Helix
/// entry on `fig8.step`, generated through the dispatch with the switch at
/// its default. The 2D Pocket rings are pinned against their own baseline
/// goldens in motion (`pass_start_levels::shared_planner`).
#[test]
#[ignore = "heavy lane (#4055 fig8 Inside): one generation and its verify run past the 60 s debug budget - run with --release -- --ignored"]
fn switch_default_is_the_old_planner() {
    assert_default_process();
    let (world, mut h, part, stock) = fig8_world();
    let (path, warnings) = offset_op_entered(&world, &mut h, &part, stock.0.z, PassStart::Inside, Entry3D::Helix);
    let mut text = gen_to_cltext(&path);
    for n in &path.notes {
        text.push_str(&format!("; note: {}\n", n.replace('\n', " ")));
    }
    for w in &warnings {
        text.push_str(&format!("; warning: {}\n", w.replace('\n', " ")));
    }
    write_golden("offset2d_fig8_inside.cl", &text);
}
