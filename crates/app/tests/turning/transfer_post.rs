//! #4599 part d: the posted hand-off of a Transfer operation. The stream carries the transfer's
//! numbers on its part-transfer record and a release record after the cut; each section whose
//! setup states its work spindle names it; the Fanuc lathe post writes the pick-off in the words
//! the machine file states for the receiving spindle (made-up codes here, no builder's real ones).
//!
//! Expected values come from the inputs: the transfer's numbers (`transfer()`: sync 800 rpm,
//! phase 90 degrees, pick-off Z 120, grip 20, withdraw Z 450, seat check and unload asked), the
//! 1-based places of the setups' work spindles (main 2, sub 3), and the codes of `codes()`.
//!
//! Gate map (#4599): covers camcraft_app::posting (posting_transfer: the hand-off numbers, the
//! release record, the WorkSpindle parameter).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{LoadMachine, SetSetupSpindle};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{OpParams, PartOffCut, TransferOp};
use camcraft_app::post::cnc::Record;
use camcraft_app::post::cnc_transfer::{HandOff, ReleaseRec};
use camcraft_post::machine::{SpindleCodes, TransferCodes, WorkSpindle, ZSense};
use serde_json::json;

use super::turning_transfer::{create, part_params, sub_lathe, transfer, two_stage_world};

/// Made-up words: no machine builder's real codes.
fn codes() -> TransferCodes {
    let w = |s: &str| Some(s.to_owned());
    TransferCodes {
        sync_on: w("M701"),
        sync_off: w("M702"),
        phase_sync: w("M703"),
        phase_address: w("R"),
        clamp: w("M711"),
        unclamp: w("M712"),
        torque_skip: w("M721"),
        catcher: w("M731"),
    }
}

/// The sub lathe with its sub-spindle on a one-letter axis B and the hand-off words stated.
fn worded_lathe() -> Machine {
    worded_lathe_with(ZSense::Control)
}

pub(super) fn worded_lathe_with(z_sense: ZSense) -> Machine {
    let mut m = sub_lathe();
    m.axes = vec![AxisLimits { name: "B".to_owned(), travel: Some((0.0, 600.0)), ..AxisLimits::default() }];
    let words = |f: &str, r: &str, s: &str| SpindleCodes { forward: Some(f.into()), reverse: Some(r.into()), stop: Some(s.into()) };
    // The main chuck's own open word: a transfer with no part-off cut opens it before the withdraw.
    // This machine lists `aux` first, so `main` states its start and stop words too (M03, M04,
    // M05 here); the sub-spindle's are its own (second review of #4600).
    if let Some(main) = m.work_spindles.iter_mut().find(|w| w.id == "main") {
        main.transfer = Some(TransferCodes { unclamp: Some("M612".to_owned()), ..TransferCodes::default() });
        main.spindle_words = Some(words("M03", "M04", "M05"));
    }
    if let Some(sub) = m.work_spindles.iter_mut().find(|w| w.id == "sub") {
        *sub = WorkSpindle {
            z_axis: Some("B".to_owned()),
            z_sense: Some(z_sense),
            transfer: Some(codes()),
            spindle_words: Some(words("M203", "M204", "M205")),
            ..sub.clone()
        };
    }
    m
}

fn at(text: &str, what: &str) -> usize {
    text.find(what).unwrap_or_else(|| panic!("{what:?} not in:\n{text}"))
}

#[test]
fn the_stream_carries_the_transfer_numbers_and_the_release_after_the_cut() {
    let (world, mut h) = two_stage_world();
    let cut = PartOffCut::from_part(&part_params()).expect("a cut");
    create(&world, &mut h, "T1", OpParams::Transfer(TransferOp { part_off: Some(cut), ..transfer() }));
    let records = camcraft_app::posting::stream_records(&world).expect("posts");
    let want = HandOff { sync_rpm: 800.0, phase_deg: Some(90.0), pickoff_z: 120.0, grip: 20.0, seat_check: true };
    let hand = records.iter().position(|r| *r == Record::Transfer { from: 2, to: 3, hand: Some(want) }).expect("the hand-off");
    let rel = ReleaseRec { from: 2, to: 3, withdraw_z: 450.0, sever_check: false, unload: true, open_from: false };
    let release = records.iter().position(|r| *r == Record::Release(rel)).expect("the release");
    // Second review of #4600 (by design): the grip stands after the blade's approach, before the
    // cut's first feed move; the release right after its last one, before the blade's retract.
    let cutting = |r: &Record| matches!(r, Record::Move(m) if m.kind != camcraft_app::cl::MoveKind::Rapid);
    let first_cut = records.iter().position(cutting).expect("the cut");
    let last_cut = records.iter().rposition(cutting).expect("the cut");
    let last_move = records.iter().rposition(|r| matches!(r, Record::Move(_))).expect("the retract");
    let end = records.iter().rposition(|r| matches!(r, Record::Section { begin: false })).expect("the end");
    assert!(hand + 1 == first_cut && release == last_cut + 1, "grip, cut, release: {records:?}");
    assert!(release < last_move && last_move < end, "the retract after the release: {records:?}");
    let begin = records.iter().position(|r| matches!(r, Record::Section { begin: true })).expect("a section");
    let named = records.iter().position(|r| *r == Record::Param { name: "WorkSpindle".into(), value: json!("main") });
    assert!(named.is_some_and(|i| i < begin), "the section names its work spindle first: {records:?}");
}

#[test]
fn a_setup_that_states_no_spindle_names_none() {
    let (world, mut h) = two_stage_world();
    h.execute(&world, SetSetupSpindle::new(&world, "Main", None).expect("no spindle"));
    create(&world, &mut h, "P1", part_params());
    let records = camcraft_app::posting::stream_records(&world).expect("posts");
    assert!(!records.iter().any(|r| matches!(r, Record::Param { name, .. } if name == "WorkSpindle")), "{records:?}");
}

#[test]
fn the_lathe_post_writes_the_hand_off_in_the_machine_words() {
    // Second review of #4600 (by design): no Part operation ahead (it would free the piece before
    // the grip). The transfer has no cut, so the giving chuck still holds the part: its own open
    // word (M612) comes after the clamp and the seat check, before the withdraw.
    let (world, mut h) = two_stage_world();
    create(&world, &mut h, "T1", OpParams::Transfer(transfer()));
    h.execute(&world, LoadMachine::new(&world, "sub.mch".into(), Some(worded_lathe())).expect("machine"));
    let path = std::env::temp_dir().join(format!("camcraft-4599-d-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    camcraft_app::posting::post_setup(&world, &path).expect("the program posts");
    let text = std::fs::read_to_string(&path).expect("written");
    let _ = std::fs::remove_file(&path);
    let order = [
        "G97 S800 M03",
        "(PART TRANSFER 2->3 - GRIP 20)",
        "M701",
        "M703 R90.",
        "M712",
        "G53 B120.",
        "M711",
        "M721",
        "M612",
        "G53 B450.",
        "M702",
        "M731",
    ];
    let from = at(&text, "(PART TRANSFER 2->3 - GRIP 20)");
    let tail = &text[from.saturating_sub(400)..];
    for w in order.windows(2) {
        assert!(at(tail, w[0]) < at(tail, w[1]), "{} before {}:\n{text}", w[0], w[1]);
    }
    assert!(tail.rfind("M712").is_some_and(|i| i > at(tail, "M731")), "the unload opens the chuck last: {text}");
    assert!(!text.contains("(PART TRANSFER 2->3)"), "a transfer is never a comment: {text}");
}

#[test]
fn a_transfer_without_a_cut_is_refused_when_the_giving_chuck_states_no_open_word() {
    // Second review of #4600: without its open word the giving chuck stays closed, and the
    // withdraw would pull the part against it. The post refuses by name.
    let (world, mut h) = two_stage_world();
    create(&world, &mut h, "T1", OpParams::Transfer(transfer()));
    let mut m = worded_lathe();
    for w in &mut m.work_spindles {
        if w.id == "main" {
            w.transfer = None;
        }
    }
    h.execute(&world, LoadMachine::new(&world, "sub.mch".into(), Some(m)).expect("machine"));
    let path = std::env::temp_dir().join(format!("camcraft-4599-open-{}.nc", std::process::id()));
    let err = camcraft_app::posting::post_setup(&world, &path).expect_err("refused");
    let _ = std::fs::remove_file(&path);
    assert!(err.contains("part transfer 2->3") && err.contains("unclamp") && err.contains("'main'"), "{err}");
}

/// End to end (issue #4599, "Done means"): the part-c document - the transfer with its cut, then a
/// face in the Sub setup against the carried piece - posts through the Fanuc lathe post. The
/// hand-off is in the machine words, and the Sub section is in the machine's frame (its Z the
/// post mirrors): the section says so and its spindle turns in its own reverse word M204 (M03 seen
/// from the sub-spindle).
#[test]
fn a_two_stage_program_posts_with_the_hand_off_and_the_mirrored_stage_2() {
    use super::turning_transfer_carry::{carry_world, face_in_sub, hand_over, transfer as carry_transfer};
    let (world, mut h) = carry_world(true, worded_lathe_with(ZSense::Post));
    hand_over(&world, &mut h, carry_transfer());
    face_in_sub(&world, &mut h).expect("F1 generates in Sub");
    let path = std::env::temp_dir().join(format!("camcraft-4599-d2-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let posted = camcraft_app::posting::post_setup(&world, &path);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::remove_file(&path);
    posted.expect("the program posts");
    let hand = at(&text, "M701");
    let release = at(&text, "M702");
    // Second review of #4600 (by design): stage 2 turns the sub-spindle in its own stated word
    // (M204, its M04 sense), never the plain M04 that drives the main spindle.
    let stage_2 = at(&text, "(SUB-SPINDLE SUB - Z MIRRORED BY THE POST - M204 IN MACHINE FRAME)");
    assert!(hand < release && release < stage_2, "hand-off, release, then stage 2:\n{text}");
    // S2500: the facing tool's catalog speed (TN-1600-0R8, 2500 rpm since main's f528cf596).
    assert!(text[stage_2..].contains("G97 S2500 M204") && text[stage_2..].contains("M205"), "{text}");
    assert!(!text[stage_2..].contains(" M04") && !text[stage_2..].lines().any(|l| l == "M05"), "{text}");
    // Second review of #4600: from the clamp to the withdraw the blade leaves the cut in X only;
    // no Z word goes past the cut's own Z toward the receiving spindle's chuck.
    let (clamp, withdraw) = (at(&text, "M711"), at(&text, "G53 B450."));
    assert!(clamp < withdraw, "{text}");
    let z_words: Vec<(bool, f64)> = text[clamp..withdraw]
        .lines()
        .filter_map(|l| {
            let z = l.split_whitespace().find_map(|w| w.strip_prefix('Z'))?.parse::<f64>().ok()?;
            Some((l.starts_with("G01"), z))
        })
        .collect();
    let top = z_words.iter().filter(|(feed, _)| *feed).map(|(_, z)| *z).reduce(f64::max).expect("the cut's feeds");
    assert!(z_words.iter().all(|(_, z)| *z <= top + 1e-9), "a blade move past Z {top} while gripped:\n{text}");
}
