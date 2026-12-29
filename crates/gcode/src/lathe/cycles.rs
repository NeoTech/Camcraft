//! 2-axis lathe face peck drilling cycle (`G83`).
//! Provenance: clean-room implementation from Fanuc Series 0i-F turning manual (B-64604EN-1/01 §4.3 pp. 93–96, incremental R default under FS16/0i-F) and CamCraft's lathe post contract (`assets/posts/fanuc-lathe.cps`).

use camcraft_cl::cl::MoveKind;
use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::from_display;

use crate::dialect::LatheDialect;
use crate::domain::{check_dwell, check_len};
use crate::types::{DistanceMode, DwellEvent, GcodeError};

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
        if let Some(xv) = b.x {
            let r = self.x_to_radius_mm(line, 'X', xv, unit)?;
            if r.abs() > 1e-6 {
                return Err(GcodeError::InvalidCycle {
                    line,
                    message: format!("G83 face drilling must be on spindle axis X0, got radius {r:.4} mm"),
                });
            }
        }
        let z_init = self.pos.z;
        let z_bottom = match (b.z, b.w) {
            (Some(zv), None) => self.z_to_mm(line, 'Z', zv, unit)?,
            (None, Some(wv)) => z_init + self.z_to_mm(line, 'W', wv, unit)?,
            (Some(_), Some(_)) => {
                return Err(GcodeError::Syntax {
                    line,
                    message: "cannot specify both Z and W on G83".to_string(),
                });
            }
            (None, None) => {
                return Err(GcodeError::InvalidCycle {
                    line,
                    message: "G83 requires a Z or W hole bottom".to_string(),
                });
            }
        };
        let z_retract = match b.r {
            Some(rv) => {
                let r_mm = self.z_to_mm(line, 'R', rv, unit)?;
                match self.dialect {
                    LatheDialect::FanucSystemA => z_init + r_mm,
                    LatheDialect::Tormach => match self.distance {
                        DistanceMode::Absolute => r_mm,
                        DistanceMode::Incremental => z_init + r_mm,
                    },
                }
            }
            None => z_init,
        };
        let peck = match b.q {
            Some((v, ref raw)) => {
                let q = match self.dialect {
                    LatheDialect::FanucSystemA => fanuc_incr_to_mm(line, "G83 Q peck", v, raw, unit)?,
                    LatheDialect::Tormach => check_len(line, "G83 Q peck", from_display(v, unit))?,
                };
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
        if self.pos.x.abs() > 1e-9 || (z_retract - self.pos.z).abs() > 1e-9 {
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
