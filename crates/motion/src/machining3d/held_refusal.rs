//! What the steep ramp chord refused, or posted with no dive, does not post
//! with a dive because of the 3 degree ramp (#10184, review of #10221,
//! #10393).
//!
//! Before #10184 a Ramp with no angle went down on one steep chord, and in
//! some jobs that chord was refused at another place, or posted without a
//! plunge into stock. The ramp at the default angle gets in there. So a path
//! with a plunge into un-cleared stock (not merely a `CORE_DIVE` note, which
//! can be harmless) is planned once more with that chord - with Offset shells
//! on as well (#10393). Where that run is refused, or holds no plunge at the
//! same place and at least as deep, the operation is refused by name. A path
//! with no such plunge is never asked.
//!
//! The law is a mark of the thread: the ladder plans on its caller's thread,
//! no part of it runs on the pool (`crate::parallel`), and [`held`] is never
//! inside another one.
//!
//! Provenance: this crate's own entry laws (`descent`, `reentry`); no
//! vendor material.

use std::cell::Cell;

use super::descent::Ask;
use super::descent_ramp::LOOK_FIRST;
use super::level_ctx::LevelCtx;
use super::params::{Entry3D, Pocket3DParams};

use crate::approach::CENTER_CUT_REFUSAL;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::machining2d::GenError;

/// Height slack (mm): stock on a plane does not stand over it.
const Z_EPS: f64 = 1e-6;
/// Tolerance (mm) for matching two runs' plunge XY position.
const PLACE_TOL: f64 = 1e-3;
/// Tolerance (mm) for matching two runs' plunge end Z and depth.
const DEPTH_TOL: f64 = 1e-3;

thread_local! {
    /// Does this thread plan with the one steep chord? Only inside [`held`].
    static CHORD: Cell<bool> = const { Cell::new(false) };
}

/// The chord's law for this thread while it lives.
struct ChordLaw;

impl ChordLaw {
    fn on() -> Self {
        CHORD.set(true);
        ChordLaw
    }
}

impl Drop for ChordLaw {
    fn drop(&mut self) {
        CHORD.set(false);
    }
}

/// Is this the run that only asks what the steep chord did?
pub(super) fn chord_law() -> bool {
    CHORD.get()
}

/// Does `a` go down on that chord: a Ramp with no angle of its own, in the
/// run that asks?
pub(super) fn steep_chord(lvl: &LevelCtx, a: &Ask) -> bool {
    chord_law() && a.arm == Entry3D::Ramp && !a.transition && !lvl.p.links.approach.ramp_zigs()
}

/// A straight plunge that enters below `top` without its full tool disc
/// proved clear by earlier cutting moves in the same toolpath.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StockPlunge {
    x: f64,
    y: f64,
    z_to: f64,
    depth: f64,
}

/// Plunges in `t` that drop below `top` with uncut stock possible under
/// the full tool disc.
fn stock_plunges(t: &Toolpath, top: f64, tool_r: f64) -> Vec<StockPlunge> {
    t.moves
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            if m.kind != MoveKind::Plunge || m.to.z >= m.from.z - Z_EPS || m.to.z >= top - Z_EPS {
                return None;
            }
            let xy = Point2::new(m.to.x, m.to.y);
            if crate::plunge_law::disc_cleared(&t.moves[..i], xy, m.to.z, tool_r) {
                return None;
            }
            let depth = m.from.z.min(top) - m.to.z;
            Some(StockPlunge { x: m.to.x, y: m.to.y, z_to: m.to.z, depth })
        })
        .collect()
}

/// Whether `got` has any stock plunge not matched at the same place and at
/// least as deep in `old`.
fn has_new_stock_plunge(got: &[StockPlunge], old: &[StockPlunge]) -> bool {
    got.iter().any(|g| {
        !old.iter().any(|o| {
            (g.x - o.x).hypot(g.y - o.y) <= PLACE_TOL
                && (g.z_to - o.z_to).abs() <= DEPTH_TOL
                && g.depth <= o.depth + DEPTH_TOL
        })
    })
}

/// The result of `run`, or a refusal where it introduces a plunge taking
/// stock (place and depth) that the steep chord was refused for or posted
/// without. Runs with Offset shells on as well (#10393).
pub(super) fn held<T>(
    p: &Pocket3DParams,
    shell: bool,
    run: impl Fn() -> Result<T, GenError>,
    path: impl Fn(&T) -> &Toolpath,
) -> Result<T, GenError> {
    let got = run()?;
    let ap = &p.links.approach;
    let asked = !ap.center_cutting && p.entry == Entry3D::Ramp && !ap.ramp_zigs();
    if !asked {
        return Ok(got);
    }
    let top = p.material_top();
    let tool_r = p.tool_diameter * 0.5;
    let got_plunges = stock_plunges(path(&got), top, tool_r);
    if got_plunges.is_empty() {
        return Ok(got);
    }
    let before = {
        let _law = ChordLaw::on();
        run()
    };
    match before {
        Ok(old) if !has_new_stock_plunge(&got_plunges, &stock_plunges(path(&old), top, tool_r)) => Ok(got),
        Err(GenError::Cancelled) => Err(GenError::Cancelled),
        _ => {
            let way = if shell {
                "pick a centre-cutting tool or turn Offset shells off"
            } else {
                "pick a centre-cutting tool"
            };
            Err(GenError::Invalid(format!(
                "{CENTER_CUT_REFUSAL} - a pass start inside the level has no room for a helix or ramp, and a plunge there \
                 takes stock beside its cleared core; {way}. {LOOK_FIRST}"
            ))
            .with_ghost(path(&got)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::Move;
    use crate::geometry::Point3;
    use crate::links::Links;
    use crate::machining2d::PocketStrategy;
    use std::cell::Cell;

    fn test_params() -> Pocket3DParams {
        let mut links = Links::ROUGH3D;
        links.approach.center_cutting = false;
        links.approach.ramp_angle = 0.0;
        Pocket3DParams {
            pass_start: Default::default(),
            tool_diameter: 8.0,
            stepover: 2.5,
            stock_to_leave: 0.0,
            clearance_z: 20.0,
            top_z: 0.0,
            bottom_z: -10.0,
            stepdown: 3.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            strategy: PocketStrategy::Zigzag,
            retract_z: None,
            entry: Entry3D::Ramp,
            helix_radius: 2.0,
            optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
            links,
        }
    }

    fn plunge_path(x: f64, y: f64, z_from: f64, z_to: f64, note: Option<&str>) -> Toolpath {
        let mut notes = Vec::new();
        if let Some(n) = note {
            notes.push(n.to_string());
        }
        Toolpath {
            moves: vec![Move::new(MoveKind::Plunge, Point3::new(x, y, z_from), Point3::new(x, y, z_to), Some(200.0))],
            notes,
            ..Toolpath::default()
        }
    }

    /// #10393 gap 1: a harmless CORE_DIVE note on the old run must not let a
    /// new deep plunge pass on the current run.
    #[test]
    fn harmless_note_on_baseline_does_not_allow_new_deep_plunge() {
        let p = test_params();
        let note = "entry: a pass start inside the level has no room for a helix or ramp - the tool is not centre-cutting, plunged over its cleared core";
        let calls = Cell::new(0usize);
        let run = || {
            let n = calls.get();
            calls.set(n + 1);
            if n == 0 {
                Ok(plunge_path(0.0, 0.0, 0.0, -2.5, Some(note)))
            } else {
                // Baseline carries the note, but only plunges harmlessly in air above top.
                Ok(plunge_path(0.0, 0.0, 2.0, 0.5, Some(note)))
            }
        };
        let err = held(&p, false, run, |t| t).expect_err("new plunge must be refused");
        assert!(format!("{err:?}").contains(CENTER_CUT_REFUSAL), "{err:?}");
        assert!(err.ghost().is_some());
    }

    /// #10393 gap 1: a shallower plunge or a plunge at a different place on
    /// the baseline run must not allow a deeper or relocated plunge.
    #[test]
    fn shallower_or_relocated_baseline_plunge_is_refused() {
        let p = test_params();
        for (ox, oy, oz_to) in [(0.0, 0.0, -1.0), (5.0, 0.0, -2.5)] {
            let calls = Cell::new(0usize);
            let run = || {
                let n = calls.get();
                calls.set(n + 1);
                if n == 0 {
                    Ok(plunge_path(0.0, 0.0, 0.0, -2.5, None))
                } else {
                    Ok(plunge_path(ox, oy, 0.0, oz_to, None))
                }
            };
            let err = held(&p, false, run, |t| t).expect_err("different or deeper plunge must be refused");
            assert!(format!("{err:?}").contains(CENTER_CUT_REFUSAL), "{err:?}");
        }
    }

    /// #10393 gap 1: matching place and depth on both runs stays allowed.
    #[test]
    fn matching_baseline_plunge_stays_allowed() {
        let p = test_params();
        let run = || Ok(plunge_path(1.0, -2.0, 0.0, -2.5, None));
        assert!(held(&p, false, run, |t| t).is_ok());
    }

    /// #10393 gap 2: with Offset shells on, held must still check and name
    /// "turn Offset shells off" in the refusal.
    #[test]
    fn shell_on_is_checked_and_names_way_out() {
        let p = test_params();
        let calls = Cell::new(0usize);
        let run = || {
            let n = calls.get();
            calls.set(n + 1);
            if n == 0 {
                Ok(plunge_path(0.0, 0.0, 0.0, -3.0, None))
            } else {
                Err(GenError::Invalid("old chord refused".into()))
            }
        };
        let err = held(&p, true, run, |t| t).expect_err("shell plunge must be refused");
        let msg = format!("{err:?}");
        assert!(msg.contains(CENTER_CUT_REFUSAL), "{msg}");
        assert!(msg.contains("turn Offset shells off"), "{msg}");
    }
}
