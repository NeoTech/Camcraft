//! The one rule for a name that is too wide. Here a letter is one point wide.
//! Provenance: our own tests.

use std::cell::Cell;

use super::{both_ends, short_form};

fn at(text: &str, others: &[&str], room: usize) -> String {
    short_form(text, others, &|t| t.chars().count() <= room).into_owned()
}

#[test]
fn a_name_keeps_whole_words_or_both_its_ends() {
    assert_eq!(at("Top of stock", &[], 12), "Top of stock");
    assert_eq!(at("Top of stock", &["Work offset"], 11), "Top of \u{2026}");
    assert_eq!(at("Top of stock", &["Top of model"], 11), "Top o\u{2026}stock", "two names of one list");
    assert_eq!(at("ROUGH_123456789012345678901234", &[], 12), "ROUGH_\u{2026}01234");
    assert_eq!(at("FINISH_123456789012345678901234", &[], 12), "FINISH\u{2026}01234");
    let taps = ["Tap", "Tap (floating holder)", "Tap (rigid, chip break)"];
    let shown: Vec<String> = taps.iter().map(|t| at(t, &taps, 12)).collect();
    assert_eq!(shown, ["Tap", "Tap (f\u{2026}lder)", "Tap (r\u{2026}reak)"]);
}

#[test]
fn names_that_differ_in_the_middle_show_where() {
    let names = ["LONGNAME_SIDE_A_OF_THE_PLATE", "LONGNAME_SIDE_B_OF_THE_PLATE"];
    for room in 5..28 {
        let (a, b) = (at(names[0], &names, room), at(names[1], &names, room));
        assert_ne!(a, b, "{room}");
        assert!(a.chars().count() <= room && b.chars().count() <= room, "{a} and {b} in {room}");
    }
}

#[test]
fn a_very_long_name_costs_a_bounded_number_of_letters() {
    let letters = Cell::new(0);
    let fits = |t: &str| {
        letters.set(letters.get() + t.len());
        t.chars().count() <= 8
    };
    let long = "W".repeat(10_000);
    assert_eq!(both_ends(&long, &[], &fits), "WWWW\u{2026}WWW");
    assert_eq!(short_form(&long, &[&format!("{long}A")], &fits).chars().count(), 8);
    assert!(letters.get() < 4_000, "{} letters were measured", letters.get());
}

#[test]
fn no_room_gives_nothing() {
    assert_eq!(at("Heights", &[], 1), "\u{2026}");
    assert_eq!(at("Heights", &[], 0), "");
    assert_eq!(at("", &[], 0), "");
}
