//! 2-axis lathe face peck drilling cycle (`G83`).
//! Provenance: clean-room implementation from Fanuc Series 0i-F turning manual (B-64604EN-1/01 §4.3 pp. 93–96, incremental R default under FS16/0i-F) and CamCraft's lathe post contract (`assets/posts/fanuc-lathe.cps`).

use camcraft_cl::cl::MoveKind;
use camcraft_geometry::geometry::Point3;

use crate::dialect::LatheDialect;
use crate::domain::check_dwell;
use crate::types::{DwellEvent, GcodeError};

use super::interp::LatheInterp;
use super::thread::fanuc_incr_to_mm;
use super::{LatheBlock, MAX_CYCLE_PASSES};

impl LatheInterp<'_> {
    /// Fanuc `G83 [X0] Z(depth) [R(inc)] [Q(peck)] [P(dwell)] [F(feed)]` face peck drilling.
    /// Per Fanuc B-64604EN-1/01 §4.3 p. 93 (default FS16 / 0i-F `FCV=0`, `RCF=0`), `R` is an
    /// incremental offset from the initial Z level; when omitted, drilling starts from current Z.
    pub(super) fn exec_g83(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        let unit = self.require_unit(line)?;
        if self.dialect != LatheDialect::FanucSystemA {
            return Err(GcodeError::UnsupportedCode {
                line, code: "G83".into(),
                reason: "Tormach lathe drilling requires expanded G0/G1 moves along X0".into(),
            });
        }
        // The Fanuc post seats the tool before the cycle. Do not silently
        // replace an off-axis start or an incremental U by a diagonal to X0.
        let target = self.target_point(b, unit)?;
        if self.pos.x != 0.0 || target.x != 0.0 {
            return Err(GcodeError::InvalidCycle {
                line, message: "G83 face drilling must start and remain on the spindle axis X0".into(),
            });
        }
        if b.z.is_none() && b.w.is_none() {
            return Err(GcodeError::InvalidCycle { line, message: "G83 requires a Z or W hole bottom".into() });
        }
        let z_bottom = target.z;
        let z_init = self.pos.z;
        let z_retract = match b.r {
            Some(rv) => z_init + self.z_to_mm(line, 'R', rv, unit)?,
            None => z_init,
        };
        let peck = match b.q {
            Some((v, ref raw)) => {
                let q = fanuc_incr_to_mm(line, "G83 Q peck", v, raw, unit)?;
                if q <= 0.0 {
                    return Err(GcodeError::OutOfRange {
                        line,
                        message: format!("G83 Q peck ({q}) must be > 0"),
                    });
                }
                Some(q)
            }
            None => None,
        };
        let dwell_s = match b.p {
            Some((v, ref raw)) => {
                let s = self.options.dialect.cycle_dwell_unit.to_seconds(v, raw.contains('.'));
                Some(check_dwell(line, s)?)
            }
            None => None,
        };
        let feed = self.resolve_feed(line, self.pos, Point3::new(0.0, 0.0, z_bottom), "G83")?;
        if (z_retract - self.pos.z).abs() > 1e-9 {
            self.emit_move(line, MoveKind::Rapid, Point3::new(0.0, 0.0, z_retract), None)?;
        }
        let span = z_retract - z_bottom;
        if span <= 0.0 {
            return Err(GcodeError::InvalidCycle {
                line,
                message: "G83 hole bottom Z must be below retract level".to_string(),
            });
        }
        match peck {
            Some(q) => {
                let count_f = (span / q - 1e-9).ceil();
                if !(count_f.is_finite() && count_f >= 1.0 && count_f <= MAX_CYCLE_PASSES as f64) {
                    return Err(GcodeError::OutOfRange {
                        line,
                        message: format!("G83 exceeded {MAX_CYCLE_PASSES} pecks"),
                    });
                }
                let pecks = count_f as usize;
                self.charge_budget(line, pecks.saturating_mul(3) + 2)?;
                let mut prev_z = z_retract;
                for k in 1..=pecks {
                    let next_z = (z_retract - (k as f64) * q).max(z_bottom);
                    if k > 1 {
                        let approach = (prev_z + 0.5).min(z_retract);
                        self.emit_move(line, MoveKind::Rapid, Point3::new(0.0, 0.0, approach), None)?;
                    }
                    self.emit_move(line, MoveKind::Feed, Point3::new(0.0, 0.0, next_z), Some(feed))?;
                    if k == pecks
                        && let Some(seconds) = dwell_s
                    {
                        let after_move = self.current.move_lines.len().checked_sub(1);
                        self.dwells.push(DwellEvent {
                            line,
                            seconds,
                            section: self.current.index,
                            after_move,
                        });
                    }
                    self.emit_move(line, MoveKind::Rapid, Point3::new(0.0, 0.0, z_retract), None)?;
                    prev_z = next_z;
                }
            }
            None => {
                self.emit_move(line, MoveKind::Feed, Point3::new(0.0, 0.0, z_bottom), Some(feed))?;
                if let Some(seconds) = dwell_s {
                    let after_move = self.current.move_lines.len().checked_sub(1);
                    self.dwells.push(DwellEvent {
                        line,
                        seconds,
                        section: self.current.index,
                        after_move,
                    });
                }
                self.emit_move(line, MoveKind::Rapid, Point3::new(0.0, 0.0, z_retract), None)?;
            }
        }
        if (z_init - self.pos.z).abs() > 1e-9 {
            self.emit_move(line, MoveKind::Rapid, Point3::new(0.0, 0.0, z_init), None)?;
        }
        Ok(())
    }
}
