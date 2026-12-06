//! Which Checks row owns each stored warning (#5504, review of #5700): one
//! exhaustive match over `Warning`, so a new warning kind does not compile
//! until it is placed. Every kind that stops the post belongs to a row, or
//! marks its operation as not judged; only the advisory kinds (those that
//! never stop the post) belong to no row. A test pins that split against
//! `Warning::blocks_post` for every kind.
//! Provenance: our own code over our own warning kinds; no HSMWorks
//! material.

use camcraft_app::verify::Warning;

/// What a stored warning means for the Checks tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheckClass {
    /// The tool, shank, holder or a rapid against the part, the stock or
    /// an avoid face; a gouge or a crossing.
    Collision,
    /// A fixture or the machine table.
    Fixture,
    /// The path could not be judged: no check may pass for its operation.
    Unjudged,
    /// Advice only: it never stops the post and no check owns it.
    Advisory,
}

/// The one classification of a warning.
pub(crate) fn class(w: &Warning) -> CheckClass {
    match w {
        Warning::Crossing { .. }
        | Warning::Gouge { .. }
        | Warning::ShankHit { .. }
        | Warning::SweepHit { .. }
        | Warning::RapidInStock { .. }
        | Warning::RapidInPart { .. }
        | Warning::FirstTraverseLow { fixture: false, .. }
        | Warning::HolderHit { .. }
        | Warning::Envelope { .. }
        | Warning::StockChamferGouge { .. }
        | Warning::AvoidHit { .. }
        | Warning::StockDeburrGouge { .. }
        | Warning::UndercutLift { .. } => CheckClass::Collision,
        Warning::FixtureHit { .. }
        | Warning::FirstTraverseLow { fixture: true, .. }
        | Warning::FirstTraverseUnderTable { .. } => CheckClass::Fixture,
        Warning::NonFinite { .. } | Warning::RestUnjudged { .. } => CheckClass::Unjudged,
        Warning::Scallop { .. }
        | Warning::ProbeSearch { .. }
        | Warning::SinkerFinishOrder { .. }
        | Warning::DrillUndersize { .. }
        | Warning::StrategyFallback { .. }
        | Warning::FluteShort { .. }
        | Warning::PlungeTooDeep { .. }
        | Warning::EntryNotRecommended { .. }
        | Warning::EntryStandIn { .. }
        | Warning::PlungeIntoStock { .. }
        | Warning::EngagementExceeded { .. } => CheckClass::Advisory,
    }
}

/// One warning of every kind (both `fixture` values of the first
/// traverse).
#[cfg(test)]
pub(crate) fn every_kind() -> Vec<Warning> {
    use camcraft_app::verify::{AdvisedEntry, FallbackCause, FixturePart};
    vec![
        Warning::Crossing { moves: [0, 1] },
        Warning::Gouge { at: 0 },
        Warning::ShankHit { at: 0, part: true },
        Warning::SweepHit { at: 0, part: false },
        Warning::RapidInStock { at: 0 },
        Warning::RapidInPart { at: 0 },
        Warning::FirstTraverseLow { at: 0, height_mm: 8.0, top_mm: 10.0, fixture: false, tilted: false },
        Warning::FirstTraverseLow { at: 0, height_mm: 8.0, top_mm: 10.0, fixture: true, tilted: false },
        Warning::FirstTraverseUnderTable { at: 0, height_mm: 5.0, limit_mm: 2.0 },
        Warning::HolderHit { at: 0, part: true, short_mm: 1.0 },
        Warning::FixtureHit { at: 0, fixture_part: FixturePart::Holder },
        Warning::NonFinite { at: 0 },
        Warning::Envelope { at: 0, gouge_mm: 0.1, rest_mm: 0.0 },
        Warning::RestUnjudged { at: 0, cells: 1, claims: 1 },
        Warning::Scallop { at: 0, mm: 0.1, gate_mm: 0.05 },
        Warning::ProbeSearch { at: 0, mm: 5.0, limit_mm: 2.0 },
        Warning::SinkerFinishOrder { at: 0, finish_mm: 1.0, rough_mm: 2.0 },
        Warning::StockChamferGouge { at: 0 },
        Warning::AvoidHit { at: 0, item: 0, part: FixturePart::Shank, short_mm: 1.0 },
        Warning::StockDeburrGouge { at: 0 },
        Warning::DrillUndersize { at: 0, hole_mm: 6.0, drill_mm: 5.0 },
        Warning::UndercutLift { at: 0 },
        Warning::StrategyFallback { at: 0, areas: 1, cause: FallbackCause::Adaptive },
        Warning::FluteShort { at: 0, flute_mm: 10.0, depth_mm: 12.0 },
        Warning::PlungeTooDeep { at: 0, mm: 5.0, limit_mm: 2.0 },
        Warning::EntryNotRecommended { at: 0, entry: AdvisedEntry::Plunge, inside: true },
        Warning::EntryStandIn { at: 0, entries: 1 },
        Warning::PlungeIntoStock { at: 0 },
        Warning::EngagementExceeded { at: 0, measured_deg: 120.0, limit_deg: 90.0 },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_warning_that_stops_the_post_belongs_to_a_check() {
        for w in every_kind() {
            let c = class(&w);
            assert_eq!(c == CheckClass::Advisory, !w.blocks_post(), "{w:?} is {c:?}");
        }
    }

    #[test]
    fn a_low_first_traverse_belongs_to_collision_or_fixture() {
        let low = |fixture| Warning::FirstTraverseLow { at: 0, height_mm: 8.0, top_mm: 10.0, fixture, tilted: false };
        assert_eq!(class(&low(false)), CheckClass::Collision, "into the stock");
        assert_eq!(class(&low(true)), CheckClass::Fixture, "into a fixture");
    }
}
