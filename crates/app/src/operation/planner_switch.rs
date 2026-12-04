//! The one planner switch (#4055, #4878): the generate dispatch asks it
//! which planner runs each operation kind. It is the only code that reads
//! the process setting `CAMCRAFT_PLANNER`. The setting names operation
//! kinds (`pocket,offset`); a kind that it does not name keeps the old
//! planner. The default (not set) names no kind. A named kind that the
//! path kernel does not plan yet is refused by name: never a silent
//! fallback to the old planner (law 4).
//! Provenance: our own design record (`RECOMMENDED.md`, `## #4024`)
//! "The one switch", and the #4878 plan of 2026-11-30.

use std::sync::OnceLock;

use camcraft_motion::pathkernel::{PLANNER_ENV, PlannerEngine};

use super::kinds::KindInfo;
use super::{GenError, OpType};

/// The phase-1 kinds of the record: 2D milling and 3D Pocket.
pub const PHASE1_KINDS: [OpType; 16] = [
    OpType::Face,
    OpType::Contour,
    OpType::Pocket,
    OpType::Adaptive2D,
    OpType::Offset2D,
    OpType::Engrave,
    OpType::VCarve,
    OpType::Chamfer2D,
    OpType::Circular,
    OpType::Slot,
    OpType::TrochoidalSlot,
    OpType::Trace,
    OpType::SlotUndercut,
    OpType::Thread,
    OpType::Bore,
    OpType::Pocket3D,
];

/// The kinds that the path kernel plans (#3752: the 2D Pocket is the
/// first recipe). The dispatch arm of each kind reads the engine that
/// [`check_engine`] let through; no arm reads the setting.
pub const KERNEL_KINDS: [OpType; 1] = [OpType::Pocket];

/// Short names for the kinds whose type name has a `2D` tail.
const ALIASES: [(&str, OpType); 3] = [
    ("offset", OpType::Offset2D),
    ("adaptive", OpType::Adaptive2D),
    ("chamfer", OpType::Chamfer2D),
];

/// The kinds that the setting gives to the path kernel. Each other kind
/// runs on the old planner.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlannerSelection {
    kernel: Vec<OpType>,
}

impl PlannerSelection {
    /// The selection for the setting `value` (`None` = not set), and one
    /// diagnostic for each name that is not known. A name is the kind's
    /// type or file name (`pocket`, `offset2d`, `pocket3d`), its panel
    /// label, or a short name (`offset`); case, spaces, `_` and `-` do not
    /// count. `old` names nothing. `new` / `kernel` name the kinds in
    /// [`KERNEL_KINDS`]. An unknown name selects nothing: the old planner
    /// runs, and the diagnostic says so. Never a panic.
    #[must_use]
    pub fn parse(value: Option<&str>) -> (Self, Vec<String>) {
        let mut sel = Self::default();
        let mut diags = Vec::new();
        let Some(raw) = value else { return (sel, diags) };
        for name in raw.split(',') {
            let key = norm(name);
            match key.as_str() {
                "" | "old" => {}
                "new" | "kernel" => KERNEL_KINDS.iter().for_each(|&k| sel.add(k)),
                _ => match kind_named(&key) {
                    Some(kind) => sel.add(kind),
                    None => diags.push(format!(
                        "{PLANNER_ENV}: {:?} is not an operation name: the old planner runs for it",
                        name.trim()
                    )),
                },
            }
        }
        (sel, diags)
    }

    fn add(&mut self, kind: OpType) {
        if !self.kernel.contains(&kind) {
            self.kernel.push(kind);
        }
    }

    /// The engine for `kind`: the path kernel when the setting names it,
    /// else the old planner.
    #[must_use]
    pub fn engine_for(&self, kind: OpType) -> PlannerEngine {
        if self.kernel.contains(&kind) { PlannerEngine::New } else { PlannerEngine::Old }
    }

    /// The named kinds, in the order of the setting.
    #[must_use]
    pub fn kinds(&self) -> &[OpType] {
        &self.kernel
    }
}

/// Lower case, with each character that is not a letter or digit removed.
fn norm(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

/// The kind that the normalised `key` names, if any.
fn kind_named(key: &str) -> Option<OpType> {
    if let Some(&(_, kind)) = ALIASES.iter().find(|(a, _)| *a == key) {
        return Some(kind);
    }
    // The type names first, so that a label never hides a type name.
    let by_type = KindInfo::ALL.iter().find(|k| norm(&format!("{:?}", k.ty)) == key);
    by_type.or_else(|| KindInfo::ALL.iter().find(|k| norm(k.label) == key)).map(|k| k.ty)
}

/// The selection of this process, read from `CAMCRAFT_PLANNER` one time,
/// at the first generation. Each unknown name gives one warning in the
/// log.
///
/// The value is kept in a `OnceLock` for the life of the process (#4407):
/// a change of the variable after the first call has no effect until the
/// process starts again. A test that needs a selection parses it with
/// [`PlannerSelection::parse`] and passes the engine directly; it never
/// sets the variable.
pub fn planner_selection() -> &'static PlannerSelection {
    static SELECTION: OnceLock<PlannerSelection> = OnceLock::new();
    SELECTION.get_or_init(|| {
        let raw = std::env::var_os(PLANNER_ENV).map(|v| v.to_string_lossy().into_owned());
        let (sel, diags) = PlannerSelection::parse(raw.as_deref());
        for d in diags {
            tracing::warn!("{d}");
        }
        for kind in sel.kinds() {
            tracing::info!("{PLANNER_ENV}: the path kernel generates {kind}");
        }
        sel
    })
}

/// The engine of this process for `kind` ([`planner_selection`]).
pub fn planner_engine_for(kind: OpType) -> PlannerEngine {
    planner_selection().engine_for(kind)
}

/// Lets the dispatch run `kind` under `engine`, or refuses it by name.
/// The old engine runs each kind. The path kernel runs only the kinds in
/// [`KERNEL_KINDS`]; any other kind given to it is refused, never passed
/// in silence to the old planner.
pub fn check_engine(kind: OpType, engine: PlannerEngine) -> Result<(), GenError> {
    if engine == PlannerEngine::Old || KERNEL_KINDS.contains(&kind) {
        return Ok(());
    }
    Err(GenError::Invalid(format!(
        "the new path planner does not plan {kind} yet ({PLANNER_ENV} names it) - remove it from {PLANNER_ENV}"
    )))
}
