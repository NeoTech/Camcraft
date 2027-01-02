//! #10265: a Slot Undercut entering beside an upright round stock whose head
//! enters the sliver between the 32-sided stock mesh and the true circle must
//! refuse with UndercutLift and block posting, at each diameter and source, while
//! an entry outside the true circle posts cleanly.
//! Provenance: our own synthetic fixtures (D100/D300 upright cylinders, 20 mm
//! T-slot cutter); no vendor material.
//!
//! Gate map (#10265): covers sim::verify::undercut, sim::verify::round_stock,
//! app::operation::prior_reread, app::operation::generate, app::operation::stamp,
//! app::operation::stamp_10265, app::posting.

use camcraft_app::operation::SlotUndercutOp;
use camcraft_app::tools::ToolKind;
use camcraft_app::verify::Warning;

use super::*;

fn status(world: &World) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, "Under").expect("op"))
}

struct RoundJob {
    dia: f64,
    deg_rad: f64,
    deep: f64,
    retract: f64,
    model_src: bool,
    prior_cut_at: Option<(f64, f64)>,
}

fn run_round(spec: &RoundJob) -> (World, Vec<Warning>, Vec<MoveKind>, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let stock = StockShape::Cylinder { diameter: spec.dia, height: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let cutter = camcraft_app::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "TS", cutter).expect("t-slot"));
    let src = if spec.model_src {
        let part = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0));
        h.execute(&world, ImportModel::from_mesh("part", part));
        SrcRef::Entity("part".into())
    } else {
        SrcRef::Stock
    };
    let (s, c) = spec.deg_rad.sin_cos();
    if let Some((cx, cy)) = spec.prior_cut_at {
        add_tool(&world, &mut h, "EM-0800-4FL");
        let entry_slot = OpParams::Slot {
            links: Links::PLANAR,
            a: Point2::new(cx, cy - 15.0),
            b: Point2::new(cx, cy + 15.0),
            width: 30.0,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(30.0),
            retract_z: None,
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(14.0),
            stepdown: 6.0,
            stepover: 4.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            extend_start: 0.0,
            extend_end: 0.0,
            floor_radius: 0.0,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "PriorSlot", "EM-0800-4FL", SrcRef::Stock, entry_slot).expect("prior op"));
        h.execute(&world, GenerateOperation::new(&world, "PriorSlot").expect("prior generates"));
    }
    let radius = spec.dia * 0.5;
    let head_r = 10.0;
    // Slot 60 mm long through the origin along `deg_rad`: a is at radius 30 from origin.
    // Entry centre sits at radius (30 + run_in), so head edge sits at (30 + run_in - head_r).
    let run_in = radius + head_r - spec.deep - 30.0;
    let under = OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-30.0 * c, -30.0 * s),
        b: Point2::new(30.0 * c, 30.0 * s),
        bulge: 0.0,
        width: 24.0,
        run_in,
        neck_slot: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Some(Height::fixed(spec.retract)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(14.0),
        stepover: 4.0,
        feed: 120.0,
        plunge_feed: 60.0,
        climb: true,
        picks: Default::default(),
    });
    h.execute(&world, CreateOperation::new(&world, "Under", "TS", src, under).expect("undercut op"));
    h.execute(&world, GenerateOperation::new(&world, "Under").expect("undercut generates"));
    let e = model::find_by_name(&world, "Under").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("path");
    let kinds: Vec<MoveKind> = tp.path.moves.iter().map(|m| m.kind).collect();
    let warns = tp.warnings.clone();
    let post = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|err| format!("{err:?}"));
    (world, warns, kinds, post)
}

#[test]
fn slot_undercut_round_d100_sliver_is_refused_and_blocked() {
    let mid = std::f64::consts::PI / 32.0;
    for model_src in [false, true] {
        for deep in [0.05, 0.2] {
            let (_, warns, kinds, post) = run_round(&RoundJob {
                dia: 100.0,
                deg_rad: mid,
                deep,
                retract: 25.0,
                model_src,
                prior_cut_at: None,
            });
            assert_eq!(kinds.get(2), Some(&MoveKind::Plunge), "move 2 is plunge: {kinds:?}");
            assert!(
                warns.iter().any(|w| matches!(w, Warning::UndercutLift { at: 2 })),
                "D100 model_src={model_src} deep={deep} must emit UndercutLift on plunge move 2: {warns:?}"
            );
            let why = post.expect_err("post must be refused");
            assert!(why.contains("Under: move 2 moves the undercut cutter in Z"), "{why}");
        }
    }
}

#[test]
fn slot_undercut_round_d300_sliver_is_refused_and_blocked() {
    let mid = std::f64::consts::PI / 32.0;
    for deep in [0.05, 0.7] {
        let (_, warns, kinds, post) = run_round(&RoundJob {
            dia: 300.0,
            deg_rad: mid,
            deep,
            retract: 25.0,
            model_src: false,
            prior_cut_at: None,
        });
        assert_eq!(kinds.get(2), Some(&MoveKind::Plunge), "move 2 is plunge: {kinds:?}");
        assert!(
            warns.iter().any(|w| matches!(w, Warning::UndercutLift { at: 2 })),
            "D300 deep={deep} must emit UndercutLift on plunge move 2: {warns:?}"
        );
        let why = post.expect_err("post must be refused");
        assert!(why.contains("Under: move 2 moves the undercut cutter in Z"), "{why}");
    }
}

#[test]
fn slot_undercut_round_outside_true_circle_posts() {
    let mid = std::f64::consts::PI / 32.0;
    for dia in [100.0, 300.0] {
        for retract in [18.0, 25.0] {
            let (world, warns, _, post) = run_round(&RoundJob {
                dia,
                deg_rad: mid,
                deep: -0.3,
                retract,
                model_src: false,
                prior_cut_at: None,
            });
            assert!(warns.is_empty(), "dia={dia} retract={retract} outside circle must be clean: {warns:?}");
            assert_eq!(status(&world), OpStatus::Ok);
            assert!(post.is_ok(), "dia={dia} retract={retract} outside circle must post: {post:?}");
        }
    }
}

#[test]
fn slot_undercut_round_unrelated_cut_ahead_does_not_acquit_sliver() {
    let mid = std::f64::consts::PI / 32.0;
    let (_, warns, kinds, post) = run_round(&RoundJob {
        dia: 100.0,
        deg_rad: mid,
        deep: 0.05,
        retract: 25.0,
        model_src: false,
        prior_cut_at: Some((0.0, 0.0)),
    });
    assert_eq!(kinds.get(2), Some(&MoveKind::Plunge), "move 2 is plunge: {kinds:?}");
    assert!(
        warns.iter().any(|w| matches!(w, Warning::UndercutLift { at: 2 })),
        "unrelated center slot must not acquit sliver plunge: {warns:?}"
    );
    let why = post.expect_err("post must stay refused");
    assert!(why.contains("Under: move 2 moves the undercut cutter in Z"), "{why}");
}

#[test]
fn slot_undercut_round_neck_shank_hit_in_sliver_is_refused_and_cleared() {
    let mid = std::f64::consts::PI / 32.0;
    let (s, c) = mid.sin_cos();
    let (tx, ty) = (-s, c);
    // Neck radius 5 mm at offset 54.85 mm grazes 0.15 mm into R50 true circle (outside 32-gon 49.759 mm),
    // while both endpoints 30 mm along the tangent keep the 10 mm head outside R50.
    let neck_off = 54.85;
    let run_shank = |prior_cut_at: Option<(f64, f64)>| {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 100.0, height: 20.0 }, Location::default()).expect("stock"));
        let cutter = camcraft_app::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
        h.execute(&world, AddTool::new(&world, "TS", cutter).expect("t-slot"));
        if let Some((cx, cy)) = prior_cut_at {
            add_tool(&world, &mut h, "EM-0800-4FL");
            let slot = OpParams::Slot {
                links: Links::PLANAR,
                a: Point2::new(cx, cy - 15.0),
                b: Point2::new(cx, cy + 15.0),
                width: 30.0,
                stock_to_leave: 0.0,
                clearance_z: Height::fixed(30.0),
                retract_z: None,
                top_z: Height::fixed(20.0),
                bottom_z: Height::fixed(12.0),
                stepdown: 8.0,
                stepover: 4.0,
                feed: 800.0,
                plunge_feed: 200.0,
                climb: true,
                entry: Entry3D::Plunge,
                helix_radius: 1.0,
                blend_turns: false,
                blend_radius: None,
                tilt: None,
                extend_start: 0.0,
                extend_end: 0.0,
                floor_radius: 0.0,
                picks: Default::default(),
            };
            h.execute(&world, CreateOperation::new(&world, "PriorSlot", "EM-0800-4FL", SrcRef::Stock, slot).expect("prior op"));
            h.execute(&world, GenerateOperation::new(&world, "PriorSlot").expect("prior generates"));
        }
        let under = OpParams::SlotUndercut(SlotUndercutOp {
            a: Point2::new(neck_off * c - 30.0 * tx, neck_off * s - 30.0 * ty),
            b: Point2::new(neck_off * c + 30.0 * tx, neck_off * s + 30.0 * ty),
            bulge: 0.0,
            width: 20.0,
            run_in: 5.0,
            neck_slot: 0.0,
            clearance_z: Height::fixed(30.0),
            retract_z: Some(Height::fixed(25.0)),
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(12.0),
            stepover: 4.0,
            feed: 120.0,
            plunge_feed: 60.0,
            climb: true,
            picks: Default::default(),
        });
        h.execute(&world, CreateOperation::new(&world, "Under", "TS", SrcRef::Stock, under).expect("undercut op"));
        h.execute(&world, GenerateOperation::new(&world, "Under").expect("undercut generates"));
        let e = model::find_by_name(&world, "Under").expect("op");
        let tp = model::toolpath_of(&world, &e).expect("path");
        let post = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|err| format!("{err:?}"));
        (world, tp.warnings.clone(), post)
    };
    for prior in [None, Some((0.0, 0.0))] {
        let (_, warns, post) = run_shank(prior);
        assert!(
            warns.iter().any(|w| matches!(w, Warning::ShankHit { part: false, .. })),
            "prior={prior:?}: neck grazing sliver must emit ShankHit: {warns:?}"
        );
        let why = post.expect_err("neck grazing sliver must block post");
        assert!(why.contains("Under:"), "{why}");
    }
    let (world, warns, post) = run_shank(Some((50.0 * c, 50.0 * s)));
    assert!(warns.is_empty(), "cleared sliver must acquit ShankHit: {warns:?}");
    assert_eq!(status(&world), OpStatus::Ok);
    assert!(post.is_ok(), "cleared sliver must post: {post:?}");
}

#[test]
fn slot_undercut_round_cleared_entry_posts() {
    let mid = std::f64::consts::PI / 32.0;
    let (s, c) = mid.sin_cos();
    let entry_r = 59.8;
    let (world, warns, _, post) = run_round(&RoundJob {
        dia: 100.0,
        deg_rad: mid,
        deep: 0.2,
        retract: 25.0,
        model_src: false,
        prior_cut_at: Some((-entry_r * c, -entry_r * s)),
    });
    assert!(warns.is_empty(), "cleared entry on round stock must acquit: {warns:?}");
    assert_eq!(status(&world), OpStatus::Ok);
    assert!(post.is_ok(), "cleared entry on round stock must post: {post:?}");
}
