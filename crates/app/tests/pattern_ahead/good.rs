//! The good jobs of #9212: where each copy has the hole or the lowered stock,
//! the path is the one that the operation has without a folder.
//! Provenance: our own tests.

use super::*;
use camcraft_app::commands::{AlignPartToSetup, CreateSetup};
use camcraft_app::setup_align::AlignPreset;

const GRID: PatternKind = PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1: APART, dir2: [0.0, 1.0, 0.0], count2: 2, spacing2: APART };

/// The path in the folder is the path without one, copy 2 is safe, and the program posts.
fn same(what: &str, b: Block, ahead: &Op, o: &Op, place: impl Fn(&World, &mut History)) {
    let (w, mut h, first, alone) = job(b, what, ahead, o);
    place(&w, &mut h);
    let path = generate(&w, &mut h, OP).unwrap_or_else(|e| panic!("{what}, in the folder: {e}"));
    assert_eq!(path.moves, alone.moves, "{what}: the folder changed the path");
    assert!(path.notes.iter().all(|n| !n.contains("copy 2")), "{what}: {:?}", path.notes);
    let seen = read(b.top, Some((&first, 0.5 * ahead.tool.diameter)), &path, 0.5 * o.tool.diameter);
    assert!(seen.rapid < 0.05, "{what}: {seen:?}");
    post(&w).unwrap_or_else(|e| panic!("{what}: {e}"));
}

#[test]
fn the_cut_ahead_in_the_same_folder_counts() {
    for (what, top, ahead, o) in rows() {
        let b = Block { top, ..BLOCK };
        for kind in [ROW, GRID] {
            same(what, b, &ahead, &o, |w, h| folder(w, h, &kind, &[AHEAD, OP]));
        }
        same(&format!("{what}, a folder each"), b, &ahead, &o, |w, h| {
            folder(w, h, &ROW, &[AHEAD]);
            folder(w, h, &ROW, &[OP]);
        });
        same(&format!("{what}, more copies ahead"), b, &ahead, &o, |w, h| {
            folder(w, h, &GRID, &[AHEAD]);
            folder(w, h, &ROW, &[OP]);
        });
        same(&format!("{what}, a folder each with copy 1 off"), b, &ahead, &o, |w, h| {
            folder(w, h, &ROW, &[AHEAD]);
            folder(w, h, &ROW, &[OP]);
            change(w, AHEAD, |d| d.disabled_instances = vec![1]);
            change(w, OP, |d| d.disabled_instances = vec![1]);
        });
        same(&format!("{what}, copy 2 is off"), b, &ahead, &o, |w, h| {
            folder(w, h, &ROW, &[OP]);
            change(w, OP, |d| d.disabled_instances = vec![2]);
        });
        same(&format!("{what}, a suppressed folder"), b, &ahead, &o, |w, h| {
            folder(w, h, &ROW, &[OP]);
            change(w, OP, |d| d.suppressed = true);
        });
    }
}

/// One plate: one drill makes the holes of both copies, and one Face lowers both places.
#[test]
fn one_operation_ahead_that_cuts_every_copy_counts() {
    let both = [0.0, APART];
    let high = TOP + 6.0;
    let plate = Block { top: high, ..PLATE };
    let slot = |predrilled| mill(OpType::Slot, TOP, 12.0, predrilled);
    let jobs = [
        ("tap", PLATE, drill(5.0, &both, (TOP, TOP, 4.0)), tap()),
        ("tap, a third hole", PLATE, drill(5.0, &[0.0, APART, 30.0], (TOP, TOP, 4.0)), tap()),
        ("thread", PLATE, drill(6.6, &both, (TOP, TOP, 4.0)), thread()),
        ("a slot down a drilled hole", PLATE, drill(6.0, &both, (TOP, TOP, 4.0)), slot(true)),
        ("a drill under a Face", plate, face(high), drill(5.0, &[0.0], (TOP + 2.0, TOP, 5.0))),
        ("Circular under a Face", plate, face(high), mill(OpType::Circular, TOP, 12.0, false)),
        ("Slot under a Face", plate, face(high), slot(false)),
    ];
    for (what, b, ahead, o) in jobs {
        same(what, b, &ahead, &o, |w, h| folder(w, h, &ROW, &[OP]));
    }
}

/// On the plate the hole of the second copy is missing, thinner, less deep or beside its place.
#[test]
fn a_hole_that_one_copy_has_not_as_the_first_one_does_not_count() {
    let deep = (TOP, TOP, 4.0);
    let two = |a: Op, b: Op| (a, Some(b));
    let jobs = [
        ("no hole", (drill(5.0, &[0.0, 30.0], deep), None), false),
        ("0.5 mm beside", (drill(5.0, &[0.0, APART + 0.5], deep), None), false),
        ("thinner", two(drill(5.0, &[0.0], deep), drill(3.0, &[APART], deep)), false),
        ("less deep", two(drill(5.0, &[0.0], deep), drill(5.0, &[APART], (TOP, TOP, 12.0))), false),
        ("a second drill", two(drill(5.0, &[0.0], deep), drill(5.0, &[APART], deep)), true),
        ("a second drill, a little wider", two(drill(5.0, &[0.0], deep), drill(5.1, &[APART], deep)), true),
    ];
    for (what, (first, second), open) in jobs {
        let (w, mut h) = world(PLATE, part());
        add(&w, &mut h, AHEAD, &first).expect("ahead");
        if let Some(second) = &second {
            add(&w, &mut h, "A2", second).expect("ahead");
        }
        add(&w, &mut h, OP, &tap()).expect("alone");
        generate(&w, &mut h, AHEAD).expect("ahead");
        folder(&w, &mut h, &ROW, &[OP]);
        let got = generate(&w, &mut h, OP);
        assert_eq!(got.is_ok(), open, "{what}: {:?}", got.err());
        assert_eq!(post(&w).is_ok(), open, "{what}");
        if let Err(why) = got {
            assert!(why.contains("not drilled yet"), "{what}: {why}");
            let named = if matches!(what, "thinner" | "less deep") { "one of the 2 copies of pattern folder 'Pattern1'" } else { "copy 2 of pattern folder 'Pattern1' " };
            assert!(why.contains(named), "{what}: {why}");
        }
    }
}

/// Copy 1 is off: the hole at the first place is at no copy.
#[test]
fn the_first_copy_that_is_off_has_no_hole() {
    for (at, open) in [(0.0, false), (APART, true)] {
        let (w, mut h) = world(PLATE, part());
        add(&w, &mut h, "A0", &drill(5.0, &[0.0], (TOP, TOP, 4.0))).expect("the first place");
        add(&w, &mut h, OP, &tap()).expect("alone");
        if at > 0.0 {
            add(&w, &mut h, AHEAD, &drill(5.0, &[at], (TOP, TOP, 4.0))).expect("the second place");
            h.execute(&w, camcraft_app::commands::ReorderOperation::new(&w, AHEAD, OP, false).expect("ahead"));
        }
        folder(&w, &mut h, &ROW, &[OP]);
        change(&w, OP, |d| d.disabled_instances = vec![1]);
        assert_eq!(generate(&w, &mut h, OP).is_ok(), open, "a hole at {at}");
    }
}

/// The holes are drilled through in the first setup, and the plate is turned over: a drill that makes both counts, one does not.
#[test]
fn a_hole_from_an_earlier_setup_counts_at_each_copy() {
    for (xs, open) in [(&[0.0, APART][..], true), (&[0.0][..], false)] {
        let (w, mut h) = world(PLATE, part());
        h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
        add(&w, &mut h, AHEAD, &drill(5.0, xs, (TOP, TOP, -3.0))).expect("the first setup");
        h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
        h.execute(&w, AlignPartToSetup::preset(&w, "Setup2", AlignPreset::FlipX).expect("flip"));
        let alone = add(&w, &mut h, OP, &tap()).expect("alone");
        folder(&w, &mut h, &ROW, &[OP]);
        match generate(&w, &mut h, OP) {
            Ok(path) => assert!(open && path.moves == alone.moves, "holes at {xs:?}"),
            Err(why) => assert!(!open && why.contains("copy 2 of pattern folder"), "holes at {xs:?}: {why}"),
        }
    }
}

/// Each hole of the first place comes from the first drill, and the one of copy 2 from another drill that also has a folder.
#[test]
fn a_hole_can_come_from_any_drill_of_the_program() {
    let (w, mut h) = world(PLATE, part());
    add(&w, &mut h, AHEAD, &drill(5.0, &[0.0], (TOP, TOP, 4.0))).expect("the first place");
    add(&w, &mut h, "A2", &drill(5.0, &[APART], (TOP, TOP, 4.0))).expect("the second place");
    folder(&w, &mut h, &ROW, &["A2"]);
    let alone = add(&w, &mut h, OP, &tap()).expect("alone");
    folder(&w, &mut h, &ROW, &[OP]);
    assert_eq!(generate(&w, &mut h, OP).expect("a hole at each copy").moves, alone.moves);
}

/// The same for a room: copy 2 stands in the room of the second mill, which has copies of its own.
#[test]
fn a_room_can_come_from_any_operation_of_the_program() {
    let room = |x: f64| {
        let mut o = mill(OpType::Circular, TOP, 16.0, false);
        if let OpParams::Circular { center, radius, .. } = &mut o.p {
            (*center, *radius) = (Point2::new(x, 0.0), 10.0);
        }
        o
    };
    let (w, mut h) = world(PLATE, part());
    add(&w, &mut h, AHEAD, &room(0.0)).expect("the first place");
    add(&w, &mut h, "A2", &room(APART)).expect("the second place");
    folder(&w, &mut h, &ROW, &["A2"]);
    generate(&w, &mut h, "A2").expect("in its folder");
    let alone = add(&w, &mut h, OP, &mill(OpType::Circular, 16.0, 12.0, false)).expect("alone");
    folder(&w, &mut h, &ROW, &[OP]);
    assert_eq!(generate(&w, &mut h, OP).expect("a room at each copy").moves, alone.moves);
    post(&w).expect("it posts");
}
