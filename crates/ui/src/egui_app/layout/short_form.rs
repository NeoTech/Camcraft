//! The one rule for a name that is wider than its place: its first whole words, and where no
//! whole word fits, or another name of the same list would read the same, its start and its end
//! ("ROUGH_12…234", "Tap (float…er)"). Names that differ only between the two show the part where
//! they differ, and names that still read the same have their place in the list after them
//! ("WW…W (2)"). The caller has the whole name on hover. Only a bounded number of letters is laid
//! out, for a name of any length, and a sign that is joined from several is never cut apart.
//! Provenance: our own layout rule; no vendor material. What joins two signs is from the public
//! Unicode text segmentation rules (UAX #29), in the part that names use.

use std::borrow::Cow;

const DOTS: &str = "\u{2026}";
/// The most letters that are taken from each end, and the longest text that is measured whole.
const LETTERS: usize = 40;
const WHOLE: usize = 200;
/// The most names that read alike whose forms are compared; more of them all get their place.
const ALIKE: usize = 24;

type Fits<'a> = &'a dyn Fn(&str) -> bool;

/// `text` as it `fits`, told apart from the other names of its list `all`, which may hold it.
pub(in crate::egui_app) fn short_form<'a>(text: &'a str, all: &[&str], fits: Fits<'_>) -> Cow<'a, str> {
    if text.len() <= WHOLE && fits(text) {
        return text.into();
    }
    match first_words(text, fits).filter(|head| !all.iter().any(|o| *o != text && o.starts_with(head.as_str()))) {
        Some(head) => format!("{head} {DOTS}").into(),
        None => both_ends(text, all, fits).into(),
    }
}

/// The first whole words of `text` that fit with the dots after them, at least one.
fn first_words(text: &str, fits: Fits<'_>) -> Option<String> {
    let mut best = None;
    for (end, _) in text.match_indices(' ').take_while(|(end, _)| *end <= WHOLE) {
        let head = text.get(..end).unwrap_or_default();
        // An opened bracket is no whole word.
        let closed = head.rfind('(').filter(|at| !head[*at..].contains(')')).unwrap_or(head.len());
        let head = head[..closed].trim_end_matches([' ', '\u{b7}', ',', '-', ':']);
        if head.is_empty() {
            continue;
        }
        if !fits(&format!("{head} {DOTS}")) {
            break;
        }
        best = Some(head.to_owned());
    }
    best
}

/// Whether `next` belongs to the sign that `last` ends: an accent, a variation, a skin tone, the
/// joiner and what it joins, and the second letter of a flag.
fn joined(last: char, next: char, flag_open: bool) -> bool {
    let c = u32::from(next);
    last == '\u{200d}'
        || flag_open && (0x1_f1e6..=0x1_f1ff).contains(&c)
        || matches!(c, 0x200d | 0x0300..=0x036f | 0x0483..=0x0489 | 0x0591..=0x05bd | 0x064b..=0x065f | 0x0900..=0x0903 | 0x093a..=0x094f | 0x0e31 | 0x0e34..=0x0e3a | 0x0e47..=0x0e4e | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff | 0x20d0..=0x20ff | 0xfe00..=0xfe0f | 0xfe20..=0xfe2f | 0x1_f3fb..=0x1_f3ff | 0xe_0020..=0xe_007f | 0xe_0100..=0xe_01ef)
}

/// The signs of `text`, each whole.
fn signs(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut from, mut last, mut flags) = (0, None, 0_usize);
    for (at, c) in text.char_indices() {
        if last.is_some_and(|l| !joined(l, c, flags % 2 == 1)) {
            out.extend(text.get(from..at));
            (from, flags) = (at, 0);
        }
        flags = if (0x1_f1e6..=0x1_f1ff).contains(&u32::from(c)) { flags.saturating_add(1) } else { 0 };
        last = Some(c);
    }
    out.extend(text.get(from..).filter(|t| !t.is_empty()));
    out
}

/// The most of 1 to `most` for which `ok` holds, by halves; 0 where 1 does not.
fn largest(most: usize, ok: impl Fn(usize) -> bool) -> usize {
    let (mut yes, mut no) = (0, most.saturating_add(1));
    while no > yes + 1 {
        let half = yes + (no - yes) / 2;
        if ok(half) { yes = half } else { no = half }
    }
    yes
}

/// The first and the last signs of `all`, `keep` in total.
fn ends<'s, 't>(all: &'s [&'t str], keep: usize) -> (&'s [&'t str], &'s [&'t str]) {
    let tail = keep / 2;
    (all.get(..keep - tail).unwrap_or(all), all.get(all.len().saturating_sub(tail)..).unwrap_or_default())
}

/// The start and the end of `text`, as many signs as fit, told apart from the names `all`.
pub(in crate::egui_app) fn both_ends(text: &str, all: &[&str], fits: Fits<'_>) -> String {
    let (form, alike) = form_of(text, all, fits);
    let same = alike.len() > ALIKE || alike.iter().any(|o| form_of(o, all, fits).0 == form);
    let place = all.iter().position(|o| *o == text).filter(|_| same);
    match place {
        Some(at) => {
            let mark = format!(" ({})", at.saturating_add(1));
            format!("{}{mark}", form_of(text, &[], &|t| fits(&format!("{t}{mark}"))).0)
        }
        None => form,
    }
}

/// The form of `text` with both its ends or with the part that differs, and the names of `all`
/// that have the same ends.
fn form_of<'o>(text: &str, all: &[&'o str], fits: Fits<'_>) -> (String, Vec<&'o str>) {
    let own = signs(text);
    let form = |keep: usize| {
        let (head, tail) = ends(&own, keep);
        format!("{}{DOTS}{}", head.concat(), tail.concat())
    };
    let keep = largest((2 * LETTERS).min(own.len().saturating_sub(1)), |k| fits(&form(k)));
    let mine = ends(&own, keep);
    let (mut alike, mut differs) = (Vec::new(), usize::MAX);
    for other in all.iter().filter(|o| **o != text) {
        let theirs = signs(other);
        if ends(&theirs, keep) == mine {
            differs = differs.min(own.iter().zip(&theirs).take_while(|(a, b)| a == b).count());
            alike.push(*other);
        }
    }
    // Where the others that read the same begin to differ from this one.
    if !alike.is_empty() && keep > 0 {
        let part = |lead: usize, n: usize| {
            let (head, mid) = (own.iter().take(lead), own.iter().skip(differs).take(n));
            let more = if differs + n < own.len() { DOTS } else { "" };
            format!("{}{DOTS}{}{more}", head.copied().collect::<String>(), mid.copied().collect::<String>())
        };
        for lead in [2, 1, 0] {
            let n = largest(LETTERS, |n| fits(&part(lead, n)));
            if n > 0 {
                return (part(lead, n), alike);
            }
        }
    }
    (if keep == 0 && !fits(DOTS) { String::new() } else { form(keep) }, alike)
}

#[cfg(test)]
#[path = "short_form_tests.rs"]
mod tests;
