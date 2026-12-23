//! The machine family of an operation kind (split from `kinds.rs`, **400-line files**).
//! Provenance: our own domain model; no vendor material consulted.

/// The two machine families a document's `.mch` kind can belong to
/// (M5.2 stage A): a mill and its live tooling speak Mill, a lathe
/// speaks Turn, and a mill-turn's machine kind admits both. The
/// ribbon's darkening is a courtesy; this pairing, enforced at the
/// command door, is the law.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Mill,
    Turn,
    /// The plasma table's torch work (#670): admitted on a plasma
    /// table only - a mill-turn spins steel, it strikes no arc.
    Plasma,
    /// The wire EDM's work (#532): admitted on a wire EDM only - the
    /// wire and its spark gap are that machine's condition table.
    WireEdm,
    /// The sinker EDM's electrode work (#541): admitted on a sinker
    /// EDM only.
    Sinker,
    /// Abrasive waterjet work (#1881): admitted on a waterjet only;
    /// its operation is the waterjet profile (#1883).
    Waterjet,
    /// Laser cutting (#4081): admitted on a laser cutter only; its
    /// operation is the laser profile.
    Laser,
    /// A user's own graph of kernel stages (#7712): no machine admits it
    /// until this build can generate one.
    Custom,
}

impl Family {
    /// The pairing in one place (M6.2): the command door, the ribbon's
    /// hiding and the combo's filtering all read this - the table that
    /// used to be hand-typed twice (panes' `admits`, the door's
    /// `matches!`) is one function now.
    #[must_use]
    pub fn admits(self, machine: crate::machine::Kind) -> bool {
        use crate::machine::Kind;
        matches!(
            (self, machine),
            (Family::Mill | Family::Turn, Kind::MillTurn)
                | (Family::Mill, Kind::Mill)
                | (Family::Turn, Kind::Lathe)
                | (Family::Plasma, Kind::Plasma)
                | (Family::WireEdm, Kind::WireEdm)
                | (Family::Sinker, Kind::SinkerEdm)
                | (Family::Waterjet, Kind::Waterjet)
                | (Family::Laser, Kind::Laser)
        )
    }

    /// The family's work, in the words a refusal names ("milling work").
    #[must_use]
    pub fn work(self) -> &'static str {
        match self {
            Family::Mill => "milling",
            Family::Turn => "turning",
            Family::Plasma => "plasma cutting",
            Family::WireEdm => "wire EDM",
            Family::Sinker => "sinker EDM",
            Family::Waterjet => "waterjet",
            Family::Laser => "laser cutting",
            Family::Custom => "custom graph",
        }
    }

    /// The machine the family's work needs, as a refusal names it.
    #[must_use]
    pub fn machine(self) -> &'static str {
        match self {
            Family::Mill => "mill",
            Family::Turn => "lathe",
            Family::Plasma => "plasma table",
            Family::WireEdm => "wire EDM",
            Family::Sinker => "sinker EDM",
            Family::Waterjet => "waterjet",
            Family::Laser => "laser cutter",
            Family::Custom => "machine",
        }
    }
}
