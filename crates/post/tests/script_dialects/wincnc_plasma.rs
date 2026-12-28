//! #9537: the WinCNC plasma post (`assets/posts/wincnc-plasma.cps`) on the
//! ShopSabre SideKick 10 file: the plate goldens in inch and in
//! millimetre, the laws of each line (one command, a decimal point in each
//! number, `F` last, no word that WinCNC reads in a different way), the
//! arcs, the partial program, and the refusals - first of all each torch
//! setting that the user did not confirm.
//!
//! Provenance: original tests over our own streams. The words are from the
//! makers' public manuals, as the script cites them (WinCNC User's Guide
//! 3.1r5, 3.0r14, 2.6r5, 2.5r1; Techno WinCNC Plasma User Manual 2021).
//!
//! Gate map (M4.4): covers assets/posts/wincnc-plasma.cps,
//! assets/machines/shopsabre-sidekick-10.mch, camcraft_post::post::engine,
//! camcraft_post::post::cnc_torch, camcraft_post::post::cut_resume.
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_dialects wincnc_plasma::`

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, ProgramId};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const CPS: &str = include_str!("../../../../assets/posts/wincnc-plasma.cps");
const MCH: &str = include_str!("../../../../assets/machines/shopsabre-sidekick-10.mch");
const PLATE: &str = include_str!("../../../app/tests/golden/plasma_plate_with_holes.cl");

/// The settings of an invented table, whose torch on macro only fires. M71
/// to M73 are invented numbers for its macros. They are outside M61 to M66,
/// which a maker normally uses (3.1r5 p. 54), and stand for no real table.
fn table() -> Value {
    json!({
        "Units": "mm",
        "torchOnCommand": "M71", "torchOffCommand": "M72", "touchOffBy": "program", "touchOffCommand": "M73",
        "heightControl": "control", "torchRaise": "control", "pierceDelay": "control",
        "metricHeights": "confirmed",
    })
}

fn with(key: &str, value: Value) -> Value {
    let mut o = table();
    o[key] = value;
    o
}

/// The other kind of table: the torch on macro touches the plate itself.
fn self_touching() -> Value {
    let mut o = with("touchOffBy", json!("torchon"));
    o["touchOffCommand"] = json!("");
    o
}

fn sidekick() -> Value {
    camcraft_post::post::machine::mirror(&parse_mch(MCH).expect("the machine file parses"))
}

fn post(stream: &str, options: &Value) -> engine::PostOutput {
    engine::run_with(CPS, &sidekick(), stream, options).expect("the engine runs")
}

fn clean(stream: &str, options: &Value) -> String {
    let out = post(stream, options);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn refused(stream: &str, options: &Value, why: &str) {
    let out = post(stream, options);
    assert!(out.warnings.iter().any(|w| w.contains(why)), "want {why:?}, got {:?}", out.warnings);
}

/// One contour, `extra` ahead of it, `header` as its plasma words and `cut`
/// as its lit records.
fn section(extra: &str, header: &str, cut: &str) -> String {
    format!(
        "; HSMW-CNC v1\nPARAM OperationName Plasma1\nPARAM OperationKind Plasma Profile\nPARAM WorkOffset 1\n{extra}\
         TOOL 1 PT-KERF-150\nPLASMA KERF1500{header}\nSECTION\nRapid X 0 Y 0 Z 6000\nTORCH ON C0 OUTER\n{cut}TORCH OFF C0\n\
         Rapid X 10000 Y 0 Z 15000\nENDSECTION\n"
    )
}
const CUT: &str = "Feed X 10000 Y 0 Z 6000 F 2500000\nFeed X 10000 Y 10000 Z 6000 F 2500000\n";

/// The code lines: no comment line.
fn code(nc: &str) -> Vec<&str> {
    nc.lines().filter(|l| !l.starts_with('[')).collect()
}

/// What each line of a WinCNC program keeps, whatever the plate.
fn laws(nc: &str) {
    let command = |w: &str| w.starts_with(['G', 'M', 'L']);
    for l in nc.lines() {
        assert!(l.len() <= 256, "3.1r5 p. 114: {l}");
        if let Some(text) = l.strip_prefix('[') {
            let text = text.strip_suffix(']').unwrap_or_else(|| panic!("an open comment: {l}"));
            assert!(!text.contains(['[', ']', '{', '}', '~', '%', '#']), "{l}");
            continue;
        }
        let words: Vec<&str> = l.split_whitespace().collect();
        assert_eq!(words.iter().filter(|w| command(w)).count(), 1, "one command on a line: {l}");
        assert!(command(words[0]), "{l}");
        for (i, w) in words.iter().enumerate() {
            let (letter, number) = w.split_at(1);
            assert!("GMLXYIJF".contains(letter), "a word that the post does not state: {l}");
            assert!(number.parse::<f64>().is_ok(), "{l}");
            if "XYIJF".contains(letter) {
                assert!(number.contains('.'), "a value with no point is an integer (3.1r5 p. 131): {l}");
            }
            assert!(letter != "F" || i + 1 == words.len(), "F is the last word (3.1r5 p. 131): {l}");
        }
        // G21 is centimetre, G54 to G57 move a head, M2 and M30 are macros,
        // no manual has G91.1, and a G4 with no time waits for the operator.
        assert!(!["G21", "G54", "G55", "G56", "G57", "G53", "G91", "G91.1", "M2", "M30"].contains(&words[0]), "{l}");
        assert!(words[0] != "G4" || words.len() == 2, "{l}");
        if ["G1", "G2", "G3"].contains(&words[0]) {
            assert!(words.last().is_some_and(|w| w.starts_with('F')), "each cut states its feed: {l}");
        }
        if ["G2", "G3"].contains(&words[0]) {
            let letters: String = words[1..].iter().map(|w| &w[..1]).collect();
            assert_eq!(letters, "XYIJF", "an arc states each word: {l}");
        }
    }
}

fn golden(name: &str, text: &str) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/wincnc").join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the golden folder");
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(want.replace("\r\n", "\n") == text, "{} is absent or stale; the post gives:\n{text}", path.display());
}

#[test]
fn the_plate_posts_to_its_golden_in_inch_and_in_millimetre() {
    for (unit, word, file) in [("inch", "G20", "plate_inch.tap"), ("mm", "G22", "plate_mm.tap")] {
        let raw = clean(PLATE, &with("Units", json!(unit)));
        // A Windows control: each line ends with CR LF.
        assert_eq!(raw.matches('\n').count(), raw.matches("\r\n").count());
        let nc = raw.replace("\r\n", "\n");
        laws(&nc);
        assert_eq!(code(&nc)[..3], [word, "G90", "G40"], "{nc}");
        for w in ["M71", "M72", "M73"] {
            assert_eq!(nc.lines().filter(|l| *l == w).count(), 5, "{w} one time for each contour");
        }
        // Each contour: rapid, touch-off, torch on, the cut, torch off.
        let lines = code(&nc);
        for i in (0..lines.len()).filter(|&i| lines[i] == "M71") {
            assert!(lines[i - 2].starts_with("G0 X") && lines[i - 1] == "M73" && ["G1 ", "G2 ", "G3 "].iter().any(|g| lines[i + 1].starts_with(g)), "{:?}", &lines[i - 2..i + 2]);
        }
        assert_eq!(lines.last(), Some(&"M72"), "the program ends with the torch out");
        assert!(nc.contains("[WINCNC PLASMA POST - DRAFTED - NOT RUN ON A CONTROL]"));
        assert!(nc.contains("[SET AT THE CONTROL: PIERCE DELAY 0.5 S]"), "{nc}");
        golden(file, &nc);
    }
}

#[test]
fn the_script_states_a_tap_file() {
    assert_eq!(engine::extension_of(CPS).expect("the manifest"), "tap");
}

#[test]
fn each_torch_setting_that_is_not_confirmed_refuses_the_program() {
    // The defaults: every setting is named, and no cut and no torch word is written.
    let out = post(&section("", "", CUT), &json!({ "Units": "mm" }));
    let keys = ["torchOnCommand", "torchOffCommand", "touchOffBy", "heightControl", "torchRaise", "pierceDelay"];
    for key in keys {
        assert!(out.warnings.iter().any(|w| w.contains("are not confirmed") && w.contains(key)), "{key}: {:?}", out.warnings);
    }
    assert_eq!(code(&out.program.replace("\r\n", "\n")), ["G22", "G90", "G40"]);
    // One missing setting is enough, and it alone is named.
    for key in keys {
        let unset = if key.ends_with("Command") { "" } else { "unset" };
        let out = post(&section("", "", CUT), &with(key, json!(unset)));
        assert_eq!(out.warnings.len(), 1, "{key}: {:?}", out.warnings);
        for other in keys {
            assert_eq!(out.warnings[0].contains(&format!("({other})")), other == key, "{key}: {:?}", out.warnings);
        }
        assert!(!out.program.contains("G1 ") && !out.program.contains("M71"), "{key}:\n{}", out.program);
    }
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

/// An arc whose two radii differ by more than `arc_err` stops the control
/// with "Arc Radius"; 0.01 is the default (3.1r5 p. 64, p. 114).
#[test]
fn the_rounded_arcs_of_the_plate_stay_inside_the_arc_tolerance_of_the_control() {
    for unit in ["inch", "mm"] {
        let nc = clean(PLATE, &with("Units", json!(unit)));
        let (mut at, mut arcs) = ((0.0, 0.0), 0);
        for l in nc.lines().filter(|l| l.starts_with('G')) {
            let word = |k: char| l.split_whitespace().find_map(|w| w.strip_prefix(k)).map(|v| v.parse::<f64>().expect("a number"));
            let (Some(x), Some(y)) = (word('X'), word('Y')) else { continue };
            if let (Some(i), Some(j)) = (word('I'), word('J')) {
                let end = (x - at.0 - i).hypot(y - at.1 - j);
                assert!((i.hypot(j) - end).abs() < 0.01, "{unit}: {l}");
                arcs += 1;
            }
            at = (x, y);
        }
        assert!(arcs > 0, "the plate has arcs");
    }
}

#[test]
fn a_torch_command_is_one_plain_command_of_the_table() {
    let one = section("", "", CUT);
    for bad in ["M71 M72", "G1", "M", "M71;", "L37", "~M71", "M71 [ON]", "M71\nG0 X0", "M1234"] {
        refused(&one, &with("torchOnCommand", json!(bad)), "the torchOnCommand option (Torch on command) is");
    }
    // The commands do not swap: L39 is torch off, L38 is torch on.
    refused(&one, &with("torchOnCommand", json!("L39")), "write one command, L38 or M and a number");
    refused(&one, &with("torchOffCommand", json!("L38")), "write one command, L39 or M and a number");
    refused(&one, &with("touchOffCommand", json!("L38")), "write one command, M and a number");
    for n in [11, 12, 13, 14, 17, 18, 28, 29, 37, 98, 99] {
        refused(&one, &with("torchOffCommand", json!(format!("M{n}"))), "which WinCNC itself uses");
    }
    refused(&one, &with("torchOffCommand", json!("m071")), "name the same command");
    refused(&one, &with("touchOffCommand", json!("M72")), "name the same command");
    // L38 finds no plate, so it needs a touch-off macro.
    let mut l38 = with("torchOnCommand", json!("L38"));
    l38["torchOffCommand"] = json!("L39");
    let nc = clean(&one, &l38).replace("\r\n", "\n");
    assert!(nc.contains("\nM73\nL38\nG1 "), "{nc}");
    l38["touchOffBy"] = json!("torchon");
    l38["touchOffCommand"] = json!("none");
    refused(&one, &l38, "L38 does not find the plate");
}

/// A torch on macro can run the touch-off macro itself. A program that
/// writes both would touch the plate two times at each pierce, and one that
/// writes none of them would fire from an unknown height.
#[test]
fn the_plate_is_touched_one_time_at_each_pierce() {
    let one = section("", "", CUT);
    for none in ["", "none", "NONE"] {
        let mut o = self_touching();
        o["touchOffCommand"] = json!(none);
        let nc = clean(&one, &o).replace("\r\n", "\n");
        laws(&nc);
        assert!(nc.contains("\nG0 X0.0 Y0.0\nM71\nG1 "), "{none:?}: {nc}");
        // The program writes no touch-off for the other kind of table.
        let mut o = with("touchOffBy", json!("program"));
        o["touchOffCommand"] = json!(none);
        let out = post(&one, &o);
        assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
        assert!(out.warnings[0].contains("names no command - the torch would fire from the height that it is at"), "{:?}", out.warnings);
        assert!(!out.program.contains("M71"), "{}", out.program);
    }
    let nc = clean(&one, &table()).replace("\r\n", "\n");
    assert!(nc.contains("\nG0 X0.0 Y0.0\nM73\nM71\nG1 "), "{nc}");
    // Both: refused, and no torch word is written.
    let out = post(&one, &with("touchOffBy", json!("torchon")));
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("two times at each pierce") && out.warnings[0].contains("\"M73\""), "{:?}", out.warnings);
    assert_eq!(code(&out.program.replace("\r\n", "\n")), ["G22", "G90", "G40"]);
    // Also in a program with more than one cut.
    let nc = clean(PLATE, &self_touching()).replace("\r\n", "\n");
    laws(&nc);
    assert_eq!((nc.matches("\nM71\n").count(), nc.matches("\nM72\n").count(), nc.matches("M73").count()), (5, 5, 0));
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

/// The control has one THC configuration for the whole program, and the
/// program has no stop: a later operation cannot ask a different one.
#[test]
fn two_operations_ask_the_same_heights_and_delay_of_the_control() {
    let two = |a: &str, b: &str| {
        let second = section("", b, CUT).replace("; HSMW-CNC v1\n", "").replace("Plasma1", "Plasma2");
        format!("{}{second}", section("", a, CUT))
    };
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
    // Equal values, and a value that only one operation states, post.
    for (a, b) in [(" PIERCE3800 DELAY500", " PIERCE3800 DELAY500"), (" PIERCE3800", ""), ("", " PIERCE3800")] {
        assert_eq!(clean(&two(a, b), &t).matches("M71").count(), 2);
    }
    // The program does the delay itself: each operation has its own.
    let nc = clean(&two(" DELAY500", " DELAY1500"), &with("pierceDelay", json!("program")));
    assert!(nc.contains("G4 X0.5") && nc.contains("G4 X1.5"), "{nc}");
    // A skipped cut asks nothing.
    let nc = clean(&two(" PIERCE3800", " PIERCE5000"), &with("resumeFrom", json!(2)));
    assert_eq!(nc.matches("M71").count(), 1, "{nc}");
}

#[test]
fn arcs_state_their_centre_from_the_start_and_a_full_circle_is_two_halves() {
    let quarter = "Feed X 10000 Y 0 Z 6000 F 2500000\nArc CCW X 0 Y 10000 Z 6000 F 2500000 I 0 J 0\nArc CW X 10000 Y 0 Z 6000 F 2500000 I 0 J 0\n";
    let nc = clean(&section("", "", quarter), &table()).replace("\r\n", "\n");
    laws(&nc);
    // J0.0 and I0.0 are written: a word that is not there keeps its last value (3.1r5 p. 136).
    assert!(nc.contains("\nG3 X0.0 Y10.0 I-10.0 J0.0 F2500.0\nG2 X10.0 Y0.0 I0.0 J-10.0 F2500.0\n"), "{nc}");
    let full = "Feed X 10000 Y 0 Z 6000 F 2500000\nArc CCW X 10000 Y 0 Z 6000 F 2500000 I 0 J 0\n";
    let nc = clean(&section("", "", full), &table()).replace("\r\n", "\n");
    laws(&nc);
    assert!(nc.contains("\nG3 X-10.0 Y0.0 I-10.0 J0.0 F2500.0\nG3 X10.0 Y0.0 I10.0 J0.0 F2500.0\n"), "{nc}");
    // #3442: an arc below the output step is no arc block.
    let tiny = "Feed X 10000 Y 0 Z 6000 F 2500000\nArc CCW X 10000 Y 0.03 Z 6000 F 2500000 I 0 J 0\n";
    let nc = clean(&section("", "", tiny), &table());
    assert!(!nc.contains("G3"), "{nc}");
}

#[test]
fn the_setup_origin_moves_the_program_to_the_operators_zero() {
    let nc = clean(&section("PARAM OriginX 5\nPARAM OriginY -5\n", "", CUT), &table()).replace("\r\n", "\n");
    assert!(nc.contains("\nG0 X-5.0 Y5.0\n") && nc.contains("\nG1 X5.0 Y5.0 F2500.0\nG1 X5.0 Y15.0 F2500.0\n"), "{nc}");
}

#[test]
fn a_partial_program_keeps_the_preamble_and_skips_the_cuts_that_are_done() {
    let full = clean(PLATE, &table()).replace("\r\n", "\n");
    let nc = clean(PLATE, &with("resumeFrom", json!(4))).replace("\r\n", "\n");
    laws(&nc);
    assert!(nc.contains("[PARTIAL PROGRAM - RESUMES AT CUT 4]"), "{nc}");
    assert_eq!((nc.matches("SKIPPED AS ALREADY CUT").count(), nc.matches("\nM71\n").count()), (3, 2), "{nc}");
    let from = |s: &str| s[s.find("[CUT 4 ").expect("cut 4")..].to_owned();
    assert_eq!(from(&nc), from(&full));
    refused(PLATE, &with("resumeFrom", json!(6)), "the program has 5 cuts");
}

#[test]
fn text_of_the_user_cannot_become_a_command() {
    let id = ProgramId { notes: vec!["PLATE ] M71 {X} ~G28 % # [ END".into()], ..Default::default() };
    let out = engine::run_program_with(CPS, &sidekick(), &section("PARAM SetupName A] L38\n", "", CUT), &table(), &id).expect("runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let nc = out.program.replace("\r\n", "\n");
    laws(&nc);
    assert!(nc.contains("[PLATE M71 X G28 END]") && nc.contains("[SETUP: A L38]"), "{nc}");
}

#[test]
fn the_post_refuses_what_a_wincnc_plasma_table_has_no_sourced_word_for() {
    let t = table();
    let bare = |kind: &str| {
        format!("; HSMW-CNC v1\nPARAM OperationName Plasma1\nPARAM OperationKind {kind}\nSECTION\nRapid X 0 Y 0 Z 6000\n{CUT}ENDSECTION\n")
    };
    refused(&bare("Plasma Profile"), &t, "operation Plasma1: the Plasma Profile path carries no plasma record");
    refused(&bare("2D Contour"), &t, "operation Plasma1: a 2D Contour operation is not plasma cutting");
    refused(&section("PARAM SpindleSpeed 3000\n", "", CUT), &t, "a plasma torch turns no spindle");
    refused(&section("PARAM Coolant mist\n", "", CUT), &t, "a plasma table has none");
    refused(&section("", " AUTOFEED", CUT), &t, "states no cutting feed");
    refused(&section("", " EDGESTART", CUT), &t, "there is no plate under it");
    refused(&section("", " CONTROL", CUT), &t, "set the compensation to computer");
    refused(&section("", "", "Feed X 10000 Y 0 Z 6000 F 2500000 A 10000 B 0 C 0\n"), &t, "a tilted move");
    refused(&section("", "", "Feed X 10000 Y 0 Z 4000 F 2500000\n"), &t, "the control owns the torch height");
    refused(&section("", "", "Feed X 10000 Y 0 Z 6000\n"), &t, "states no feed");
    refused(&section("", "", "Arc CCW X 10000 Y 0 Z 6000 F 2500000 I 5000 K 6000\n"), &t, "a plasma cut is flat");
    refused(&section("", "", &format!("{CUT}CYCLE DRILL X 0 Y 0 Z -1000 R 2000\n")), &t, "a canned cycle");
    refused(&section("", "", CUT).replace("TORCH OFF C0\n", "TORCH OFF C0\nFeed X 0 Y 0 Z 6000 F 2500000\n"), &t, "with the torch off");
    // The engine's own refusals of a hook that this post does not have.
    refused(&section("", "", &format!("THC OFF\n{CUT}THC ON\n")), &t, "THC");
    refused(&section("", "", &format!("COMP LEFT 750\n{CUT}COMP OFF\n")), &t, "onRadiusCompensation");
    refused(&section("", " MARK300", "").replace("TORCH ON C0 OUTER\nTORCH OFF C0\n", "MARK\n"), &t, "does not define onMark");
}

#[test]
fn only_the_operators_zero_is_a_work_offset() {
    let two = section("PARAM SetupName Sheet\n", "", CUT).replace("PARAM WorkOffset 1\n", "PARAM WorkOffset 2\n");
    let out = post(&two, &table());
    assert!(out.warnings.iter().any(|w| w.contains("work offset 2")), "{:?}", out.warnings);
    laws(&out.program.replace("\r\n", "\n"));
}

#[test]
fn a_machine_that_is_no_plasma_table_is_refused() {
    let one = section("", "", CUT);
    for (mch, why) in [
        (Value::Null, "no machine is stated"),
        (json!({ "name": "Router", "kind": "mill" }), "Router is not declared a plasma machine"),
        (json!({ "name": "Tube", "kind": "plasma", "kinematics": { "static": { "rotaries": [{ "letter": "A", "direction": [1, 0, 0] }] } } }), "states a rotary axis"),
    ] {
        let out = engine::run_with(CPS, &mch, &one, &table()).expect("the engine runs");
        assert!(out.warnings.iter().any(|w| w.contains(why)), "want {why:?}, got {:?}", out.warnings);
        assert!(!out.program.contains("M71"), "{}", out.program);
    }
}

#[test]
fn the_torch_dwell_of_a_corner_rule_states_its_seconds() {
    let cut = "Feed X 10000 Y 0 Z 6000 F 2500000\nDWELL 250\nFeed X 10000 Y 10000 Z 6000 F 2500000\n";
    let out = post(&section("", "", cut), &table());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let nc = out.program.replace("\r\n", "\n");
    laws(&nc);
    assert!(nc.contains("F2500.0\nG4 X0.25\nG1 "), "{nc}");
}

/// The machine file has the numbers of the catalog, and no number that the
/// catalog does not give.
#[test]
fn the_sidekick_10_file_states_the_catalog_and_nothing_else() {
    const IN: f64 = 25.4;
    let m = parse_mch(MCH).expect("parses");
    assert_eq!((m.kind.as_deref(), m.post.as_deref()), (Some("plasma"), Some("WinCNC Plasma")));
    let axis = |n: &str| m.axes.iter().find(|a| a.name == n).unwrap_or_else(|| panic!("axis {n}"));
    for (name, length) in [("X", 65.0), ("Y", 122.0)] {
        let a = axis(name);
        let (lo, hi) = a.travel.expect("the cutting area");
        assert!((lo + length * IN).abs() < 1e-6 && (hi - length * IN).abs() < 1e-6, "{name}: {lo}..{hi}");
        assert!(a.feed.is_some_and(|f| (f - 1000.0 * IN).abs() < 1e-6), "{name}: {:?}", a.feed);
        assert_eq!(a.stroke, None, "{name}");
    }
    let z = axis("Z");
    assert_eq!((z.travel, z.feed, z.stroke), (None, None, None), "the catalog gives no Z number");
    assert_eq!((m.safe_retract_z, m.spindle_max, m.tool_count), (None, None, Some(1)));
    assert!(MCH.contains("Drafted, not checked on a machine"));
    // The soft limits of a table can differ from the catalog: said, not stated as travel.
    assert!(MCH.contains("compare the hilim line of your WINCNC.INI"));
}
