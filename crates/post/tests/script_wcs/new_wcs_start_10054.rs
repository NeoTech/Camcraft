//! #10054: after a work-offset change (WorkOffset 1 -> 2), a first feed, arc,
//! probe guard, or probe touch without all three `StartX`/`StartY`/`StartZ`
//! stated must be refused by name across every mill post instead of travelling
//! from the previous work offset's endpoint.
//!
//! Provenance: synthetic `.cnc` streams matching the issue's G54 -> G55 scenario.

use std::path::PathBuf;

use camcraft_post::cl::{ArcPlane, MoveKind};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::probe_rec::{GuardRec, TouchRec};
use camcraft_post::post::{engine, machine};
use serde_json::{Value, json};

const MILL_POSTS: [&str; 17] = [
    "carvera",
    "centroid-mill",
    "doosan-dnm",
    "fanuc",
    "fluidnc",
    "grbl",
    "grblhal",
    "haas",
    "heidenhain",
    "linuxcnc",
    "mach3",
    "mach4",
    "mazak",
    "richauto",
    "sinumerik-810m",
    "sinumerik",
    "tinyg",
];

fn read(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn machine_for(stem: &str) -> Value {
    if stem.starts_with("heidenhain") {
        return machine::mirror(&parse_mch(&read("assets/machines/fehlmann-picomax55.mch")).expect("Picomax 55"));
    }
    if stem == "sinumerik-810m" {
        return machine::mirror(&parse_mch(&read("assets/machines/emco-vmc-200.mch")).expect("EMCO VMC-200"));
    }
    let mut m: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("3axis-vmc");
    if let Some(o) = m.as_object_mut() {
        o.entry("safeRetractZ").or_insert(json!(0.0));
    }
    m
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>, center: Option<(f64, f64)>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn stream(second_wo: u32, starts: Vec<Record>, mut second_moves: Vec<Record>) -> String {
    let mut recs = vec![
        p("SetupName", json!("S1")),
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("ToolDiameter", json!(10.0)),
        p("SpindleSpeed", json!(6000.0)),
        p("ClearancePlane", json!(26.0)),
        Record::Tool { number: 1, name: "EM-10".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None, None),
        mv(MoveKind::Feed, 10.0, 10.0, -2.0, Some(300.0), None),
        Record::Section { begin: false },
        p("SetupName", json!("S2")),
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(second_wo)),
        p("SpindleSpeed", json!(6000.0)),
        p("ClearancePlane", json!(26.0)),
        Record::Section { begin: true },
    ];
    recs.extend(starts);
    recs.append(&mut second_moves);
    recs.push(Record::Section { begin: false });
    cnc::serialize(&recs)
}

#[test]
fn a_first_move_after_wcs_change_without_stated_start_is_refused() {
    let all_three = "StartX, StartY, StartZ";
    let cases = [
        ("feed", vec![], vec![mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0), None)], all_three),
        (
            "feed_missing_z",
            vec![p("StartX", json!(40.0)), p("StartY", json!(10.0))],
            vec![mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0), None)],
            "StartZ",
        ),
        (
            "arc",
            vec![],
            vec![mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0), Some((25.0, 10.0)))],
            all_three,
        ),
        (
            "touch",
            vec![],
            vec![Record::Touch(TouchRec { target: [40.0, 10.0, 5.0], expect: [40.0, 10.0, 5.0], feed: 300.0, measure: None })],
            all_three,
        ),
        (
            "guard",
            vec![],
            vec![Record::Guard(GuardRec { to: [40.0, 10.0, 5.0], feed: 300.0 })],
            all_three,
        ),
    ];
    let opts = json!({});
    for stem in MILL_POSTS {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let mach = machine_for(stem);
        for (label, starts, moves, want_missing) in &cases {
            let cnc = stream(2, starts.clone(), moves.clone());
            let out = engine::run_with(&cps, &mach, &cnc, &opts)
                .unwrap_or_else(|e| panic!("{stem} {label}: {e}"));
            assert!(
                out.warnings.iter().any(|w| w.contains("no stated StartX, StartY and StartZ") && w.contains(want_missing)),
                "{stem} {label}: expected missing-start refusal ({want_missing}), got warnings={:?}\nprogram={}",
                out.warnings,
                out.program
            );
        }
    }
}

#[test]
fn rapid_first_and_same_wcs_still_post_without_start_refusal() {
    let opts = json!({});
    for stem in MILL_POSTS {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let mach = machine_for(stem);
        // Rapid first in WorkOffset 2 posts normally.
        let rapid = stream(
            2,
            vec![],
            vec![mv(MoveKind::Rapid, 40.0, 10.0, 26.0, None, None), mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0), None)],
        );
        let out_rapid = engine::run_with(&cps, &mach, &rapid, &opts)
            .unwrap_or_else(|e| panic!("{stem} rapid: {e}"));
        assert!(
            !out_rapid.warnings.iter().any(|w| w.contains("no stated StartX, StartY and StartZ")),
            "{stem} rapid: unexpected refusal: {:?}",
            out_rapid.warnings
        );
        // Same work offset (1 -> 1) posts without start refusal.
        let same = stream(1, vec![], vec![mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0), None)]);
        let out_same = engine::run_with(&cps, &mach, &same, &opts)
            .unwrap_or_else(|e| panic!("{stem} same: {e}"));
        assert!(
            !out_same.warnings.iter().any(|w| w.contains("no stated StartX, StartY and StartZ")),
            "{stem} same: unexpected refusal: {:?}",
            out_same.warnings
        );
        // Full StartX/Y/Z stated in WorkOffset 2 clears the refusal.
        let stated = stream(
            2,
            vec![p("StartX", json!(40.0)), p("StartY", json!(10.0)), p("StartZ", json!(26.0))],
            vec![mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0), None)],
        );
        let out_stated = engine::run_with(&cps, &mach, &stated, &opts)
            .unwrap_or_else(|e| panic!("{stem} stated: {e}"));
        assert!(
            !out_stated.warnings.iter().any(|w| w.contains("no stated StartX, StartY and StartZ")),
            "{stem} stated: unexpected refusal: {:?}",
            out_stated.warnings
        );
    }
}
