//! Does the document give each move that the post writes for a section (#10170)? Only then can a law prove
//! that a body is clear of it. The answer is yes only for what somebody read: a milling operation of a
//! kind in the list, with an upright tool on a machine with no rotary, through an unchanged mill post of
//! ours with its own settings, and not after a stop. Everything else is no.
//!
//! Each `match` here names every case, and the options are taken apart field by field: a new kind of
//! operation, of machine, of stop or of post option does not compile before somebody says what it is.
//!
//! Provenance: our own reading of our own posts (`way_in`); no vendor material.

use flecs_ecs::prelude::World;

use super::{ScriptOf, Section, Start, upright};
use crate::machine::Kind;
use crate::operation::{OpParams, OpType};
use crate::part_in_spindle::work_kind;
use crate::schema::{BetweenSetups, PostOptions, WcsRotationOutput};
use crate::{posting, setup_mount, setup_post_options};

/// The path of the section and `Section::beside` are all the moves that the post writes for it, but for a
/// first rapid from an unknown place (`Section::comes_from_nowhere`).
pub(super) fn is_read(world: &World, section: &Section, script: Option<&ScriptOf<'_>>) -> bool {
    let setup = section.op.setup.as_deref();
    stands_known(section.start)
        && section.clearance.is_finite()
        && is_milled(&section.op.params)
        && kind_is_read(work_kind(world, setup))
        && no_rotary(world, setup)
        && options_are_read(&setup_post_options::in_force(world))
        && post_is_read(world, setup, script)
        && section.path.as_ref().is_ok_and(|p| !p.moves.is_empty() && p.moves.iter().all(upright))
}

/// Does the post know where the tool is, or go over the work at the clearance height all the same?
fn stands_known(start: Start) -> bool {
    match start {
        Start::At(_) | Start::Unknown => true,
        // The operator has the machine: nobody says where the axes are, and at which height.
        Start::AfterStop => false,
    }
}

/// Does the machine state no rotary? One that is named and that nobody could read says nothing.
fn no_rotary(world: &World, setup: Option<&str>) -> bool {
    let (path, machine) = setup_mount::machine_of(world, setup);
    (machine.is_some() || path.is_empty()) && !setup_mount::has_rotary(world, setup)
}

/// The machines whose moves between the cuts were read.
fn kind_is_read(kind: Kind) -> bool {
    match kind {
        Kind::Mill => true,
        Kind::MillTurn | Kind::Lathe | Kind::WireEdm | Kind::SinkerEdm | Kind::Plasma | Kind::Waterjet | Kind::Laser => false,
    }
}

/// The operations that cut with an upright tool and that the mill posts write from the path alone.
fn is_milled(params: &OpParams) -> bool {
    use OpType as T;
    match params.kind() {
        // A cross hole turns the part.
        T::Drill => matches!(params, OpParams::Drill { cross, .. } if cross.is_empty()),
        T::Face | T::Contour | T::Pocket | T::Slot | T::Trace | T::Adaptive2D | T::Offset2D | T::Engrave | T::Chamfer2D => true,
        T::Circular | T::Thread | T::Bore | T::Pocket3D | T::Finish3D | T::Deburr => true,
        T::TrochoidalSlot | T::SlotUndercut | T::VCarve => true,
        T::Contour5D | T::Parallel5D | T::Swarf | T::AdvancedSwarf | T::MultiAxisRough | T::Flow5D | T::MultiAxisContour | T::MultiAxisDeburr => false,
        T::RotaryContour | T::RotaryParallel | T::RotaryOffset | T::RotaryFlow | T::RotaryGuided => false,
        T::Facing | T::ProfileRough | T::ProfileFinish | T::GrooveRough | T::GrooveFinish | T::Part | T::Threading => false,
        T::Chamfering | T::TaperTurning | T::MultiPassTurning | T::FormTurning | T::BoringTurning => false,
        T::PlasmaProfile | T::WaterjetProfile | T::LaserProfile | T::CenterPunch => false,
        T::WireContour | T::SinkerBurn | T::SinkerSideBurn => false,
        // The cycle of the control moves the probe.
        T::Probe => false,
    }
}

/// The options that change no move, or whose moves were read.
fn options_are_read(options: &PostOptions) -> bool {
    // These write words with no move, and a control that rounds a corner is in the laws of the steel.
    let PostOptions { threading: _, skip_stops: _, per_op: _, smoothing: _, end_units: _, explain: _, between_setups, wcs_rotation } = options;
    let between = match between_setups {
        // A stop is a start of its own (`Start::AfterStop`), and a file begins at an unknown place.
        BetweenSetups::Pause | BetweenSetups::OptionalStop | BetweenSetups::Continue | BetweenSetups::FilePerSetup => true,
    };
    between
        && match wcs_rotation {
            WcsRotationOutput::Bake => true,
            WcsRotationOutput::Control => false,
        }
}

/// A mill post of ours, as it is shipped, with no setting of its own changed: the test `every_post` holds
/// the reading against the text of each of them.
fn post_is_read(world: &World, setup: Option<&str>, script: Option<&ScriptOf<'_>>) -> bool {
    let post = setup_mount::post_of(world, setup);
    let shipped = match script.and_then(|s| s(setup)) {
        Some(text) => ours(|name| posting::builtin_post_text(name).is_ok_and(|ours| ours == text)),
        None => posting::post_name(&post).is_some_and(|name| ours(|n| n == name)),
    };
    shipped && setup_post_options::script_for_post(world, setup, &post).is_empty()
}

fn ours(is: impl Fn(&str) -> bool) -> bool {
    posting::BUILTINS.iter().any(|(name, _)| posting::post_serves(name, Kind::Mill) && is(name))
}

impl Section {
    /// Does the tool stand upright over the work in each move, also in those between the cuts?
    pub(crate) fn stands_upright(&self, world: &World) -> bool {
        self.over && no_rotary(world, self.op.setup.as_deref()) && self.path.as_ref().is_ok_and(|p| p.moves.iter().all(upright))
    }
}
