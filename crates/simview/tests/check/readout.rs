//! #9456: what the window reads out at the playhead, with no UI: the tool
//! tip in the words of the program, and the tool, the feed and the work
//! offset of the move.
//!
//! Gate map: covers camcraft-simview src/playback/readout.rs and
//! src/play_seed.rs.
//!
//! Provenance: our own fixtures.

use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::{Motion, Playback};

use super::indexed_play::TWO_SLOTS;
use super::viewer::args;
use super::{program, tmp, TOOLS};

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

#[test]
fn the_readout_is_the_tip_the_tool_the_feed_and_the_offset_of_the_move() {
    let mut p = Playback::new(seed(&args(&tmp("readout-slot.nc", &program("")), TOOLS)).expect("the slot program seeds"));
    // Half way along the slot of line 11: from X-30 to X30 at Z-2, F600.
    p.transport.scrub(3.5);
    let r = p.readout().expect("a readout");
    assert!(near(r.tip, [0.0, 0.0, -2.0]), "{:?}", r.tip);
    assert_eq!((r.tool, r.diameter, r.ball, r.offset.as_str(), r.index_a), (1, 10.0, false, "G54", 0.0));
    assert_eq!(r.motion, Some(Motion::Feed(Some(600.0))));
    assert_eq!(p.offset(), Some("G54"));
    // The lift of line 12 is a rapid.
    p.transport.seek(4);
    assert_eq!(p.readout().expect("a readout").motion, Some(Motion::Rapid));
    // At the end no move is left: the tool stands where the last one ended.
    p.transport.seek(5);
    let end = p.readout().expect("a readout");
    assert!(end.motion.is_none() && near(end.tip, [30.0, 0.0, 10.0]), "{end:?}");
    assert_eq!((end.tool, end.offset.as_str()), (1, "G54"));
}

#[test]
fn the_readout_names_the_tool_of_the_section_at_the_playhead() {
    // After the slot with T1 the program changes to T2, 6 mm, and goes to X0 Y0 Z10.
    let two = format!("{TOOLS},T2=6:flute=20:holder=40x50:center-cut");
    let nc = tmp("readout-two-tools.nc", &program("G0 Z10.\nT2 M6\nG43 H2\nG0 X0. Y0. Z10.\n"));
    let mut p = Playback::new(seed(&args(&nc, &two)).expect("the two tools are stated"));
    let first = p.readout().expect("a readout");
    assert_eq!((first.tool, first.diameter), (1, 10.0));
    let total = p.transport.total();
    p.transport.seek(total);
    let last = p.readout().expect("a readout");
    assert_eq!((last.tool, last.diameter, last.offset.as_str()), (2, 6.0, "G54"));
}

#[test]
fn the_readout_of_a_second_work_offset_is_in_that_offset() {
    // G55 is 100 mm from G54 along X. The program goes to X5 Y0 Z10 of G55.
    let mut a = args(&tmp("readout-g55.nc", &program("G0 Z10.\nG55\nG0 X5. Y0. Z10.\n")), TOOLS);
    a.wcs.insert(2, [100.0, 0.0, 50.0]);
    let mut p = Playback::new(seed(&a).expect("the two offsets are stated"));
    let total = p.transport.total();
    p.transport.seek(total);
    let r = p.readout().expect("a readout");
    assert_eq!(r.offset, "G55");
    assert!(near(r.tip, [5.0, 0.0, 10.0]), "the words of the program: {:?}", r.tip);
    // In the frame of the stock, which is the one of G54, the tool is 100 mm on.
    let tool = p.tool_at(total, 0.0).expect("a tool");
    assert!((tool.tip.x - 105.0).abs() < 1e-9, "{:?}", tool.tip);
    // The first moves are in G54.
    p.transport.seek(0);
    assert_eq!(p.offset(), Some("G54"));
}

#[test]
fn the_readout_of_a_turned_part_has_its_a_index_and_the_words_of_the_program() {
    let mut a = args(&tmp("readout-turned.nc", &program(TWO_SLOTS)), TOOLS);
    a.indexed_a = Some(camcraft_gcode::IndexedA { reversed: false });
    let mut p = Playback::new(seed(&a).expect("the indexed program seeds"));
    assert_eq!(p.readout().expect("a readout").index_a, 0.0);
    // Move 8 is line 17: the slot at A90 from X-30 to X30, at the program's
    // Y-5 Z18 (indexed_play.rs). Half way along it the tool is at X0.
    p.transport.scrub(8.5);
    let r = p.readout().expect("a readout");
    assert_eq!((r.index_a, p.line()), (90.0, Some(17)));
    assert!(near(r.tip, [0.0, -5.0, 18.0]), "the words of the program, not the turned part: {:?}", r.tip);
    assert_eq!(r.motion, Some(Motion::Feed(Some(600.0))));
}
