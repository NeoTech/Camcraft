//! #8953: a vertical lead-in height of one stepdown or more turned the extra
//! pass of #8529 off on the bore side. The check read the stock under the
//! lead-in from that height, but the bore side's entry goes down to the
//! level and cuts the lead-in there. A Ramp entry then went down in rapid
//! 3 mm into stock, and each other entry fed two stepdowns deep.
//!
//! Provenance: the input of issue #8953, our own test; no vendor material.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, contour, contour_avoid};

use super::{ENTRIES, STEP, assert_safe, deepest, fault, issue_item, item, params, places, square};

const ARC_2: Lead = Lead::Arc { radius: 2.0 };
const ARC_5: Lead = Lead::Arc { radius: 5.0 };
/// The overlap and the lead-out (`None`: as the lead-in) of the issue's table.
const ENDS: [(f64, Option<Lead>); 3] = [(0.0, Some(Lead::None)), (3.0, None), (3.0, Some(Lead::None))];

fn high(entry: Entry3D, lead: Lead, height: f64, (overlap, lead_out): (f64, Option<Lead>)) -> ContourParams {
    let mut p = params(entry, lead, Link::Clearance);
    p.links.approach.lead_height = height;
    p.links.approach.overlap = overlap;
    p.links.approach.lead_out = lead_out;
    p
}

/// One stepdown, or what the bore-side arc cuts with no item (0.2 mm over).
fn limit(p: &ContourParams) -> f64 {
    if p.entry != Entry3D::Arc {
        return STEP;
    }
    STEP.max(deepest(&contour(&square(20.0), p).expect("no item"))[0].0)
}

#[test]
fn a_lead_in_height_of_a_stepdown_or_more_keeps_the_extra_pass() {
    for entry in ENTRIES {
        for height in [0.0, 3.9, 4.0, 5.0, 9.0] {
            for ends in ENDS {
                let p = high(entry, ARC_2, height, ends);
                let t = contour_avoid(&square(20.0), &p, &issue_item()).expect("the input of issue #8953");
                let what = format!("{entry:?}, height {height}, {ends:?}");
                assert_safe(&t, limit(&p), &what);
                let stepped = t.notes.iter().any(|n| n.contains("the ring at Z -8.000 starts at"));
                assert!(stepped, "{what}: the note names the level: {:?}", t.notes);
            }
        }
    }
}

/// A ring that keeps its start on each level gets no extra pass from the
/// height, with no item in its way.
#[test]
fn a_lead_in_height_adds_no_pass_where_the_ring_keeps_its_start() {
    for entry in ENTRIES {
        for height in [2.0, 4.0, 5.0] {
            let p = high(entry, ARC_2, height, ENDS[1]);
            let t = contour_avoid(&square(20.0), &p, &item(-8.0, -13.0, 20.0)).expect("a tall item");
            let what = format!("{entry:?}, height {height}");
            assert_safe(&t, limit(&p), &what);
            assert!(!t.notes.iter().any(|n| n.contains("one stepdown at a time")), "{what}: {:?}", t.notes);
        }
    }
}

/// A place can be refused by name, but only where it is refused with no
/// lead-in height also.
#[test]
fn an_item_anywhere_with_a_lead_in_height_leaves_each_entry_within_one_stepdown() {
    let run = |entry, lead, ends| {
        let (p, flat) = (high(entry, lead, STEP, ends), high(entry, lead, 0.0, ends));
        let most = limit(&p);
        let bad = |(x, y)| {
            let why = match contour_avoid(&square(20.0), &p, &item(x, y, -5.0)) {
                Ok(t) => fault(&t, most),
                Err(e) if !e.to_string().contains("entry refused") => Some(format!("no named refusal: {e}")),
                Err(e) => contour_avoid(&square(20.0), &flat, &item(x, y, -5.0)).is_ok().then(|| format!("only the height is refused: {e}")),
            };
            why.map(|why| format!("({x}, {y}): {why}"))
        };
        places().filter_map(bad).collect::<Vec<_>>()
    };
    std::thread::scope(|s| {
        let mut runs = Vec::new();
        for entry in ENTRIES {
            for (lead, ends) in [(ARC_5, ENDS[0]), (ARC_5, ENDS[1]), (ARC_2, ENDS[2])] {
                runs.push((entry, lead, ends, s.spawn(move || run(entry, lead, ends))));
            }
        }
        for (entry, lead, ends, run) in runs {
            let bad = run.join().expect("the sweep ran");
            assert!(bad.is_empty(), "{entry:?}, {lead:?}, {ends:?}: {} faults: {bad:?}", bad.len());
        }
    });
}
