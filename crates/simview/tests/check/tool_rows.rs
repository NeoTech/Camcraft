//! #9456: the tools of a run as the window lists them, with no UI: the rows
//! of a T map and of a sim job, their stack and the lines that use them, and
//! the tool of the playhead.
//!
//! Gate map: covers camcraft-simview src/viewer.rs, src/viewer/tools.rs,
//! src/check/job.rs, src/play_seed.rs and src/playback/readout.rs.
//!
//! Provenance: our own fixtures; the jobs of `job.rs`.

use camcraft_simview::check::args::{parse, Parsed};
use camcraft_simview::check::report::Report;
use camcraft_simview::viewer::{load, Band, End, Model, Part, ToolRow};

use super::job::{job, nc, tool, Job};
use super::viewer::args;
use super::{program, tmp, TOOLS};

/// The slot program with `extra`, checked with the T map `tools`.
fn mapped(name: &str, tools: &str, extra: &str) -> Model {
    load(&args(&tmp(name, &program(extra)), tools)).expect("the inputs are good")
}

/// Tools of each kind of the T map, stated out of order. The program uses T1 only.
const MAP: &str = "T9=4:probe,T2=10:ball:flute=20:holder=40x50,T1=10:flute=20:holder=40x50:center-cut,\
                   T3=8:flute=15:shank=6x10:holder=40x50:no-center-cut,T4=5:holder=30x40,T5=5:flute=12";

fn band(part: Part, from: f64, to: f64, diameter: f64) -> Band {
    Band { part, from, to, diameter }
}

fn row(model: &Model, number: u32) -> &ToolRow {
    model.tools().iter().find(|r| r.number == number).unwrap_or_else(|| panic!("no T{number}: {:?}", model.tools()))
}

#[test]
fn the_rows_of_a_t_map_are_in_t_number_order_with_what_each_tool_states() {
    let model = mapped("rows-map.nc", MAP, "");
    let numbers: Vec<u32> = model.tools().iter().map(|r| r.number).collect();
    assert_eq!(numbers, [1, 2, 3, 4, 5, 9]);
    let kinds: Vec<(f64, End, bool, Option<bool>)> = model.tools().iter().map(|r| (r.diameter, r.end, r.probe, r.center_cut)).collect();
    let want = [
        (10.0, End::Flat, false, Some(true)),
        (10.0, End::Ball, false, Some(true)),
        (8.0, End::Flat, false, Some(false)),
        (5.0, End::Flat, false, None),
        (5.0, End::Flat, false, None),
        (4.0, End::Flat, true, None),
    ];
    assert_eq!(kinds, want);
    // The T map states the end of T2 only.
    let stated: Vec<bool> = model.tools().iter().map(|r| r.end_stated).collect();
    assert_eq!(stated, [false, true, false, false, false, false]);
    let three = row(&model, 3);
    assert_eq!((three.flute, three.shank, three.holder), (Some(15.0), Some((6.0, 10.0)), Some((40.0, 50.0))));
}

#[test]
fn a_t_map_states_a_flat_end_a_bull_corner_and_a_drill_point() {
    let model = mapped("rows-ends.nc", "T1=10:flat:center-cut,T2=8:corner=1.5,T3=6:point=140", "");
    let ends: Vec<(End, bool)> = model.tools().iter().map(|r| (r.end, r.end_stated)).collect();
    assert_eq!(ends, [(End::Flat, true), (End::Bull(1.5), true), (End::Drill(140.0), true)]);
}

#[test]
fn the_whole_length_is_known_with_the_flute_and_the_holder_only() {
    let model = mapped("rows-length.nc", MAP, "");
    let lengths: Vec<Option<f64>> = model.tools().iter().map(|r| r.length).collect();
    // T1 20 + 50, T3 15 + 10 + 50; T4 has no flute, T5 no holder, T9 neither.
    assert_eq!(lengths, [Some(70.0), Some(70.0), Some(75.0), None, None, None]);
}

#[test]
fn the_stack_is_from_the_tip_up_and_empty_with_no_flute_length() {
    let model = mapped("rows-stack.nc", MAP, "");
    let three = [band(Part::Cutter, 0.0, 15.0, 8.0), band(Part::Shank, 15.0, 25.0, 6.0), band(Part::Holder, 25.0, 75.0, 40.0)];
    assert_eq!(row(&model, 3).stack, three);
    assert_eq!(row(&model, 1).stack, [band(Part::Cutter, 0.0, 20.0, 10.0), band(Part::Holder, 20.0, 70.0, 40.0)]);
    assert_eq!(row(&model, 5).stack, [band(Part::Cutter, 0.0, 12.0, 5.0)]);
    assert!(row(&model, 4).stack.is_empty() && row(&model, 9).stack.is_empty());
}

#[test]
fn a_tool_that_the_program_does_not_use_has_no_lines_and_no_move() {
    let model = mapped("rows-used.nc", MAP, "");
    assert_eq!((row(&model, 1).lines, row(&model, 1).moves), (Some((8, 12)), 5));
    for n in [2, 3, 4, 5, 9] {
        assert_eq!((row(&model, n).lines, row(&model, n).moves), (None, 0), "T{n}");
    }
}

#[test]
fn a_tool_that_comes_back_has_its_first_line_its_last_line_and_all_its_moves() {
    let two = format!("{TOOLS},T2=6:flute=20:holder=40x50:center-cut");
    let extra = "G0 Z10.\nT2 M6\nG43 H2\nG0 X0. Y0. Z10.\nT1 M6\nG43 H1\nG0 X5. Y0. Z10.\n";
    let model = mapped("rows-back.nc", &two, extra);
    // T1: the lines 8 to 12, then 18. T2: line 15. A rapid to where the
    // tool stands is no move.
    assert_eq!((row(&model, 1).lines, row(&model, 1).moves), (Some((8, 18)), 6));
    assert_eq!((row(&model, 2).lines, row(&model, 2).moves), (Some((15, 15)), 1));
}

/// The run of `body` with the sim job `job`.
fn jobbed(job: &Job, body: &str) -> Model {
    let (dir, file) = (job.write(), nc(body));
    let raw: Vec<String> = [file.as_str(), "--job", &dir, "--dialect", "fanuc"].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse: {raw:?}") };
    load(&a).expect("the inputs are good")
}

/// T1 flat with a shank and a holder of two segments, T2 ball, T3 bull, T4
/// drill, T5 with no stick-out, so that the job states no stack in full.
fn shapes() -> Job {
    let holder = r#""holder":{"segments":[{"height_mm":50,"dia_lower_mm":40,"dia_upper_mm":40}]}"#;
    let two = r#""holder":{"segments":[{"height_mm":30,"dia_lower_mm":20,"dia_upper_mm":20},{"height_mm":20,"dia_lower_mm":30,"dia_upper_mm":40}]}"#;
    let tools = vec![
        tool("1", 10.0, 0.0, &format!(r#","stickout_mm":25,"shank_dia_mm":8,{two}"#)),
        tool("2", 6.0, 3.0, &format!(r#","stickout_mm":20,{holder}"#)),
        tool("3", 8.0, 2.0, &format!(r#","kind":"bull_nose","stickout_mm":20,{holder}"#)),
        tool("4", 6.0, 0.0, &format!(r#","kind":"drill","tip_angle_deg":118,"stickout_mm":20,{holder}"#)),
        tool("5", 4.0, 0.0, ""),
    ];
    Job { tools, solids: vec![], ..job() }
}

const JOB_BODY: &str = "G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 X0. Y0.\nG0 Z10.\nG0 X5.\nM30\n";

#[test]
fn the_rows_of_a_sim_job_have_its_ball_its_bull_corner_and_its_drill_point() {
    let model = jobbed(&shapes(), JOB_BODY);
    let ends: Vec<(u32, End)> = model.tools().iter().map(|r| (r.number, r.end)).collect();
    let [(1, End::Flat), (2, End::Ball), (3, End::Bull(corner)), (4, End::Drill(point)), (5, End::Flat)] = ends[..] else { panic!("{ends:?}") };
    assert_eq!(corner, 2.0);
    assert_eq!(point, 118.0);
    assert!(model.tools().iter().all(|r| r.end_stated), "a job states the corner radius of each tool");
    assert_eq!(row(&model, 4).center_cut, Some(true));
    assert_eq!(row(&model, 1).center_cut, None);
    assert_eq!((row(&model, 1).lines, row(&model, 1).moves), (Some((6, 7)), 2));
}

#[test]
fn the_holder_segments_of_a_sim_job_are_the_holder_bands_of_the_stack() {
    let model = jobbed(&shapes(), JOB_BODY);
    let one = row(&model, 1);
    let want = [
        band(Part::Cutter, 0.0, 20.0, 10.0),
        band(Part::Shank, 20.0, 25.0, 8.0),
        band(Part::Holder, 25.0, 55.0, 20.0),
        band(Part::Holder, 55.0, 75.0, 40.0),
    ];
    assert_eq!(one.stack, want);
    assert_eq!((one.holder, one.length), (Some((40.0, 50.0)), Some(75.0)));
    // With no stick-out the job states no shank and no holder.
    let five = row(&model, 5);
    assert_eq!((five.flute, five.shank, five.holder, five.length), (Some(20.0), None, None, None));
    assert_eq!(five.stack, [band(Part::Cutter, 0.0, 20.0, 4.0)]);
}

#[test]
fn the_rows_are_there_when_the_play_seed_is_refused() {
    let model = mapped("rows-refused.nc", TOOLS, "G55\nG0 X0. Y0. Z10.\n");
    assert!(model.playback().and_then(Result::err).is_some(), "the seed is refused");
    assert_eq!(model.tools().len(), 1);
    assert_eq!(row(&model, 1).diameter, 10.0);
    assert!(row(&model, 1).lines.is_some());
}

#[test]
fn a_model_that_was_made_with_no_command_line_has_no_tools() {
    assert!(Model::new("T1 M6\nG0 X1\n", &Report::default()).tools().is_empty());
}

#[test]
fn the_tool_of_the_playhead_follows_the_playhead_over_a_tool_change() {
    let two = format!("{TOOLS},T2=6:flute=20:holder=40x50:center-cut");
    let mut model = mapped("rows-playhead.nc", &two, "G0 Z10.\nT2 M6\nG43 H2\nG0 X0. Y0. Z10.\n");
    let p = model.playback_mut().expect("a playback");
    assert_eq!(p.tool(), Some(1));
    // Move 5 is the first one of T2.
    p.transport.seek(4);
    assert_eq!(p.tool(), Some(1));
    p.transport.seek(5);
    assert_eq!(p.tool(), Some(2));
    let total = p.transport.total();
    p.transport.seek(total);
    assert_eq!(p.tool(), Some(2), "at the end, the tool of the last move");
    p.transport.seek(0);
    assert_eq!(p.tool(), Some(1));
}
