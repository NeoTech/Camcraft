//! #9377: each kind of operation and of tool is on one side of the list. The two matches have no arm for "each other", so a new kind does
//! not compile here until its author reads the list.
//! Provenance: our own rules, by the shape of each cut.

use super::*;
use crate::operation::{KindInfo, OpType, seed_params};

fn side_of(kind: OpType) -> Reading {
    use OpType as T;
    match kind {
        T::Face | T::Contour | T::Pocket | T::Slot | T::Trace | T::Adaptive2D | T::Offset2D | T::Engrave | T::Chamfer2D | T::Circular
        | T::Drill | T::Bore | T::Pocket3D | T::Finish3D | T::Deburr | T::TrochoidalSlot | T::VCarve => Reading::Columns,
        // The groove of a thread is wider than its core, and a head under a roof is wider than its neck.
        T::Thread | T::SlotUndercut => Reading::Reach,
        // The tool leans.
        T::Contour5D | T::Parallel5D | T::Swarf | T::AdvancedSwarf | T::MultiAxisRough | T::Flow5D | T::MultiAxisContour | T::MultiAxisDeburr => Reading::Reach,
        // The work turns.
        T::RotaryContour | T::RotaryParallel | T::RotaryOffset | T::RotaryFlow | T::RotaryGuided => Reading::None,
        T::Facing | T::ProfileRough | T::ProfileFinish | T::GrooveRough | T::GrooveFinish | T::Part | T::Threading | T::Chamfering
        | T::TaperTurning | T::MultiPassTurning | T::FormTurning | T::BoringTurning => Reading::None,
        // No milling tool cuts.
        T::Probe | T::PlasmaProfile | T::WireContour | T::SinkerBurn | T::SinkerSideBurn | T::WaterjetProfile | T::LaserProfile | T::CenterPunch => Reading::None,
    }
}

#[test]
fn each_kind_of_operation_is_on_its_side() {
    for info in KindInfo::ALL {
        assert_eq!(of_kind(&seed_params(info.ty.ordinal())), side_of(info.ty), "{}", info.label);
    }
}

/// With one rotary axis the machine can turn the work for this kind.
#[test]
fn a_deburr_about_one_axis_is_no_proof() {
    let mut deburr = seed_params(OpType::MultiAxisDeburr.ordinal());
    if let OpParams::MultiAxisDeburr { axis_mode, .. } = &mut deburr {
        *axis_mode = DeburrAxisMode::Axis4;
    }
    assert_eq!(of_kind(&deburr), Reading::None);
}

fn side_of_tool(kind: ToolKind) -> Reading {
    use ToolKind as K;
    match kind {
        K::EndMill | K::BallNose | K::BullNose | K::Drill | K::SpotDrill | K::Taper => Reading::Columns,
        // Wider than its neck; a point or a form that is not read; a front that the columns leave out; a thread; a bar that moves off its axis.
        K::TSlot | K::Keyseat | K::Dovetail | K::Lollipop | K::CenterDrill | K::FormMill | K::Reamer | K::Counterbore | K::Tap
        | K::ThreadMill | K::ThreadMillSingle | K::Bore => Reading::Reach,
        K::Turning | K::Groove | K::Thread | K::Form | K::Probe | K::Torch | K::Waterjet | K::Laser | K::Electrode | K::Wire => Reading::None,
    }
}

#[test]
fn each_kind_of_tool_is_on_its_side() {
    use ToolKind as K;
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    for kind in [
        K::EndMill, K::BallNose, K::BullNose, K::Drill, K::Tap, K::Bore, K::Turning, K::Groove, K::Thread, K::Form, K::Taper, K::Probe,
        K::Torch, K::Waterjet, K::Laser, K::Electrode, K::ThreadMill, K::ThreadMillSingle, K::Wire, K::TSlot, K::Keyseat, K::Dovetail,
        K::Lollipop, K::FormMill, K::Reamer, K::Counterbore, K::SpotDrill, K::CenterDrill,
    ] {
        assert_eq!(of_tool(&Tool { kind, ..mill.clone() }), side_of_tool(kind), "{kind:?}");
    }
    let ball = Tool { kind: K::Taper, tip_form: camcraft_tools::taper::TaperTip::Ball, ..mill };
    assert_eq!(of_tool(&ball), Reading::Reach, "a taper with a ball tip");
}

/// The weaker of the two sides counts, whichever it is. The pairs are set by hand: no command makes each of them.
#[test]
fn the_weaker_of_the_operation_and_the_tool_is_read() {
    use crate::commands::{AddTool, CreateOperation, History, SetStock};
    use flecs_ecs::core::EntityViewGet;
    let world = crate::world::new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, crate::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Default::default()).expect("stock"));
    for (name, tool) in crate::tools::catalog().into_iter().filter(|(n, _)| ["EM-0600-4FL", "TAP-M6"].contains(n)) {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    for name in ["Op", "After"] {
        let contour = seed_params(OpType::Contour.ordinal());
        history.execute(&world, CreateOperation::new(&world, name, "EM-0600-4FL", crate::operation::SrcRef::Stock, contour).expect("operation"));
    }
    let ahead = crate::rest::ahead::all_ahead(&world, "After", false);
    let op = ahead.iter().find(|a| a.name == "Op").expect("ahead");
    for (kind, tool, want) in [
        (OpType::Contour, "EM-0600-4FL", Reading::Columns),
        (OpType::Contour, "TAP-M6", Reading::Reach),
        (OpType::Thread, "EM-0600-4FL", Reading::Reach),
        (OpType::RotaryContour, "EM-0600-4FL", Reading::None),
        (OpType::RotaryContour, "TAP-M6", Reading::None),
    ] {
        crate::model::find_by_name(&world, "Op").expect("op").entity_view(&world).get::<&mut crate::schema::Operation>(|op| {
            (op.params, op.tool) = (seed_params(kind.ordinal()), tool.to_owned());
        });
        assert_eq!(reading(&world, op), want, "{kind:?}, {tool}");
    }
}

/// In a carried stock the moves of a tap count too: near the limit of all cuts together there is no proof, as before #9809.
#[test]
fn a_cut_by_its_reach_in_a_chain_counts_its_moves() {
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::rest::copies::MOST_MOVES;
    use flecs_ecs::core::EntityViewGet;
    let world = crate::world::new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, crate::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Default::default()).expect("stock"));
    let part = crate::geometry::cube(crate::geometry::Point3::new(-10.0, -10.0, 0.0), crate::geometry::Point3::new(10.0, 10.0, 10.0));
    history.execute(&world, ImportModel::from_mesh("part", part));
    for (name, tool) in crate::tools::catalog().into_iter().filter(|(n, _)| ["EM-0600-4FL", "TAP-M6"].contains(n)) {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    for name in ["Op", "After"] {
        let contour = seed_params(OpType::Contour.ordinal());
        history.execute(&world, CreateOperation::new(&world, name, "EM-0600-4FL", crate::operation::SrcRef::Stock, contour).expect("operation"));
    }
    history.execute(&world, GenerateOperation::new(&world, "Op").expect("path"));
    let op = crate::model::find_by_name(&world, "Op").expect("op");
    op.entity_view(&world).get::<&mut crate::schema::Operation>(|op| op.tool = "TAP-M6".to_owned());
    let mut tap = crate::rest::ahead::all_ahead(&world, "After", false).into_iter().find(|a| a.name == "Op").expect("ahead");
    (tap.cut, tap.radius) = (true, 2.0);
    tap.moves = op.entity_view(&world).get::<&crate::schema::Toolpath>(|t| t.path.moves.clone());
    let moves = tap.moves.len();
    assert_eq!((reading(&world, &tap), moves > 0), (Reading::Reach, true));

    let mut work = 0;
    assert!(taken_in_chain(&world, &tap, &mut work).is_some());
    assert_eq!(work, moves);
    let full = MOST_MOVES - moves + 1;
    assert!(taken(&world, &tap, &mut full.clone()).is_some(), "its reach is known");
    assert!(taken_in_chain(&world, &tap, &mut full.clone()).is_none(), "too many moves in all");
}

/// #10160: the reach of a tap is one box for each of the 4 holes and for each of the 3 traverses. Each hole is in the cut, at each copy of the
/// folder, and none is lost on the way. With 1024 boxes at most, 147 places can have 7 each.
#[test]
fn the_reach_of_a_tap_has_each_hole_at_each_copy() {
    use crate::cl::{Move, MoveKind};
    use crate::commands::{AddTool, CreateOperation, CreatePatternFolder, History, SetStock};
    use crate::geometry::Point3;
    let world = crate::world::new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, crate::stock::StockShape::Box { dx: 300.0, dy: 300.0, dz: 10.0 }, Default::default()).expect("stock"));
    let tap = crate::tools::catalog().into_iter().find(|(n, _)| *n == "TAP-M6").map(|(_, t)| t).expect("catalog");
    history.execute(&world, AddTool::new(&world, "TAP-M6", tap).expect("tool"));
    for name in ["Op", "After"] {
        history.execute(&world, CreateOperation::new(&world, name, "TAP-M6", crate::operation::SrcRef::Stock, seed_params(OpType::Drill.ordinal())).expect("operation"));
    }
    let kind = crate::schema::PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 60.0 };
    history.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &["Op".to_owned()]).expect("folder"));
    let (holes, floor, clear) = ([(-100.0, 0.0), (0.0, 0.0), (100.0, 0.0), (100.0, 100.0)], -2.0, 30.0);
    let mut moves: Vec<Move> = Vec::new();
    for (x, y) in holes {
        let p = |z: f64| Point3::new(x, y, z);
        moves.extend(moves.last().map(|m| m.to).map(|from| Move::new(MoveKind::Rapid, from, p(clear), None)));
        moves.extend([Move::new(MoveKind::Feed, p(clear), p(floor), Some(100.0)), Move::new(MoveKind::Feed, p(floor), p(clear), Some(100.0))]);
    }
    let op = crate::model::find_by_name(&world, "Op").expect("op");
    op.entity_view(&world).set(crate::schema::Toolpath::new(crate::cl::Toolpath::new(moves), Vec::new()));
    let ahead = crate::rest::ahead::all_ahead(&world, "After", false).into_iter().find(|a| a.name == "Op").expect("ahead");
    let boxes = [1, 146, 147, 5000].map(|places| reach_box::bound(&world, &ahead, places).map(|b| b.len()));
    assert_eq!(boxes, [Some(7), Some(7), Some(1), Some(1)]);
    let cut = taken(&world, &ahead, &mut 0).expect("its reach is known");
    assert_eq!(cut.len(), 14, "7 boxes at 2 places");
    // Is the point in a stroke of the flat tool that is at the floor or under it?
    let is_cut = |x: f64, y: f64| {
        cut.iter().flat_map(|a| a.moves.iter().map(move |m| (m, a.radius))).filter(|(m, _)| m.from.z <= floor && m.to.z <= floor).any(|(m, r)| {
            let to = |v: f64, a: f64, b: f64| v.clamp(a.min(b), a.max(b)) - v;
            to(x, m.from.x, m.to.x).hypot(to(y, m.from.y, m.to.y)) <= r
        })
    };
    for (x, y) in holes {
        assert!(is_cut(x, y) && is_cut(x, y - 60.0), "the hole at {x}, {y} and its copy");
    }
    assert!(!is_cut(50.0, 0.0) && !is_cut(-50.0, -60.0), "between two holes the part stands");
}
