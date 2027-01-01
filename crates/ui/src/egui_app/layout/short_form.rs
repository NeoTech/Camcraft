//! The one rule for a name that is wider than its place: its first whole words, and where no
//! whole word fits, or another name of the same list would read the same, its start and its end
//! ("ROUGH_12…234", "Tap (float…er)"). Names that differ only between the two show the part where
//! they differ. The caller has the whole name on hover. Only a bounded number of letters is laid
//! out, for a name of any length.
//! Provenance: our own layout rule; no vendor material.

use std::borrow::Cow;

const DOTS: &str = "\u{2026}";
/// The most letters that are taken from each end, and the longest text that is measured whole.
const LETTERS: usize = 40;
const WHOLE: usize = 200;

/// `text` as it `fits`, told apart from the `others` of its list.
pub(in crate::egui_app) fn short_form<'a>(text: &'a str, others: &[&str], fits: &dyn Fn(&str) -> bool) -> Cow<'a, str> {
    if text.len() <= WHOLE && fits(text) {
        return text.into();
    }
    match first_words(text, fits).filter(|head| !others.iter().any(|o| *o != text && o.starts_with(head.as_str()))) {
        Some(head) => format!("{head} {DOTS}").into(),
        None => both_ends(text, others, fits).into(),
    }
}

/// The first whole words of `text` that fit with the dots after them, at least one.
fn first_words(text: &str, fits: &dyn Fn(&str) -> bool) -> Option<String> {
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

/// The most of 1 to `most` for which `ok` holds, by halves; 0 where 1 does not.
fn largest(most: usize, ok: impl Fn(usize) -> bool) -> usize {
    let (mut yes, mut no) = (0, most.saturating_add(1));
    while no > yes + 1 {
        let half = yes + (no - yes) / 2;
        if ok(half) { yes = half } else { no = half }
    }
    yes
}

/// The start and the end of `text`, as many letters as fit.
pub(in crate::egui_app) fn both_ends(text: &str, others: &[&str], fits: &dyn Fn(&str) -> bool) -> String {
    let all = text.chars().count();
    let ends = |t: &str, keep: usize| -> (String, String) {
        let tail = keep / 2;
        let back: Vec<char> = t.chars().rev().take(tail).collect();
        (t.chars().take(keep - tail).collect(), back.into_iter().rev().collect())
    };
    let form = |keep: usize| {
        let (head, tail) = ends(text, keep);
        format!("{head}{DOTS}{tail}")
    };
    let keep = largest((2 * LETTERS).min(all.saturating_sub(1)), |k| fits(&form(k)));
    let mine = ends(text, keep);
    // Where the others that read the same begin to differ from this one.
    let differs = others.iter().filter(|o| **o != text && ends(o, keep) == mine).map(|o| text.chars().zip(o.chars()).take_while(|(a, b)| a == b).count()).min();
    if let Some(from) = differs.filter(|_| keep > 0) {
        let part = |lead: usize, n: usize| {
            let (head, mid): (String, String) = (text.chars().take(lead).collect(), text.chars().skip(from).take(n).collect());
            let more = if from + n < all { DOTS } else { "" };
            format!("{head}{DOTS}{mid}{more}")
        };
        for lead in [2, 1, 0] {
            let n = largest(LETTERS, |n| fits(&part(lead, n)));
            if n > 0 {
                return part(lead, n);
            }
        }
    }
    match keep {
        0 if !fits(DOTS) => String::new(),
        _ => form(keep),
    }
}

#[cfg(test)]
#[path = "short_form_tests.rs"]
mod tests;
