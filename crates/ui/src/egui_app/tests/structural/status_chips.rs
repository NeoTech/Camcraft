//! #5233: the status strip carries three live chips at the right (units,
//! work offset, post) and no operation count (decision of 2026-11-28).
//! Provenance: our own behaviour tests over the real shell harness.

use super::*;

/// Painted strip texts that look like "<n> Operation(s)": there are none.
fn count_labels(h: &Harness<'static, ShellUi>) -> Vec<String> {
    painted(h)
        .into_iter()
        .map(|(t, _)| t)
        .filter(|t| {
            t.split_once(' ').is_some_and(|(n, word)| {
                n.chars().all(|c| c.is_ascii_digit()) && (word == "Operation" || word == "Operations")
            })
        })
        .collect()
}

#[test]
fn the_status_strip_shows_units_offset_and_post_chips_and_no_count() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run();
    let [(units, _), (offset, _), (post, _)] = super::super::super::panes::status_chip_texts(&h.state().state);
    assert_eq!(units, "mm");
    assert_eq!(offset, "G54");
    assert!(!post.is_empty(), "the post chip names the post");
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    for chip in [&units, &offset, &post] {
        assert!(texts.contains(chip), "the strip paints the chip {chip:?}");
    }
    assert!(count_labels(&h).is_empty(), "no operation count on the strip");
}

#[test]
fn the_units_chip_follows_the_document_unit() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.pending.push_back(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    h.state_mut().state.drain_actions();
    h.run();
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.contains(&"in".to_owned()), "the chip reads the new unit: {texts:?}");
}

#[test]
fn the_chips_sit_at_the_right_of_the_status_line() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run();
    let status = h.state().state.status.clone();
    let [(units, _), (offset, _), (post, _)] = super::super::super::panes::status_chip_texts(&h.state().state);
    let all = painted(&h);
    let x = |t: &str| all.iter().find(|(s, _)| s == t).map(|(_, p)| *p).expect("painted");
    let line = x(&status);
    let (u, o, p) = (x(&units), x(&offset), x(&post));
    assert!(line.x < u.x && u.x < o.x && o.x < p.x, "status | units | offset | post: {line:?} {u:?} {o:?} {p:?}");
    assert!((line.y - u.y).abs() < 12.0, "chips share the status row");
}
