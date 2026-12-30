//! #7144: Mach3 and Mach4 posts declare `manualLoadTools = true` so a
//! hand-loaded tool gets load/unload stops (`(...)` + `M0`), never `Tn M6`.
//! Provenance: issue #7144, RS-274 / Mach3 & Mach4 M0 program stop.
//! Gate map: covers assets/posts/mach3.cps, assets/posts/mach4.cps,
//! camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};

const MACH3: &str = include_str!("../../../../assets/posts/mach3.cps");
const MACH4: &str = include_str!("../../../../assets/posts/mach4.cps");
const MACHINE: &str = include_str!("../../../../assets/machines/3axis-vmc.mch");
const DRILL: &str = "PARAM SpindleSpeed 1500\nTOOL 4 DRILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nENDSECTION\n";

fn manual_drill() -> String {
    DRILL.replace("TOOL 4 DRILL", "PARAM ToolManualLoad 1\nTOOL 4 DRILL")
}

fn count(program: &str, line: &str) -> usize {
    program.lines().filter(|l| *l == line).count()
}

fn at(program: &str, line: &str) -> usize {
    program.lines().position(|l| l == line).unwrap_or_else(|| panic!("{line} missing:\n{program}"))
}

const LOAD: &str = "(LOAD T4 DRILL BY HAND - NO TOOL CHANGE)";
const UNLOAD: &str = "(REMOVE T4 DRILL BY HAND)";

#[test]
fn mach3_and_mach4_manual_tool_gets_load_and_unload_stops_and_no_m6() {
    let mch = parse_mch(MACHINE).expect("machine");
    let m = machine::mirror(&mch);

    for (name, cps) in [("mach3", MACH3), ("mach4", MACH4)] {
        let two_manual = format!("{}{}", manual_drill(), manual_drill());
        let out = engine::run(cps, &m, &two_manual).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        let prog = out.program;

        assert_eq!(count(&prog, "T4 M6"), 0, "{name}: no T4 M6:\n{prog}");
        assert_eq!(count(&prog, LOAD), 1, "{name}:\n{prog}");
        assert_eq!(count(&prog, UNLOAD), 1, "{name}:\n{prog}");
        let lines: Vec<_> = prog.lines().collect();
        let load = at(&prog, LOAD);
        assert_eq!(lines[load + 1], "M0", "{name}:\n{prog}");
        assert_eq!(lines[load - 1], "M5", "{name}:\n{prog}");
        assert_eq!(count(&prog, "G43 H4"), 2, "{name}:\n{prog}");
        assert!(load < at(&prog, "G43 H4"), "{name}:\n{prog}");
        let unload = at(&prog, UNLOAD);
        assert_eq!(lines[unload + 1], "M0", "{name}:\n{prog}");
        assert!(unload < at(&prog, "M30"), "{name}:\n{prog}");

        // Next changer tool comes after unload stop.
        let changer = format!("{}PARAM SpindleSpeed 2000\nTOOL 7 ENDMILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 10000 10000 2000\nENDSECTION\n", manual_drill());
        let next_prog = engine::run(cps, &m, &changer).expect("changer").program;
        assert_eq!(count(&next_prog, "T4 M6"), 0, "{name}:\n{next_prog}");
        assert!(at(&next_prog, UNLOAD) < at(&next_prog, "T7 M6"), "{name}:\n{next_prog}");

        // Unmarked tool still changes by M6.
        let unmarked = engine::run(cps, &m, DRILL).expect("unmarked").program;
        assert_eq!(count(&unmarked, "T4 M6"), 1, "{name}:\n{unmarked}");
        assert_eq!(count(&unmarked, LOAD), 0, "{name}:\n{unmarked}");

        // #7850: two different manual tools. The same-tool case above never
        // runs unloadManual(true) and then a second LOAD in one change.
        let next_manual = manual_drill()
            .replace("TOOL 4 DRILL", "TOOL 7 ENDMILL")
            .replace("SpindleSpeed 1500", "SpindleSpeed 2000");
        let pair = format!("{}{}", manual_drill(), next_manual);
        let pair_out = engine::run(cps, &m, &pair).unwrap_or_else(|e| panic!("{name} pair: {e}"));
        assert!(
            pair_out.warnings.is_empty(),
            "{name} pair: {:?}",
            pair_out.warnings
        );
        let pair_prog = pair_out.program;
        let remove_t4 = "(REMOVE T4 DRILL BY HAND)";
        let load_t7 = "(LOAD T7 ENDMILL BY HAND - NO TOOL CHANGE)";
        let pair_lines: Vec<_> = pair_prog.lines().collect();
        let remove_at = at(&pair_prog, remove_t4);
        let load_t7_at = at(&pair_prog, load_t7);
        assert!(
            remove_at < load_t7_at,
            "{name}: REMOVE T4 before LOAD T7:\n{pair_prog}"
        );
        assert_eq!(
            pair_lines[remove_at + 1],
            "M0",
            "{name}: M0 after REMOVE T4:\n{pair_prog}"
        );
        assert_eq!(
            pair_lines[load_t7_at + 1],
            "M0",
            "{name}: M0 after LOAD T7:\n{pair_prog}"
        );
        assert_eq!(count(&pair_prog, "T4 M6"), 0, "{name}:\n{pair_prog}");
        assert_eq!(count(&pair_prog, "T7 M6"), 0, "{name}:\n{pair_prog}");
    }
}

#[test]
fn mach4_first_manual_tool_lifts_with_g28_g30_and_g53() {
    let mch = parse_mch(MACHINE).expect("machine");
    let mut m = machine::mirror(&mch);
    m["safeRetractZ"] = serde_json::json!(150.0);
    let stream = manual_drill();

    for (method, lift_line) in [
        ("G28", "G91 G28 Z0."),
        ("G30", "G91 G30 Z0."),
        ("G53", "G53 G00 Z150."),
    ] {
        let out = engine::run_with(
            MACH4,
            &m,
            &stream,
            &serde_json::json!({ "safeRetract": method }),
        )
        .unwrap_or_else(|e| panic!("{method}: {e}"));
        assert!(out.warnings.is_empty(), "{method}: {:?}", out.warnings);
        let prog = out.program;
        let start = at(&prog, "G17 G90 G54 G40 G80");
        let lift = at(&prog, lift_line);
        let load = at(&prog, LOAD);
        assert!(
            start < lift && lift < load,
            "{method}: expected {lift_line} between start ({start}) and LOAD ({load}):\n{prog}"
        );
    }
}

#[test]
fn mach4_first_manual_tool_g53_without_safe_retract_z_warns() {
    let mch = parse_mch(MACHINE).expect("machine");
    let mut m = machine::mirror(&mch);
    m.as_object_mut().expect("machine").remove("safeRetractZ");
    m["name"] = serde_json::json!("NoRetractBench");
    let stream = manual_drill();

    let out = engine::run_with(
        MACH4,
        &m,
        &stream,
        &serde_json::json!({ "safeRetract": "G53" }),
    )
    .expect("run");
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("NoRetractBench") && w.contains("safeRetractZ")),
        "expected warning naming machine and safeRetractZ, got: {:?}",
        out.warnings
    );
}

#[test]
fn mach4_first_manual_tool_repeated_lifts_once_and_loads_once() {
    let mch = parse_mch(MACHINE).expect("machine");
    let m = machine::mirror(&mch);
    let stream = format!("{}{}", manual_drill(), manual_drill());

    let out = engine::run(MACH4, &m, &stream).expect("run");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let prog = out.program;
    assert_eq!(count(&prog, LOAD), 1, "\n{prog}");
    let load = at(&prog, LOAD);
    let lifts_before_load = prog
        .lines()
        .take(load)
        .filter(|l| *l == "G91 G28 Z0.")
        .count();
    assert_eq!(lifts_before_load, 1, "\n{prog}");
}

#[test]
fn mach4_changer_then_manual_tool_lifts_once_before_load() {
    let mch = parse_mch(MACHINE).expect("machine");
    let m = machine::mirror(&mch);
    let changer_then_manual = format!(
        "{}{}",
        DRILL,
        manual_drill().replace("TOOL 4 DRILL", "TOOL 7 ENDMILL")
    );
    let load_t7 = "(LOAD T7 ENDMILL BY HAND - NO TOOL CHANGE)";

    let out = engine::run(MACH4, &m, &changer_then_manual).expect("run");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let prog = out.program;
    assert_eq!(count(&prog, "T4 M6"), 1, "\n{prog}");
    assert_eq!(count(&prog, load_t7), 1, "\n{prog}");
    let load = at(&prog, load_t7);
    let lifts_before_load = prog
        .lines()
        .take(load)
        .filter(|l| *l == "G91 G28 Z0.")
        .count();
    assert_eq!(lifts_before_load, 1, "\n{prog}");
}
