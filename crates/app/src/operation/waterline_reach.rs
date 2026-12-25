//! The widest stepover of a tool (#8136 and #8445 rings, #8407 rows), for the
//! kinds that space passes by the stepover: 3D Pocket, Rotary Offset and
//! Multi-Axis Rough.
//!
//! A point in the middle of the last ring can stand a whole stepover from
//! it. A tool with a flat at its tip (`Tool::face_width`) cuts that point to
//! the floor up to half the flat. A ball has no flat: at `s` from its centre
//! line it leaves `r - sqrt(r^2 - s^2)`, so its stepover is held to the one
//! that leaves a ridge of [`BALL_RIDGE`] of its tip diameter. A bull-nose
//! takes the larger of half its flat and that ball limit, so the rule is
//! continuous across corner radii up to a full ball: a small corner radius
//! still leaves zero ridge at half the flat, and a large corner radius never
//! drops below the step that keeps its ridge under the ball's allowed ridge
//! (since for fixed tip diameter `r = f + cr`, the ridge at any step `s`
//! shrinks as the flat `f` grows). Rotary Offset and Multi-Axis Rough take a
//! ball only, so a ball cannot be refused outright.
//! A point between two rows (Zigzag, Auto) stands at most half a stepover
//! from the nearer one, so rows take two times the stepover of rings. Auto
//! lays rows in these kinds on each outline (`machining3d::hsm`).
//! Provenance: plane geometry of a disc and a sphere; our own limit.

use super::{GenError, OpParams};
use crate::machining2d::PocketStrategy;
use crate::tools::Tool;

/// The highest ridge a ball may leave between passes, as a part of its
/// diameter. A tenth gives a stepover of 0.3 diameters for rings.
const BALL_RIDGE: f64 = 0.1;

/// Under this width (mm) a tip has no flat to clear a floor with.
const NO_FLAT: f64 = 1e-3;

const TOL: f64 = 1e-9;

/// Effective tip diameter (mm) for the ball-ridge bound: matches `diameter`
/// for solid end mills, and stays at the tip's swept width for indexable
/// mills with a lead angle below 90 degrees.
fn tip_diameter(tool: &Tool) -> f64 {
    tool.diameter.min(tool.face_width() + 2.0 * tool.tip_corner_r().max(0.0))
}

/// The widest stepover at which the rings of `tool` stay inside the ridge
/// bound, mm. Continuous from a square end mill through a bull-nose to a ball.
fn limit(tool: &Tool) -> f64 {
    let flat = tool.face_width();
    let at_tip = tip_diameter(tool);
    let (r, ridge) = (at_tip * 0.5, at_tip * BALL_RIDGE);
    let ball = (r * r - (r - ridge) * (r - ridge)).max(0.0).sqrt();
    (flat * 0.5).max(ball)
}

/// The strategy and the stepover of a kind that spaces passes by it.
fn spaced(params: &OpParams) -> Option<(PocketStrategy, f64)> {
    match params {
        OpParams::Pocket3D { strategy, stepover, .. }
        | OpParams::RotaryOffset { strategy, stepover, .. }
        | OpParams::MultiAxisRough { strategy, stepover, .. } => Some((*strategy, *stepover)),
        _ => None,
    }
}

/// The widest stepover of `how` with `tool`; `None` where the passes step
/// by the load.
fn most(tool: &Tool, how: PocketStrategy) -> Option<f64> {
    match how {
        PocketStrategy::Waterline => Some(limit(tool)),
        PocketStrategy::Zigzag | PocketStrategy::Auto => Some(limit(tool) * 2.0),
        PocketStrategy::Adaptive | PocketStrategy::OffsetRings => None,
    }
}

/// Whether the Waterline stepover of `params` is over the limit of `tool`.
pub(super) fn rings_too_wide(tool: &Tool, params: &OpParams) -> bool {
    spaced(params).is_some_and(|(how, step)| how == PocketStrategy::Waterline && step > limit(tool) + TOL)
}

/// Whether #8407 refuses `params` with `tool`: rows wider than the tip
/// clears. A tool that is flat over its whole diameter has the same limit as
/// before.
pub(super) fn rows_too_wide(tool: &Tool, params: &OpParams) -> bool {
    let shaped = tool.face_width() < tool.diameter - TOL;
    shaped
        && spaced(params)
            .is_some_and(|(how, step)| matches!(how, PocketStrategy::Zigzag | PocketStrategy::Auto) && step > limit(tool) * 2.0 + TOL)
}

/// Refuses by name a stepover that leaves posts or ridges between the
/// passes. Rows of a tool that is flat over its whole diameter are held to
/// the diameter by the planner (`Pocket3DParams::validate`).
pub(super) fn check(tool: &Tool, params: &OpParams) -> Result<(), GenError> {
    let Some((how, step)) = spaced(params) else { return Ok(()) };
    let Some(most) = most(tool, how) else { return Ok(()) };
    let (d, flat, rings) = (tool.diameter, tool.face_width(), how == PocketStrategy::Waterline);
    if step <= most + TOL || (!rings && flat >= d - TOL) {
        return Ok(());
    }
    let name = match how {
        PocketStrategy::Waterline => "Waterline",
        PocketStrategy::Zigzag => "Zigzag",
        _ => "Auto",
    };
    let ridge = tip_diameter(tool) * BALL_RIDGE;
    let why = if flat >= d - TOL {
        "half the tool diameter".to_owned()
    } else if flat * 0.5 >= limit(tool) - TOL {
        let part = if rings { "half the" } else { "the" };
        format!("{part} {flat:.3} mm flat at the tip of the {d:.3} mm tool")
    } else if flat < NO_FLAT {
        format!("the {d:.3} mm tool has no flat at its tip, and a wider step leaves ridges over {ridge:.3} mm")
    } else {
        format!("the {flat:.3} mm flat at the tip of the {d:.3} mm tool is narrow, so the limit matches a ball holding ridges under {ridge:.3} mm")
    };
    // Rounded down, so the value in the text is always accepted.
    let most = (most * 1e3 + 1e-6).floor() * 1e-3;
    Err(GenError::Invalid(format!(
        "stepover {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for the {name} strategy: {why})"
    )))
}
