//! Synthetic M6800 jobs for #9378, from the CamCraft installation and stream formats.
//! Gate map: covers assets/posts/lnc-m6800.cps and camcraft_post::post::engine.

use super::{PATH, SCRIPT, machine, machine_file, options, post, refused};
use camcraft_post::post::{engine, js::ProgramId};
use serde_json::{Value, json};

#[test]
fn empty_selection_writes_nothing_and_real_records_require_an_installation() {
    let probe = engine::run(SCRIPT, &Value::Null, "").unwrap();
    assert!(probe.warnings.is_empty());
    assert!(probe.program.is_empty());

    // No cutting bounds or tool list for the first three streams.
    for path in [
        "PARAM OperationName Incomplete\n",
        "THREAD END\n",
        "Rapid X 0 Y 0 Z 10000\n",
        PATH,
    ] {
        refused(&Value::Null, path, &Value::Null, "requires SYIL X7");
    }
    let id = ProgramId {
        notes: vec!["Reduced accuracy".into()],
        ..Default::default()
    };
    let err = engine::run_program_with(SCRIPT, &Value::Null, "", &Value::Null, &id)
        .expect_err("a program note must not disappear during selection");
    assert!(err.to_string().contains("program notes"), "{err}");
}

#[test]
fn incomplete_jobs_are_refused_even_on_a_verified_machine() {
    for path in ["", "PARAM OperationName Incomplete\n", "TOOL 3 Test\n"] {
        refused(&machine(), path, &options(), "incomplete program");
    }
    let dangling = format!("{PATH}TOOL 7 Test\n");
    refused(&machine(), &dangling, &options(), "incomplete program");
    refused(&machine(), "THREAD END\n", &options(), "thread cycles");
    let stray = format!("{PATH}THREAD END\n");
    refused(&machine(), &stray, &options(), "thread cycles");
    let empty = include_str!("../../recorded/streams/empty_section.cnc");
    refused(&machine(), empty, &options(), "no positioned tool");

    // Legacy jobs without a SECTION marker still open on their first move.
    let legacy = PATH.replace("ENDSECTION\n", "").replace("SECTION\n", "");
    assert_eq!(post(&legacy), post(PATH));
    refused(
        &machine(),
        &legacy,
        &Value::Null,
        "verify this installation",
    );
}

#[test]
fn matching_controller_does_not_verify_the_mill_spindle_or_changer() {
    let mut m = machine();
    m["name"] = json!("Other mill");
    refused(&m, PATH, &options(), "requires SYIL X7");

    let mut m = machine();
    m["kinematics"]["static"]["head"]["spindleRanges"] = json!([[0, 3000], [3000, 12000]]);
    refused(&m, PATH, &options(), "manual spindle range changes");

    let mut m = machine();
    m["tooling"]["change_call"] = json!({"call":"L6"});
    refused(&m, PATH, &options(), "requires a T/M06 changer");
}

#[test]
fn a_locked_at_zero_still_requires_no_offset_parent_or_rtcp() {
    let mut m = machine();
    m["rtcp"] = json!(false);
    m["kinematics"]["static"]["rotaries"] = json!([{
        "letter":"A", "direction":[1,0,0], "travel":[-180,180], "turnsPart":true
    }]);
    let mut opts = options();
    opts["verifiedParkedA"] = json!(true);
    let out = engine::run_with(SCRIPT, &m, PATH, &opts).unwrap();
    assert_eq!(out.program.replace("\r\n", "\n"), post(PATH));
    for (field, value) in [
        ("zeroOffset", json!(1)),
        ("parent", json!("B")),
        ("turnsPart", json!(false)),
        ("travel", json!([1, 180])),
        ("travel", json!([-180, -1])),
    ] {
        let mut changed = m.clone();
        changed["kinematics"]["static"]["rotaries"][0][field] = value;
        refused(&changed, PATH, &opts, "locked at zero");
    }
    m["rtcp"] = json!(true);
    refused(&m, PATH, &opts, "locked at zero");
}

#[test]
fn indexed_and_simultaneous_sections_are_refused_even_without_rotary_words() {
    let path = PATH.replacen("SECTION\n", "PARAM SectionMode 3-axis\nSECTION\n", 1);
    assert_eq!(post(&path), post(PATH));
    for mode in ["3+2 indexed", "simultaneous 5-axis"] {
        refused(
            &machine(),
            &path.replace("3-axis", mode),
            &options(),
            "indexed and simultaneous operations",
        );
    }
}

#[test]
fn program_number_and_header_comment_are_each_refused() {
    for id in [
        ProgramId {
            number: 42,
            numbered: true,
            ..Default::default()
        },
        ProgramId {
            comment: "First fixture".into(),
            ..Default::default()
        },
    ] {
        let Err(error) = engine::run_program_with(SCRIPT, &machine(), PATH, &options(), &id) else {
            panic!("lost program identity {id:?}");
        };
        assert!(
            error
                .to_string()
                .contains("numbered programs and header comments"),
            "{id:?}: {error}"
        );
        let err = engine::run_program_with(SCRIPT, &Value::Null, "", &Value::Null, &id)
            .expect_err("a program header is not an empty selection");
        assert!(
            err.to_string().contains("requires SYIL X7"),
            "{id:?}: {err}"
        );
    }
}

#[test]
fn g53_requires_an_exact_four_place_inch_retract_from_a_metric_file() {
    let mut file = machine_file();
    let mut opts = options();
    opts["Units"] = json!("inch");
    opts["verifiedControlUnits"] = json!("inch");
    for z in [-2.5, -10.0] {
        file["kinematics"]["default"]["parts"][0]["parts"][1]["safe_retract"] = json!(z);
        refused(&file, PATH, &opts, "safe_retract Z representable");
    }
    file["kinematics"]["default"]["parts"][0]["parts"][1]["safe_retract"] = json!(-25.4);
    let out = engine::run_with(SCRIPT, &file, PATH, &opts).unwrap();
    let retracts: Vec<_> = out.program.lines().filter(|s| s.contains("G53")).collect();
    assert_eq!(retracts, ["G90 G53 Z-1.0000"; 2]);
}

#[test]
fn helical_entry_refusal_names_the_alternatives_and_a_linear_ramp_posts() {
    let (entry, _) = PATH.split_once("Plunge").unwrap();
    let helix = format!(
        "{entry}Arc CCW X 7000 Y -2000 Z 5000 F 120000 I 6000 J -2000\nRapid X 7000 Y -2000 Z 15000\nENDSECTION\n"
    );
    refused(
        &machine(),
        &helix,
        &options(),
        "set Entry to Ramp or Plunge",
    );
    let ramp = helix
        .replace("Arc CCW", "Feed")
        .replace(" I 6000 J -2000", "");
    assert!(post(&ramp).contains("G01 X2.000 Y0.000 Z4.000 F120.000"));
}

#[test]
fn low_hop_refusal_names_the_heights_and_a_traverse_at_clearance_posts() {
    let hop = |height| {
        PATH.replace(
            "TOOL 3",
            &format!("PARAM RetractPlane {height}.000000\nTOOL 3"),
        )
        .replace(
            "Y 0 Z 15000",
            &format!("Y 0 Z {height}000\nRapid X 21000 Y 0 Z {height}000"),
        )
    };
    refused(
        &machine(),
        &hop(10),
        &options(),
        "set Retract Z to Clearance Z",
    );
    assert!(post(&hop(15)).contains("G00 Z14.000\nG00 X16.000 Y2.000"));
}
