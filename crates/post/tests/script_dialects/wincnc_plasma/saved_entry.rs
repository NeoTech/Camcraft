//! #9537: what the WinCNC plasma post says about the saved THC
//! configuration of the control - the heights, the pierce delay and the
//! feed - and when it refuses, because one program runs with one saved
//! entry and has no stop. Also what the header and the option texts tell
//! the operator to check at the control.
//!
//! Provenance: original tests over our own streams; the pages are of the
//! WinCNC User's Guide 3.1r5, as the script cites them.
//!
//! Gate map (M4.4): covers assets/posts/wincnc-plasma.cps,
//! camcraft_post::post::engine, camcraft_post::post::cut_resume.

use super::*;

/// Two operations with one cut each; `a` and `b` are their plasma words.
fn two(a: &str, b: &str) -> String {
    let second = section("", b, CUT).replace("; HSMW-CNC v1\n", "").replace("Plasma1", "Plasma2");
    format!("{}{second}", section("", a, CUT))
}

/// The control keeps its heights in units of measure (3.1r5 p. 56) and no
/// manual says what G22 does to them: only the user can confirm it.
#[test]
fn a_millimetre_program_needs_the_heights_confirmed_and_an_inch_program_does_not() {
    let one = section("", " PIERCE3800", CUT);
    let unset = |unit: &str| {
        let mut o = with("Units", json!(unit));
        o["metricHeights"] = json!("unset");
        o
    };
    let out = post(&one, &unset("mm"));
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("(metricHeights)") && out.warnings[0].contains("post in inch"), "{:?}", out.warnings);
    assert_eq!(code(&out.program.replace("\r\n", "\n")), ["G22", "G90", "G40"], "no cut and no torch word");
    let mut absent = table();
    absent.as_object_mut().expect("a map").remove("metricHeights");
    refused(&one, &absent, "(metricHeights)");
    let nc = clean(&one, &unset("inch")).replace("\r\n", "\n");
    assert!(nc.contains("\nG20\n") && nc.contains("\nM71\n"), "{nc}");
}

#[test]
fn the_program_does_the_pierce_delay_only_if_the_user_says_so() {
    let delay = section("", " DELAY500", CUT);
    let nc = clean(&delay, &with("pierceDelay", json!("program"))).replace("\r\n", "\n");
    laws(&nc);
    assert!(nc.contains("\nM71\nG4 X0.5\nG1 "), "{nc}");
    assert!(nc.contains("[THE PROGRAM DOES THE PIERCE DELAY: SET 0 AT THE CONTROL]"), "{nc}");
    let nc = clean(&delay, &table());
    assert!(!nc.contains("G4 ") && nc.contains("[SET AT THE CONTROL: PIERCE DELAY 0.5 S]"), "{nc}");
    refused(&section("", "", CUT), &with("pierceDelay", json!("program")), "the operation states none");
}

#[test]
fn heights_are_notes_for_the_operator_and_never_commands() {
    let nc = clean(&section("", " PIERCE3800 CUTH1500", CUT), &with("Units", json!("inch"))).replace("\r\n", "\n");
    laws(&nc);
    assert!(nc.contains("[SET AT THE CONTROL: PIERCING HEIGHT 0.1496 IN]") && nc.contains("[SET AT THE CONTROL: CUTTING HEIGHT 0.0591 IN]"), "{nc}");
    let nc = clean(&section("", " PIERCE3800 CUTH1500", CUT), &table());
    assert!(nc.contains("PIERCING HEIGHT 3.8 MM]") && nc.contains("CUTTING HEIGHT 1.5 MM]") && nc.contains("KERF 1.5 MM]"), "{nc}");
}

/// The saved THC configuration also has settings that act on this program:
/// with the piercing height disabled the control ignores the touch-off
/// (3.1r5 p. 56), and it has a feed rate (p. 55) beside the F of each cut.
/// The program asks for a comparison of the two.
#[test]
fn the_header_names_the_saved_settings_that_act_on_the_program() {
    let enable = "[SET PIERCING HEIGHT TO ENABLE: IF IT IS DISABLED THE CONTROL IGNORES THE TOUCH-OFF]";
    let feed = "[EACH CUT STATES ITS FEED (F): COMPARE IT WITH THE FEED RATE OF THE MATERIAL]";
    // Also when the operation states no height, and when the torch on macro touches off.
    for options in [table(), with("Units", json!("inch")), self_touching()] {
        let nc = clean(&section("", "", CUT), &options).replace("\r\n", "\n");
        laws(&nc);
        for note in [enable, feed] {
            assert_eq!(nc.matches(note).count(), 1, "{note}:\n{nc}");
            assert!(nc.find(note) < nc.find("G90"), "ahead of the first command:\n{nc}");
        }
    }
}

/// The control has one THC configuration for the whole program, and the
/// program has no stop: a later operation cannot ask a different one.
#[test]
fn two_operations_ask_the_same_heights_and_delay_of_the_control() {
    let t = table();
    for (a, b, what) in [
        (" PIERCE3800", " PIERCE5000", "operation Plasma2: states a pierce height of 5.0 MM, but an earlier cut of the program states 3.8 MM"),
        (" CUTH1500", " CUTH2000", "a cutting height of 2.0 MM"),
        (" PIERCE3800 DELAY500", " PIERCE3800 DELAY1500", "a pierce delay of 1.5 s, but an earlier cut of the program states 0.5 s"),
    ] {
        let out = post(&two(a, b), &t);
        assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
        assert!(out.warnings[0].contains(what), "{:?}", out.warnings);
        assert_eq!(out.program.matches("M71").count(), 1, "the second operation fires no torch:\n{}", out.program);
    }
    // Equal values, and a value that only the first operation states, post.
    for (a, b) in [(" PIERCE3800 DELAY500", " PIERCE3800 DELAY500"), (" PIERCE3800", "")] {
        assert_eq!(clean(&two(a, b), &t).matches("M71").count(), 2);
    }
    // The program does the delay itself: each operation has its own.
    let nc = clean(&two(" DELAY500", " DELAY1500"), &with("pierceDelay", json!("program")));
    assert!(nc.contains("G4 X0.5") && nc.contains("G4 X1.5"), "{nc}");
    // A skipped cut asks nothing.
    let nc = clean(&two(" PIERCE3800", " PIERCE5000"), &with("resumeFrom", json!(2)));
    assert_eq!(nc.matches("M71").count(), 1, "{nc}");
}

/// In a dry run the torch on macro can still touch the plate, and the
/// built-in `L38` can fire: the program says so ahead of its first command.
#[test]
fn the_header_says_what_a_dry_run_can_still_do() {
    let one = section("", "", CUT);
    let plate = "[A DRY RUN CAN STILL MOVE THE TORCH DOWN TO THE PLATE: PUT PLATE UNDER EACH PIERCE POINT]";
    let head = "[IF THE TABLE HAS A PEN OR A DRILL: SELECT THE TORCH BEFORE THE START]";
    let fires = "[L38 CAN FIRE THE TORCH IN A DRY RUN: SET THE PLASMA POWER SUPPLY TO OFF FOR IT]";
    let mut l38 = with("torchOnCommand", json!("L38"));
    l38["torchOffCommand"] = json!("L39");
    for (options, is_l38) in [(table(), false), (self_touching(), false), (l38, true)] {
        let nc = clean(&one, &options).replace("\r\n", "\n");
        laws(&nc);
        for (note, count) in [(plate, 1), (head, 1), (fires, usize::from(is_l38))] {
            assert_eq!(nc.matches(note).count(), count, "{note}:\n{nc}");
            assert!(count == 0 || nc.find(note) < nc.find("\nG22\n"), "ahead of the first command:\n{nc}");
        }
    }
}

/// A line of CNC.MAC replaces a built-in command (3.1r5 p. 112), and the
/// post writes no command that starts or ends the height control: the two
/// options say it where the user answers.
#[test]
fn the_options_name_what_the_macro_list_of_the_table_can_change() {
    let declared = camcraft_post::post::options::declared_options(CPS).expect("the options");
    let text = |key: &str| declared.iter().find(|o| o.key == key).unwrap_or_else(|| panic!("{key}")).description.clone();
    assert!(text("torchOnCommand").contains("a line that starts with L38="), "{}", text("torchOnCommand"));
    assert!(text("torchOffCommand").contains("a line that starts with L39="), "{}", text("torchOffCommand"));
    assert!(text("heightControl").contains("leave this not confirmed"), "{}", text("heightControl"));
    assert!(text("touchOffBy").contains("Open the file that the torch on macro runs"), "{}", text("touchOffBy"));
    assert!(text("torchOnCommand").contains("keep the torch off in a dry run, and L38 does not"), "{}", text("torchOnCommand"));
}

/// The program has no stop, so a value that a cut states first after a
/// different cut has run reaches the operator too late.
#[test]
fn a_height_or_a_delay_that_only_a_later_operation_states_is_refused() {
    let t = table();
    for (words, what) in [
        (" PIERCE3800", "operation Plasma2: states a pierce height of 3.8 MM, but an earlier cut of the program states none"),
        (" CUTH1500", "a cutting height of 1.5 MM, but an earlier cut of the program states none"),
        (" DELAY1500", "a pierce delay of 1.5 s, but an earlier cut of the program states none"),
    ] {
        let out = post(&two("", words), &t);
        assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
        assert!(out.warnings[0].contains(what), "{:?}", out.warnings);
        assert_eq!(out.program.matches("M71").count(), 1, "the second operation fires no torch:\n{}", out.program);
        // The first operation is cut already: nothing runs before the value.
        let nc = clean(&two("", words), &with("resumeFrom", json!(2))).replace("\r\n", "\n");
        laws(&nc);
        assert_eq!((nc.matches("M71").count(), nc.matches("SET AT THE CONTROL").count()), (1, 1), "{nc}");
    }
}

/// An operation whose cuts are all skipped asks nothing of the operator:
/// its heights would stand before the ones of the cut that runs.
#[test]
fn a_partial_program_states_only_the_values_of_the_cuts_that_it_makes() {
    let both = two(" PIERCE3800 CUTH1500 DELAY500", " PIERCE5000 CUTH2500 DELAY1500");
    let nc = clean(&both, &with("resumeFrom", json!(2))).replace("\r\n", "\n");
    laws(&nc);
    let set: Vec<&str> = nc.lines().filter(|l| l.contains("SET AT THE CONTROL")).collect();
    let want = [
        "[SET AT THE CONTROL: PIERCING HEIGHT 5.0 MM]",
        "[SET AT THE CONTROL: CUTTING HEIGHT 2.5 MM]",
        "[SET AT THE CONTROL: PIERCE DELAY 1.5 S]",
    ];
    assert_eq!(set, want, "{nc}");
    assert!(nc.find("PIERCING HEIGHT 5.0") < nc.find("\nM71\n"), "ahead of the torch:\n{nc}");
    // A skipped cut and a cut that runs in one operation: one set of notes, at the cut that runs.
    let next = "Rapid X 20000 Y 0 Z 6000\nTORCH ON C1 OUTER\nFeed X 30000 Y 0 Z 6000 F 2500000\nTORCH OFF C1\n";
    let one = section("", " PIERCE3800", CUT).replace("TORCH OFF C0\n", &format!("TORCH OFF C0\n{next}"));
    let nc = clean(&one, &with("resumeFrom", json!(2))).replace("\r\n", "\n");
    laws(&nc);
    let (skipped, note, cut) = (nc.find("[CUT 1 "), nc.find("PIERCING HEIGHT 3.8"), nc.find("[CUT 2 "));
    assert!(skipped < note && note < cut && nc.matches("PIERCING HEIGHT 3.8").count() == 1, "{nc}");
}

/// #9426: a feed is written as its own value, and never as zero.
#[test]
fn a_low_feed_is_written_or_refused_and_never_zero() {
    let at = |f: &str| section("", "", &format!("Feed X 10000 Y 0 Z 6000 F {f}\nArc CCW X 0 Y 10000 Z 6000 F {f} I 0 J 0\n"));
    let inch = with("Units", json!("inch"));
    let rows = [("419", table(), "F0.419"), ("40", table(), "F0.04"), ("2500000", table(), "F2500.0"), ("2540", inch.clone(), "F0.1")];
    for (f, options, word) in rows {
        let nc = clean(&at(f), &options).replace("\r\n", "\n");
        laws(&nc);
        assert_eq!(nc.lines().filter(|l| l.ends_with(&format!(" {word}"))).count(), 2, "{word}:\n{nc}");
    }
    let out = post(&at("100"), &inch);
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("operation Plasma1: a feed of 0.1 mm/min would be written as F0.0"), "{:?}", out.warnings);
}
