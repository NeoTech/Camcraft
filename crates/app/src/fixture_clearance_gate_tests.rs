//! A near miss does not hide the #10244 refusal (#10375).
//! Provenance: the review on head 0bf903768b.

use super::{refuse_measured_clear, FixtureClearanceEntry, OpClearanceReport};
use crate::verify::clearance::FixtureClearance;
use crate::verify::FixturePart;

fn entry(collision: bool, below: bool) -> FixtureClearanceEntry {
    FixtureClearanceEntry {
        fixture: "clamp".into(),
        clearance: FixtureClearance {
            min_distance_mm: if collision { -1.0 } else { 0.2 },
            min_part: FixturePart::Shank,
            move_index: 1,
            hole: None,
            position: [0.0; 3],
            cutter: None,
            shank: None,
            holder: None,
            spindle: None,
            holes: Vec::new(),
            used_mesh: false,
            unjudged_moves: 0,
        },
        below_threshold: below,
        collision,
    }
}

fn report(collision: bool, below: bool) -> OpClearanceReport {
    OpClearanceReport {
        key: "op".into(),
        name: "Face".into(),
        tool: "t".into(),
        checked: true,
        not_checked_reason: None,
        entries: vec![entry(collision, below)],
    }
}

#[test]
fn a_near_miss_keeps_the_entry_and_adds_the_reason() {
    let mut report = report(false, true);
    let mut not_checked = Vec::new();
    refuse_measured_clear(&mut report, &mut not_checked, None, "not judged".into());
    assert!(!report.checked);
    assert_eq!(report.entries.len(), 1);
    assert!(report.entries[0].below_threshold);
    assert_eq!(report.not_checked_reason.as_deref(), Some("not judged"));
    assert_eq!(not_checked.len(), 1);
}

#[test]
fn a_collision_keeps_its_verdict() {
    let mut report = report(true, false);
    let mut not_checked = Vec::new();
    refuse_measured_clear(&mut report, &mut not_checked, None, "not judged".into());
    assert!(report.checked);
    assert!(report.not_checked_reason.is_none());
    assert!(not_checked.is_empty());
    assert_eq!(report.entries.len(), 1);
}
