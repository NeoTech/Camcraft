//! #6168: a Rotary Offset that cut only above the model, while stock
//! stands in an interior recess, refuses by name. The ladder names the
//! fact (`NO_LEVEL_ON_MODEL`). A sleeve around a constant-radius bar is
//! stock above the skin, not beside it: the levels above clear that
//! sleeve, and the note stays.
//! Provenance: the same refusal words as the 3D Pocket app arm
//! (`open_side::uncut_beside`); no vendor material.

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::machining3d::NO_LEVEL_ON_MODEL;

use super::axis;
use super::tilt::AxisControl;
use super::wrap_exit;

/// The stock (mm) past the part's own radius that counts as standing
/// beside it. The app's wall margin is the same 0.05 mm.
const STOCK_BESIDE_MM: f64 = 0.05;

/// What the world exit needs of the development, plus whether the
/// stock stands outside a run that cut no level beside the model.
pub(super) struct Exit {
    pub ax: axis::Axis,
    pub e1: Point3,
    pub e2: Point3,
    pub rho_ref: f64,
    pub r: f64,
    pub uncut: bool,
}

/// An interior station sits more than [`STOCK_BESIDE_MM`] under
/// `rho_max`. End-cap vertices lie on the station ends, so a plain
/// bar's caps are not a recess.
pub(super) fn recess(
    facets: &[Triangle],
    origin: Point3,
    axis_dir: Point3,
    rho_max: f64,
    v_lo: f64,
    v_hi: f64,
) -> bool {
    let span = v_hi - v_lo;
    if !(span.is_finite() && span > 0.0) {
        return false;
    }
    let inset = (span * 1e-9).max(1e-9);
    let floor = rho_max - STOCK_BESIDE_MM;
    facets.iter().flat_map(|t| [t.a, t.b, t.c]).any(|q| {
        let d = q - origin;
        let v = d.dot(axis_dir);
        if v <= v_lo + inset || v >= v_hi - inset {
            return false;
        }
        let w = Point3::new(
            d.x - axis_dir.x * v,
            d.y - axis_dir.y * v,
            d.z - axis_dir.z * v,
        );
        w.dot(w).sqrt() < floor
    })
}

/// A developed feed went below the part's max radius, so a recess was cut.
fn cut_below(path: &Toolpath, rho_max: f64) -> bool {
    let floor = rho_max - STOCK_BESIDE_MM;
    path.moves
        .iter()
        .any(|m| m.kind != MoveKind::Rapid && (m.from.z < floor || m.to.z < floor))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn pack(
    base: Toolpath,
    ax: axis::Axis,
    e1: Point3,
    e2: Point3,
    rho_ref: f64,
    r: f64,
    rho_stock: f64,
    rho_max: f64,
    recess: bool,
) -> Result<(Toolpath, Exit), GenError> {
    let uncut = recess
        && rho_stock > rho_max + STOCK_BESIDE_MM
        && !cut_below(&base, rho_max)
        && base.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL));
    Ok((
        base,
        Exit {
            ax,
            e1,
            e2,
            rho_ref,
            r,
            uncut,
        },
    ))
}

/// The world exit, then the refusal. The ghost is the wrapped path.
pub(super) fn exit(
    base: &Toolpath,
    d: &Exit,
    c: &AxisControl,
    cap: Option<f64>,
) -> Result<Toolpath, GenError> {
    keep(
        wrap_exit::wrap_exit(base, &d.ax, &d.e1, &d.e2, d.rho_ref, d.r, c, cap)?,
        d.uncut,
    )
}

/// Refuse when `uncut` (the stock stands, and the ladder cut no level
/// beside the model). The note stays on the path when the stock does not.
pub(super) fn keep(path: Toolpath, uncut: bool) -> Result<Toolpath, GenError> {
    if !uncut {
        return Ok(path);
    }
    let note = path
        .notes
        .iter()
        .find(|n| n.starts_with(NO_LEVEL_ON_MODEL))
        .map(String::as_str)
        .unwrap_or(NO_LEVEL_ON_MODEL);
    Err(GenError::Invalid(format!(
        "{note}, so the stock beside the model stays standing - use a smaller tool, or pick the area to clear"
    ))
    .with_ghost(&path))
}
