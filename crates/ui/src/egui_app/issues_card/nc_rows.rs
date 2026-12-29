//! Issues for a read-only NC file (#2221). The document keeps its own post verdict.
//! Provenance: CamCraft's NcSimReport, source map and Issues card.

use camcraft_app::nc_sim::{NcFindingKind, NcSimReport};

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::State;

/// Keep live failures, for example a second file that failed to open, above
/// the cached report. Do not read fixture or operation checks from the project.
pub(super) fn current(state: &State, report: &[IssueRow]) -> Vec<IssueRow> {
    let mut rows = super::status_reasons::actions(state);
    rows.extend_from_slice(report);
    rows
}

fn row(level: Level, line: usize, message: &str) -> IssueRow {
    // The NC runner uses zero for a finding it cannot place on a source line.
    let (fix, cause) = if line == 0 {
        (Fix::NcProgram, format!("NC file · {message}"))
    } else {
        let prefix = format!("line {line}: ");
        let why = message.strip_prefix(&prefix).unwrap_or(message);
        (Fix::NcLine(line), format!("NC line {line} · {why}"))
    };
    IssueRow { level, cause, fix, op: None, say: Say::default() }
}

/// Build once when the program starts. A cycle can have several findings
/// on one line. Keep each reason and its original one-based line.
pub(crate) fn of(report: &NcSimReport) -> Vec<IssueRow> {
    let mut rows = Vec::new();
    let mut gouge = false;
    for finding in &report.findings {
        let level = match finding.kind {
            NcFindingKind::RapidNotJudged | NcFindingKind::PlungeNotJudged | NcFindingKind::Path => Level::Review,
            _ => Level::Failed,
        };
        gouge |= finding.kind == NcFindingKind::Gouge;
        rows.push(row(level, finding.line, &finding.message));
    }
    // Stock deviation can find a gouge even when no path check named a move.
    if let Some(d) = &report.deviation
        && d.max_gouge > report.tol
        && !gouge
    {
        let message = format!("Stock gouge of {} mm exceeds the tolerance of {} mm.", d.max_gouge, report.tol);
        rows.push(row(Level::Failed, 0, &message));
    }
    rows.extend(report.program_problems.iter().map(|reason| row(Level::Failed, 0, reason)));
    rows.extend(report.notes.iter().map(|reason| row(Level::Note, 0, reason)));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::nc_sim::{NcFinding, NcStockSummary};

    #[test]
    fn nc_issues_preserve_each_cause_and_never_hold_the_document_post() {
        let finding = |line, kind, message: &str| NcFinding { line, section: 0, kind, message: message.into() };
        let report = NcSimReport {
            sections: vec![],
            stock: NcStockSummary { cells_x: 1, cells_y: 1, cell_mm: 1.0, max_top_z_mm: None },
            deviation: None,
            tol: 0.01,
            findings: vec![
                finding(6, NcFindingKind::Fixture, "Fixture strike"),
                finding(6, NcFindingKind::RapidNotJudged, "Rapid not judged"),
                finding(9, NcFindingKind::Fixture, "Fixture strike"),
                finding(0, NcFindingKind::Machine, "Travel limit"),
            ],
            program_problems: vec!["Tool capacity exceeded".into()],
            notes: vec!["No target model".into()],
        };
        let rows = of(&report);
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].fix, Fix::NcLine(6));
        assert_eq!(rows[1].fix, Fix::NcLine(6));
        assert_eq!(rows[1].level, Level::Review);
        assert_ne!(rows[0].key(), rows[2].key());
        assert!(rows[3..].iter().all(|row| row.fix == Fix::NcProgram));
        assert_eq!(rows[5].level, Level::Note);
        assert!(rows.iter().all(|row| row.operation().is_none() && !row.say.stops));
        assert_eq!(super::super::rows::Counts::from_rows(&rows).stops, 0);
    }
}
