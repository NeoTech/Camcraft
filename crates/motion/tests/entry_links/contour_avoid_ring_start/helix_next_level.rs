//! #9163: a Helix entry whose transition is a helix too. The turns of each
//! level are a whole number, so the first helix could drop more in one turn
//! than the second one. The second then met the steep floor of the first and
//! cut more than one stepdown: 4.40 mm with a 4 mm stepdown.
//!
//! Provenance: the inputs of issue #9163 and of its scope comment, our own
//! test; no vendor material.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, contour, contour_avoid};

use super::{EPS, deepest_in, item, params, square};

/// Helix entry at plunge height 5 with a Linear lead, `levels` stepdowns.
fn helix(step: f64, levels: f64, radius: f64) -> ContourParams {
    let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, Link::Clearance);
    p.links.approach.plunge_height = 5.0;
    p.helix_radius = radius;
    p.stepdown = step;
    p.bottom_z = -step * levels;
    p
}

/// A feed deeper than one stepdown, or a rapid in stock that stands to `top`.
fn fault(t: &Toolpath, p: &ContourParams, top: f64) -> Option<String> {
    assert!(t.is_chained() && t.all_finite(), "the motion is kept");
    let [(feed, k), (rapid, j)] = deepest_in(t, top, p.tool_diameter * 0.5, 0);
    let at = |k: usize| format!("{:?} -> {:?}", t.moves[k].from, t.moves[k].to);
    if rapid > EPS {
        return Some(format!("rapid {} in {rapid:.3} mm", at(j)));
    }
    (feed > p.stepdown + EPS).then(|| format!("feed {} cuts {feed:.3} mm", at(k)))
}

/// Every row, so that a red run names each deep one.
fn assert_none(faults: Vec<String>) {
    assert!(faults.is_empty(), "{} deep rows:\n{}", faults.len(), faults.join("\n"));
}

/// The job of the issue: 4 mm of stock over Top Z that only `stock_top` states.
#[test]
fn stock_that_only_stock_top_states_leaves_the_second_helix_within_one_stepdown() {
    let mut faults = Vec::new();
    for radius in [2.0, 2.4, 2.5, 3.0, 4.0, 4.4, 4.5, 10.0] {
        for transition in [None, Some(Entry3D::Helix)] {
            let mut p = helix(4.0, 3.0, radius);
            p.links.transition = transition;
            p.links.approach.stock_top = Some(4.0);
            let t = contour(&square(20.0), &p).expect("the input of issue #9163");
            faults.extend(fault(&t, &p, 4.0).map(|w| format!("radius {radius}, {transition:?}: {w}")));
        }
    }
    assert_none(faults);
}

/// Two more readings of the issue at helix radius 3: 3.600 and 3.000 mm.
#[test]
fn smaller_stepdowns_leave_the_second_helix_within_one_stepdown() {
    let mut faults = Vec::new();
    for (step, top) in [(3.0, 3.0), (2.5, 2.0)] {
        let mut p = helix(step, 2.0, 3.0);
        p.links.approach.stock_top = Some(top);
        let t = contour(&square(20.0), &p).expect("the readings of the review of #9152");
        faults.extend(fault(&t, &p, top).map(|w| format!("step {step}, stock +{top}: {w}")));
    }
    assert_none(faults);
}

/// The top of the stock is stated: the first descent is longer, but one turn
/// of 7 or 8 mm can still come before two turns of 4.5 mm.
#[test]
fn stock_with_a_stated_top_leaves_the_second_helix_within_one_stepdown() {
    let mut faults = Vec::new();
    for top in [1.0, 2.0, 3.0, 3.5, 4.0] {
        for radius in [3.0, 4.0, 4.4] {
            let mut p = helix(4.0, 2.0, radius);
            p.links.approach.stock_top = Some(top);
            p.links.approach.material_top = Some(top);
            let t = contour(&square(20.0), &p).expect("carried stock with a stated top");
            faults.extend(fault(&t, &p, top).map(|w| format!("stock +{top}, radius {radius}: {w}")));
        }
    }
    assert_none(faults);
}

/// The same fault with no stock over Top Z: the transition has its own pitch.
#[test]
fn a_transition_pitch_leaves_the_second_helix_within_one_stepdown() {
    let mut faults = Vec::new();
    for (step, radius, pitch) in [(3.0, 4.0, 4.0), (2.0, 3.5, 4.0), (4.0, 4.5, 5.0), (4.0, 4.5, 9.0), (4.0, 4.5, 3.0)] {
        for level in [Link::Clearance, Link::Retract] {
            let mut p = helix(step, 3.0, radius);
            p.links.level = level;
            p.links.transition = Some(Entry3D::Helix);
            p.links.helix_pitch = pitch;
            let t = contour(&square(20.0), &p).expect("a transition with its own pitch");
            faults.extend(fault(&t, &p, 0.0).map(|w| format!("step {step}, radius {radius}, pitch {pitch}, {level:?}: {w}")));
        }
    }
    assert_none(faults);
}

/// A "Do not touch" item in the core, off the helix and off the ring, takes
/// the other emitter.
#[test]
fn an_item_leaves_the_second_helix_within_one_stepdown() {
    let mut faults = Vec::new();
    for (step, radius, pitch, top) in [(4.0, 3.0, 0.0, 4.0), (4.0, 4.0, 0.0, 4.0), (2.0, 3.5, 4.0, 0.0)] {
        let mut p = helix(step, 3.0, radius);
        p.links.transition = Some(Entry3D::Helix);
        p.links.helix_pitch = pitch;
        p.links.approach.stock_top = (top > 0.0).then_some(top);
        let t = contour_avoid(&square(20.0), &p, &item(4.0, 6.0, -1.0)).expect("an item in the core");
        faults.extend(fault(&t, &p, top).map(|w| format!("step {step}, radius {radius}, pitch {pitch}: {w}")));
    }
    assert_none(faults);
}

/// A helix over a floor that is not steeper than its own turn keeps its turns:
/// one turn of 9 mm on the later levels, two arcs each.
#[test]
fn a_helix_that_cuts_one_stepdown_keeps_its_turns() {
    let mut p = helix(4.0, 3.0, 4.5);
    p.links.transition = Some(Entry3D::Helix);
    p.links.helix_pitch = 9.0;
    let t = contour(&square(20.0), &p).expect("one turn on each level");
    let drops: Vec<f64> = t.moves.iter().filter(|m| m.arc.is_some() && m.to.z < m.from.z).map(|m| m.from.z - m.to.z).collect();
    assert_eq!(drops, vec![4.5; 6], "three levels of one turn");
    assert_eq!(fault(&t, &p, 0.0), None);
}
