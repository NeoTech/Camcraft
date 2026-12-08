//! The read-back suite of `camcraft-gcode`: rules over a parsed program use both readers, so the plan and the rules share one binary.
//! Provenance: RS-274/NGC (NISTIR 6556), ISO 6983, and the recorded CL and NC goldens of `crates/app/tests/golden` (CamCraft's own).
//! Gate map: covers camcraft_gcode::readback::{plan, report, trace, flatten, space, matcher, matcher_holes, coverage, check}.

mod coverage;
mod false_pass;
mod limits;
mod plan;
mod plan_match;
mod report;
mod two_ops;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use camcraft_cl::cl::text::from_text;
use camcraft_gcode::readback::{
    check, plan_op, CheckInput, ExpectedPlan, Limits, OpContext, OpFacts, OpPlan, PlanFrame, Report, RuleId, Status,
    StockBox, Unit,
};
use camcraft_gcode::{Dialect, ParseOptions, ReferencePositions};

const GOLDEN_POCKET_CL: &str = include_str!("../../../app/tests/golden/pocket_zigzag_plate_with_island.cl");
const GOLDEN_DRILL_CL: &str = include_str!("../../../app/tests/golden/drill_plate.cl");
const GOLDEN_CONTOUR_CL: &str = include_str!("../../../app/tests/golden/contour_plate_with_hole.cl");
const GOLDEN_DISC_CL: &str = include_str!("../../../app/tests/golden/contour_disc_hole.cl");
const GOLDEN_POCKET_NC: &str = include_str!("../../../app/tests/golden/nc/pocket_zigzag_plate_with_island.nc");
const GOLDEN_DRILL_NC: &str = include_str!("../../../app/tests/golden/nc/drill_plate.nc");
const GOLDEN_CONTOUR_NC: &str = include_str!("../../../app/tests/golden/nc/contour_plate_with_hole.nc");
const GOLDEN_CONTOUR_INCH_NC: &str = include_str!("../../../app/tests/golden/nc/inch/fanuc/contour_plate_with_hole.nc");
const GOLDEN_DISC_NC: &str = include_str!("../../../app/tests/golden/nc/linuxcnc/contour_disc_hole.nc");

/// The test stock of every case, work frame, mm.
pub const STOCK: StockBox = StockBox { min: [-5.0, -5.0, -10.0], max: [45.0, 30.0, 0.0] };

/// One read-back input: a program, how it is read, and its plan.
#[derive(Clone)]
pub struct Case {
    pub text: String,
    pub options: ParseOptions,
    pub unit: Unit,
    pub plan: ExpectedPlan,
    pub ops: Vec<OpContext>,
}

impl Case {
    pub fn new(text: &str, dialect: Dialect, unit: Unit, plans: Vec<OpPlan>) -> Case {
        let options = ParseOptions { dialect, references: ReferencePositions::zero(), ..ParseOptions::default() };
        let ops = plans
            .iter()
            .map(|p| OpContext { stock: Some(STOCK), tool_radius: 3.0, length_offset: Some(p.tool_number) })
            .collect();
        Case { text: text.to_string(), options, unit, plan: ExpectedPlan { ops: plans }, ops }
    }

    pub fn with_text(&self, text: String) -> Case {
        Case { text, ..self.clone() }
    }

    pub fn input(&self, limits: Limits) -> CheckInput<'_> {
        CheckInput {
            text: &self.text,
            options: &self.options,
            unit: self.unit,
            plan: &self.plan,
            ops: &self.ops,
            travel: [None; 3],
            path_tolerance: None,
            blends: false,
            limits,
        }
    }

    pub fn run_with(&self, limits: Limits) -> Report {
        check(&self.input(limits), &|| false).expect("no cancel was asked")
    }

    pub fn run(&self) -> Report {
        self.run_with(Limits::DEFAULT)
    }
}

/// The plan of one golden `.cl` in the identity frame, at offset G54.
pub fn golden_plan(cl: &str, name: &str, tool: u32) -> OpPlan {
    let path = from_text(cl).expect("golden CL parses");
    let facts = OpFacts { name, tool_number: tool, clearance_z: 5.0, retract_z: 5.0, work_offset: Some(1) };
    plan_op(&path, &facts, &PlanFrame::IDENTITY).expect("golden plans")
}

pub fn fanuc_pocket() -> Case {
    Case::new(GOLDEN_POCKET_NC, Dialect::fanuc(), Unit::Millimeters, vec![golden_plan(GOLDEN_POCKET_CL, "Pocket1", 3)])
}

pub fn fanuc_drill() -> Case {
    Case::new(GOLDEN_DRILL_NC, Dialect::fanuc(), Unit::Millimeters, vec![golden_plan(GOLDEN_DRILL_CL, "Drill1", 4)])
}

pub fn fanuc_contour() -> Case {
    Case::new(GOLDEN_CONTOUR_NC, Dialect::fanuc(), Unit::Millimeters, vec![golden_plan(GOLDEN_CONTOUR_CL, "Contour1", 2)])
}

pub fn fanuc_contour_inch() -> Case {
    Case::new(GOLDEN_CONTOUR_INCH_NC, Dialect::fanuc(), Unit::Inches, vec![golden_plan(GOLDEN_CONTOUR_CL, "Contour1", 2)])
}

pub fn linuxcnc_contour() -> Case {
    Case::new(GOLDEN_DISC_NC, Dialect::linuxcnc(), Unit::Millimeters, vec![golden_plan(GOLDEN_DISC_CL, "Contour1", 2)])
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

fn join(lines: &[String]) -> String {
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

/// Replace `from` with `to` on 1-based `line`; the text must hit exactly one time.
pub fn mutate(text: &str, line: usize, from: &str, to: &str) -> String {
    let mut l = lines(text);
    let src = &l[line - 1];
    assert_eq!(src.matches(from).count(), 1, "line {line} {src:?} must hold {from:?} one time");
    l[line - 1] = src.replacen(from, to, 1);
    join(&l)
}

/// Remove 1-based `line`.
pub fn drop_line(text: &str, line: usize) -> String {
    let mut l = lines(text);
    l.remove(line - 1);
    join(&l)
}

/// Insert `new` so that it becomes 1-based `line`.
pub fn insert_line(text: &str, line: usize, new: &str) -> String {
    let mut l = lines(text);
    l.insert(line - 1, new.to_string());
    join(&l)
}

/// The source text of 1-based `line`.
pub fn line_of(text: &str, line: usize) -> String {
    lines(text)[line - 1].clone()
}

/// The report has a finding of `rule` on `line`.
pub fn has(report: &Report, rule: RuleId, line: usize) -> bool {
    report.findings.iter().any(|f| f.rule == rule && f.line == line)
}

pub fn status(report: &Report, rule: RuleId) -> Status {
    report.status(rule).cloned().expect("every rule is in the report")
}

/// The three rules of this PR pass, there is no finding, and the others are not built yet.
pub fn assert_clean(report: &Report) {
    assert!(report.findings.is_empty(), "findings: {:#?}", report.findings);
    for rule in [RuleId::Readable, RuleId::PlanMatch, RuleId::Coverage] {
        assert_eq!(status(report, rule), Status::Pass, "{rule:?}");
    }
    for rule in [RuleId::RapidInStock, RuleId::Clearance, RuleId::TravelLimits, RuleId::PathTolerance] {
        assert_eq!(status(report, rule), Status::NotChecked("rule not built".to_string()), "{rule:?}");
    }
    assert!(report.passed() && report.unjudged().is_none());
}

/// Run `f` on a worker; fail on a panic or when no answer comes in five seconds.
pub fn in_time<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(v) => {
            assert!(worker.join().is_ok(), "worker panicked");
            v
        }
        Err(_) => panic!("no answer in 5 s (hang or panic)"),
    }
}
