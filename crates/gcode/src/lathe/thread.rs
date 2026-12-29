//! 2-axis lathe threading passes (`G32`, `G33`, Fanuc two-block `G76`, LinuxCNC/Tormach one-block `G76`).
//! Provenance: clean-room implementation from Fanuc Series 0i-F turning manual (B-64604EN-1/01 §4.2), LinuxCNC `G33`/`G76` reference, and CamCraft's lathe post contracts (`assets/posts/fanuc-lathe.cps`, `assets/posts/tormach-lathe.cps`).

use camcraft_cl::cl::MoveKind;
use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::{Unit, from_display};

use crate::dialect::LatheDialect;
use crate::domain::{check_feed, check_len};
use crate::types::GcodeError;

use super::interp::LatheInterp;
use super::{LatheBlock, MAX_CYCLE_PASSES};

/// Held parameters from Fanuc two-block `G76` block 1 (`G76 P(m)(r)(a) Q(dmin) R(d)`).
#[derive(Clone, Copy, Debug)]
pub(super) struct G76First {
    pub(super) line: usize,
    pub(super) finish_passes: usize,
    pub(super) infeed_slope: f64,
    pub(super) dmin_mm: f64,
    pub(super) finish_allow_mm: f64,
}

/// Convert a Fanuc no-point least-increment word (microns under G21, 0.0001 in under G20) to mm.
pub(super) fn fanuc_incr_to_mm(line: usize, name: &str, val: f64, raw: &str, unit: Unit) -> Result<f64, GcodeError> {
    if !val.is_finite() {
        return Err(GcodeError::OutOfRange {
            line,
            message: format!("{name} must be finite"),
        });
    }
    let mm = if raw.contains('.') {
        from_display(val, unit)
    } else {
        match unit {
            Unit::Millimeters => val * 0.001,
            Unit::Inches => val * 0.0001 * 25.4,
        }
    };
    check_len(line, name, mm)
}

impl LatheInterp<'_> {
    /// The Fanuc post uses axial lead through 45 degrees (0i-TD,
    /// constant lead threading §3.2). CL stores speed along the path.
    fn fanuc_thread_feed(&mut self, line: usize, to: Point3, pitch: f64, code: &str) -> Result<f64, GcodeError> {
        let dz = (to.z - self.pos.z).abs();
        let dr = (to.x - self.pos.x).abs();
        if dz == 0.0 || dr > dz {
            return Err(GcodeError::InvalidCycle { line, message: format!("{code} needs an axial thread or a taper up to 45 degrees") });
        }
        let rpm = self.effective_rpm(line, self.pos, to, code)?;
        let feed = check_feed(line, pitch * rpm * (dr / dz).hypot(1.0))?;
        self.feed_mm_min = Some(feed);
        Ok(feed)
    }

    /// Fanuc `G32 [X/U] [Z/W] F(lead)` synchronized axial or tapered thread pass.
    pub(super) fn exec_g32(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        let unit = self.require_unit(line)?;
        if let Some(f) = b.f {
            if !f.is_finite() || f <= 0.0 {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("G32 lead F ({f}) must be finite and positive"),
                });
            }
            self.feed_raw = Some(f);
        }
        let lead_raw = self.feed_raw.ok_or_else(|| GcodeError::InvalidModal {
            line,
            message: "G32 threading requires a positive F lead".to_string(),
        })?;
        let to = self.target_point(b, unit)?;
        let feed = self.fanuc_thread_feed(line, to, from_display(lead_raw, unit), "G32")?;
        self.emit_move(line, MoveKind::Feed, to, Some(feed))
    }

    /// Tormach / LinuxCNC `G33 [X/U] [Z/W] K(lead)` synchronized thread pass.
    pub(super) fn exec_g33(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        let unit = self.require_unit(line)?;
        let k_raw = b.k.ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "G33 threading requires K distance per revolution (lead)".to_string(),
        })?;
        if !k_raw.is_finite() || k_raw <= 0.0 {
            return Err(GcodeError::OutOfRange {
                line,
                message: format!("G33 lead K ({k_raw}) must be finite and positive"),
            });
        }
        let to = self.target_point(b, unit)?;
        let rpm = self.effective_rpm(line, self.pos, to, "G33 threading")?;
        let feed = check_feed(line, from_display(k_raw, unit) * rpm)?;
        self.feed_mm_min = Some(feed);
        self.emit_move(line, MoveKind::Feed, to, Some(feed))
    }

    /// Dispatch `G76` to Fanuc two-block or Tormach/LinuxCNC one-block threading expansion.
    pub(super) fn exec_g76(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        match self.dialect {
            LatheDialect::FanucSystemA => self.exec_g76_fanuc(b),
            LatheDialect::Tormach => self.exec_g76_tormach(b),
        }
    }

    fn exec_g76_fanuc(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        let unit = self.require_unit(line)?;
        // Block 1 has P(m)(r)(a) Q(dmin) R(d) and no X/U/Z/W/F words.
        if !b.has_axis_words() && b.f.is_none() {
            if self.pending_g76.is_some() {
                return Err(GcodeError::InvalidCycle {
                    line,
                    message: "second G76 first-block before completing previous G76".to_string(),
                });
            }
            let (_, ref p_raw) = b.p.clone().ok_or_else(|| GcodeError::InvalidCycle {
                line,
                message: "G76 block 1 requires 6-digit P(m)(r)(a) word".to_string(),
            })?;
            let p_digits = p_raw.strip_prefix(['P', 'p']).unwrap_or(p_raw);
            if p_digits.len() != 6 || !p_digits.chars().all(|c| c.is_ascii_digit()) {
                return Err(GcodeError::InvalidCycle {
                    line,
                    message: format!("G76 block 1 {p_raw} must be 6 digits P(mm)(rr)(aa)"),
                });
            }
            let finish_passes = p_digits[0..2].parse::<usize>().map_err(|_| GcodeError::InvalidCycle {
                line,
                message: format!("invalid G76 finishing pass count in {p_raw}"),
            })?;
            // GSK988TA §2.20.4, figures 2-63 and 2-64. The middle
            // digits request a run-out in tenths of the lead. The last
            // pair is the included angle of the infeed.
            if finish_passes == 0 || &p_digits[2..4] != "00" {
                return Err(GcodeError::InvalidCycle {
                    line, message: format!("G76 {p_raw} needs at least one finish pass and zero run-out"),
                });
            }
            let angle = p_digits[4..6].parse::<u8>().map_err(|_| GcodeError::InvalidCycle {
                line, message: format!("invalid G76 angle in {p_raw}"),
            })?;
            if !matches!(angle, 0 | 29 | 30 | 55 | 60 | 80) {
                return Err(GcodeError::InvalidCycle { line, message: format!("unsupported G76 angle in {p_raw}") });
            }
            let infeed_slope = (f64::from(angle) * 0.5).to_radians().tan();
            let dmin_mm = match b.q {
                Some((v, ref raw)) => {
                    if v < 0.0 {
                        return Err(GcodeError::OutOfRange {
                            line,
                            message: "G76 block 1 Q minimum cut depth must be >= 0".to_string(),
                        });
                    }
                    fanuc_incr_to_mm(line, "G76 Q", v, raw, unit)?
                }
                None => 0.0,
            };
            let finish_allow_mm = match b.r {
                Some(r) => {
                    if !r.is_finite() || r < 0.0 {
                        return Err(GcodeError::OutOfRange {
                            line,
                            message: "G76 block 1 R finish allowance must be >= 0".to_string(),
                        });
                    }
                    check_len(line, "G76 R", from_display(r, unit))?
                }
                None => 0.0,
            };
            self.pending_g76 = Some(G76First { line, finish_passes, infeed_slope, dmin_mm, finish_allow_mm });
            return Ok(());
        }

        let first = self.pending_g76.take().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "G76 block 2 requires preceding G76 P Q R block 1".to_string(),
        })?;
        if (b.x.is_none() && b.u.is_none()) || (b.z.is_none() && b.w.is_none()) {
            return Err(GcodeError::InvalidCycle { line, message: "G76 block 2 requires X or U and Z or W".into() });
        }
        let target = self.target_point(b, unit)?;
        let (p_val, ref p_raw) = b.p.clone().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "G76 block 2 requires P thread height".to_string(),
        })?;
        let (q_val, ref q_raw) = b.q.clone().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "G76 block 2 requires Q first-pass depth".to_string(),
        })?;
        let f_raw = b.f.ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "G76 block 2 requires F thread lead".to_string(),
        })?;
        if !f_raw.is_finite() || f_raw <= 0.0 {
            return Err(GcodeError::OutOfRange {
                line,
                message: format!("G76 lead F ({f_raw}) must be finite and positive"),
            });
        }
        let k_mm = fanuc_incr_to_mm(line, "G76 P thread height", p_val, p_raw, unit)?;
        let dd_mm = fanuc_incr_to_mm(line, "G76 Q first depth", q_val, q_raw, unit)?;
        if k_mm <= 0.0 || dd_mm <= 0.0 {
            return Err(GcodeError::OutOfRange {
                line,
                message: "G76 P thread height and Q first depth must be > 0".to_string(),
            });
        }
        if first.finish_allow_mm >= k_mm {
            return Err(GcodeError::InvalidCycle {
                line,
                message: "G76 finish allowance R must be smaller than thread height P".to_string(),
            });
        }
        let taper_i = match b.r {
            Some(r) => check_len(line, "G76 R taper", from_display(r, unit))?,
            None => 0.0,
        };
        let start = self.pos;
        let dz = target.z - start.z;
        if taper_i != 0.0 && first.infeed_slope != 0.0 {
            return Err(GcodeError::InvalidCycle { line, message: "G76 taper R with angled infeed is not supported".into() });
        }
        if dz.abs() <= k_mm * first.infeed_slope || start.x == target.x {
            return Err(GcodeError::InvalidCycle { line, message: "G76 needs radial clearance and Z travel beyond the infeed".into() });
        }
        // External thread when start radius > target root radius; internal otherwise.
        let sign = if start.x >= target.x { -1.0 } else { 1.0 };
        let r_crest_end = target.x - sign * k_mm;
        let rough_cap = (k_mm - first.finish_allow_mm).max(0.0);
        let mut depths = Vec::new();
        let mut prev = 0.0_f64;
        for n in 1..=MAX_CYCLE_PASSES {
            let next = (dd_mm * (n as f64).sqrt()).max(prev + first.dmin_mm).min(rough_cap);
            depths.push(next);
            if next >= rough_cap - 1e-9 {
                break;
            }
            if n == MAX_CYCLE_PASSES {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("G76 exceeded {MAX_CYCLE_PASSES} roughing passes"),
                });
            }
            prev = next;
        }
        for _ in 0..first.finish_passes {
            depths.push(k_mm);
        }
        self.charge_budget(line, depths.len().saturating_mul(4))?;
        for d in depths {
            let r_end = r_crest_end + sign * d;
            let r_start_cut = r_end + taper_i;
            let z_cut = start.z + dz.signum() * d * first.infeed_slope;
            self.emit_move(line, MoveKind::Rapid, Point3::new(r_start_cut, 0.0, z_cut), None)?;
            let to = Point3::new(r_end, 0.0, target.z);
            let feed = self.fanuc_thread_feed(line, to, from_display(f_raw, unit), "G76")?;
            self.emit_move(line, MoveKind::Feed, to, Some(feed))?;
            self.emit_move(line, MoveKind::Rapid, Point3::new(start.x, 0.0, target.z), None)?;
            self.emit_move(line, MoveKind::Rapid, start, None)?;
        }
        Ok(())
    }

    fn exec_g76_tormach(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        let unit = self.require_unit(line)?;
        // PathPilot 15L, Threading Cycle. Q moves the individual passes
        // along the drive line. A radial infeed cannot stand in for it.
        if b.q.as_ref().is_some_and(|(q, _)| *q != 0.0) {
            return Err(GcodeError::InvalidCycle {
                line,
                message: "Tormach G76 compound infeed Q is not supported (radial Q0 only)".into(),
            });
        }
        if b.x.is_some() || b.u.is_some() || b.w.is_some() || b.f.is_some() {
            return Err(GcodeError::InvalidCycle {
                line,
                message: "Tormach G76 uses the initial X drive line, Z end and P pitch. X, U, W and F are not supported".into(),
            });
        }
        let (p_val, _) = b.p.clone().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "Tormach G76 requires P thread pitch".to_string(),
        })?;
        b.z.ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "Tormach G76 requires Z end position".to_string(),
        })?;
        let i_raw = b.i.ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "Tormach G76 requires I peak offset from drive line".to_string(),
        })?;
        let j_raw = b.j.ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "Tormach G76 requires J initial cut depth".to_string(),
        })?;
        let k_raw = b.k.ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "Tormach G76 requires K full thread depth".to_string(),
        })?;
        if !p_val.is_finite() || p_val <= 0.0 {
            return Err(GcodeError::OutOfRange {
                line,
                message: format!("Tormach G76 pitch P ({p_val}) must be finite and positive"),
            });
        }
        let i_rad = self.x_to_radius_mm(line, 'I', i_raw, unit)?;
        let j_rad = self.x_to_radius_mm(line, 'J', j_raw, unit)?;
        let k_rad = self.x_to_radius_mm(line, 'K', k_raw, unit)?;
        if i_rad == 0.0 {
            return Err(GcodeError::InvalidCycle {
                line,
                message: "Tormach G76 I peak offset must be non-zero".to_string(),
            });
        }
        if j_rad <= 0.0 || k_rad <= 0.0 {
            return Err(GcodeError::OutOfRange {
                line,
                message: "Tormach G76 J and K depths must be > 0".to_string(),
            });
        }
        let r_deg = b.r.unwrap_or(1.0);
        if !r_deg.is_finite() || r_deg < 1.0 {
            return Err(GcodeError::OutOfRange {
                line,
                message: format!("Tormach G76 R depth degression ({r_deg}) must be >= 1.0"),
            });
        }
        let spring = match b.h {
            Some(h) => {
                if !h.is_finite() || h < 0.0 || (h - h.round()).abs() > 1e-6 || h > MAX_CYCLE_PASSES as f64 {
                    return Err(GcodeError::OutOfRange {
                        line,
                        message: format!("Tormach G76 H spring passes ({h}) must be a non-negative integer"),
                    });
                }
                h.round() as usize
            }
            None => 0,
        };
        let z_end = self.target_point(b, unit)?.z;
        let start = self.pos;
        if z_end == start.z {
            return Err(GcodeError::InvalidCycle { line, message: "Tormach G76 needs a nonzero Z travel".into() });
        }
        let r_peak = start.x + i_rad;
        let sign = if i_rad < 0.0 { -1.0 } else { 1.0 };
        let mut depths = Vec::new();
        for n in 1..=MAX_CYCLE_PASSES {
            let d = (j_rad * (n as f64).powf(1.0 / r_deg)).min(k_rad);
            depths.push(d);
            if d >= k_rad - 1e-9 {
                break;
            }
            if n == MAX_CYCLE_PASSES {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("Tormach G76 exceeded {MAX_CYCLE_PASSES} passes"),
                });
            }
        }
        for _ in 0..spring {
            depths.push(k_rad);
        }
        // Return to the start only BETWEEN passes. The final position
        // is the end of the drive line (initial X, programmed Z).
        self.charge_budget(line, depths.len().saturating_mul(4).saturating_sub(1))?;
        for (pass, d) in depths.into_iter().enumerate() {
            if pass != 0 {
                self.emit_move(line, MoveKind::Rapid, start, None)?;
            }
            let r_cut = r_peak + sign * d;
            self.emit_move(line, MoveKind::Rapid, Point3::new(r_cut, 0.0, start.z), None)?;
            let to = Point3::new(r_cut, 0.0, z_end);
            let rpm = self.effective_rpm(line, self.pos, to, "Tormach G76")?;
            let feed = check_feed(line, from_display(p_val, unit) * rpm)?;
            self.feed_mm_min = Some(feed);
            self.emit_move(line, MoveKind::Feed, to, Some(feed))?;
            self.emit_move(line, MoveKind::Rapid, Point3::new(start.x, 0.0, z_end), None)?;
        }
        Ok(())
    }
}
