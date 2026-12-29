//! External NC playback in the setup frame (#2221).
//! Provenance: original RS-274/NGC fixtures and CamCraft's script and stock plan.

use camcraft_app::commands::{AddTool, History, ImportModel, SetStock, SetWcsOrigin};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::nc_sim::playback::{Inputs, parse, run};
use camcraft_app::nc_sim::{NcSimOptions, unmapped_tools};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_play::PlayInputs;
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::catalog_tool;

const TEXELS: f64 = 20_000.0;
const END_MILL: &str = "EM-0400-2FL";
const TWO_TOOLS: &str = "\
G21 G17 G90 G94 G54
T1 M6
S8000 M3
G0 X4 Y8 Z5
G1 Z-2 F120
G1 X20 F400
G0 Z5
M5
T7 M6
S6000 M3
G0 X20 Y16
G1 Z-2 F120
G1 X4 F320
G0 Z5
M30";

// The G54 zero is the stock's top corner. The model top is 2 mm below it.
fn setup() -> World {
    let world = new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 24.0, dy: 24.0, dz: 8.0 };
    let at = |pos| Location { pos, rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, stock, at(Point3::ZERO)).expect("stock"));
    h.execute(&world, AddTool::new(&world, END_MILL, catalog_tool(END_MILL)).expect("T1"));
    let part = cube(Point3::new(-12.0, -12.0, 0.0), Point3::new(12.0, 12.0, 6.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let corner = Point3::new(-12.0, -12.0, 8.0);
    h.execute(&world, SetWcsOrigin::new(&world, at(corner)).expect("G54"));
    world
}

fn start() -> Inputs {
    Inputs { initial_mm: Some([-5.0, 8.0, 8.0]), ..Default::default() }
}

fn known() -> NcSimOptions {
    NcSimOptions { initial_position_known: true, ..Default::default() }
}

fn refused<T>(result: Result<T, String>, word: &str) {
    let Err(reason) = result else { panic!("expected a refusal naming {word}") };
    assert!(reason.contains(word), "expected {word} in {reason}");
}

#[test]
fn nc_playback_binds_two_tools_and_tracks_world_moves_and_source_lines() {
    let world = setup();
    let program = parse(&world, TWO_TOOLS, &start()).expect("read program");
    refused(run(&world, &program, &known(), TEXELS), "T7");

    let opts = NcSimOptions {
        tool_map: vec![(7, "second cutter".into())],
        library: vec![LibraryTool::bare("second cutter", catalog_tool("EM-0600-4FL"))],
        ..known()
    };
    let playback = run(&world, &program, &opts, TEXELS).expect("mapped program");
    let sections = &playback.report.sections;
    assert_eq!(sections.len(), 2);
    assert_eq!((sections[0].tool_number, sections[0].tool.as_str()), (1, END_MILL));
    assert_eq!((sections[1].tool_number, sections[1].tool.as_str()), (7, "second cutter"));
    assert!(playback.report.deviation.is_some());

    let script = &playback.script;
    assert!(!script.truncated);
    assert!(script.connectors.is_empty(), "the tool change keeps the same position");
    assert_eq!(playback.lines, [4, 5, 6, 7, 11, 12, 13, 14].map(Some));
    assert_eq!(script.segs.len(), playback.lines.len());
    assert_eq!(script.segs[0].from, Point3::new(-17.0, -4.0, 16.0));
    assert_eq!(script.segs[2].to, Point3::new(8.0, -4.0, 6.0));
    assert_eq!(script.segs[6].to, Point3::new(-8.0, 4.0, 6.0));
    assert_eq!(script.segs[2].feed, Some(400.0));
    assert_eq!(script.segs[6].feed, Some(320.0));

    assert_eq!(playback.seed.index().total(), script.segs.len());
    let plan: PlayInputs = playback.seed.into();
    assert!(plan.part.is_some());
    assert_eq!(plan.ops.len(), 2);
    assert_eq!(script.ops.len(), 2);
    assert_ne!(script.ops[0], script.ops[1], "the playhead binds by name");
    for (i, op) in plan.ops.iter().enumerate() {
        assert_eq!(script.ops[i], op.name);
        assert!((op.radius - [2.0, 3.0][i]).abs() < 1e-9);
        assert_eq!(op.moves.len(), 4);
        for (j, mv) in op.moves.iter().enumerate() {
            let seg = &script.segs[4 * i + j];
            assert_eq!(seg.op, i);
            assert_eq!((seg.from, seg.to), (mv.from, mv.to));
        }
    }
    let again = unmapped_tools(&world, &program, &known()).expect("document map");
    assert_eq!(again.unmapped, [7], "a playback assignment must not edit the document");
}

#[test]
fn nc_playback_keeps_every_peck_on_the_cycle_line_without_a_target() {
    let world = setup();
    let text = "\
G21 G17 G90 G94 G54
T1 M6
S4000 M3
G0 X12 Y12 Z5
G98 G83 X12 Y12 Z-2 R2 Q1 F80
G80
G0 X18
M30";
    let program = parse(&world, text, &start()).expect("peck cycle");
    let opts = NcSimOptions { target: Some(Vec::new()), ..known() };
    let playback = run(&world, &program, &opts, TEXELS).expect("play cycle");
    assert!(playback.report.deviation.is_none());
    let plan: PlayInputs = playback.seed.into();
    assert!(plan.part.is_none(), "the eye cannot colour deviation without a target");
    let lines = &playback.lines;
    assert_eq!(lines.len(), playback.script.segs.len());
    assert_eq!(lines.first(), Some(&Some(4)));
    assert_eq!(lines.last(), Some(&Some(7)));
    assert!(lines[1..lines.len() - 1].iter().all(|l| *l == Some(5)));
    let depths: Vec<_> = playback.script.segs.iter().filter(|seg| seg.feed.is_some()).map(|seg| seg.to.z).collect();
    assert_eq!(depths, [9.0, 8.0, 7.0, 6.0], "four 1 mm pecks in the world frame");
}

#[test]
fn nc_playback_dwells_at_the_transformed_hole_bottom_before_retract() {
    let world = setup();
    let text = "G21 G17 G90 G94 G54\nT1 M6\nS4000 M3\nG0 X12 Y12 Z5\nG98 G82 X12 Y12 Z-2 R2 P2 F80\nG80\nM30";
    let program = parse(&world, text, &start()).expect("dwell cycle");
    let play = run(&world, &program, &known(), TEXELS).expect("play dwell");
    let all: Vec<_> = play.script.segs.iter().enumerate().filter(|(_, s)| s.dwell > 0.0).collect();
    let [(i, dwell)] = all.as_slice() else { panic!("one pause at the hole bottom") };
    assert_eq!(dwell.to, Point3::new(0.0, 0.0, 6.0));
    assert_eq!(dwell.dwell, 2.0);
    assert_eq!(play.lines[*i], Some(5));
    assert_eq!(play.script.at(play.script.cum[*i] - 1.0).pos, dwell.to);
    assert_eq!(play.script.segs[*i + 1].to.z, 13.0);
    assert!(play.cutter_shifts.iter().all(|s| *s == [0.0; 3]));
}

#[test]
fn nc_playback_requires_the_control_and_machine_reference_by_name() {
    let world = setup();
    let unknown = Inputs { dialect: "missing-control".into(), ..start() };
    refused(parse(&world, TWO_TOOLS, &unknown), "missing-control");

    let text = "G21 G90 G54\nT1 M6\nG0 X5 Y5 Z4\nG28\nM30";
    let origin = Inputs { work_origin_mm: Some([100.0, 200.0, 80.0]), ..start() };
    refused(parse(&world, text, &origin), "G28");
    let home = Inputs { g28_mm: Some([102.0, 206.0, 105.0]), ..origin };
    let program = parse(&world, text, &home).expect("G28 and work offset known");
    refused(run(&world, &program, &NcSimOptions::default(), TEXELS), "initial");
    let playback = run(&world, &program, &known(), TEXELS).expect("play home move");
    // Machine home minus the machine work origin, plus the setup's world origin.
    let end = playback.script.segs.last().expect("home move");
    assert_eq!(end.to, Point3::new(-10.0, -6.0, 33.0));
    assert_eq!(playback.lines.last(), Some(&Some(4)));
}
