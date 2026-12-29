//! Fanuc 2-axis lathe contour roughing (`G71`/`G72`) and finishing (`G70`) cycle expanders.
//! Provenance: clean-room implementation from Fanuc Series 0i-F turning manual (B-64604EN-1/01 §4.2 pp. 51–67).

use camcraft_cl::cl::MoveKind;
use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::{Unit, from_display};

use crate::dialect::LatheDialect;
use crate::domain::check_len;
use crate::types::GcodeError;

use super::interp::LatheInterp;
use super::{LatheBlock, MAX_CYCLE_PASSES, decode_lathe_block};

/// Held parameters from Fanuc `G71` block 1 (`G71 U(d) R(e)`).
#[derive(Clone, Copy, Debug)]
pub(super) struct G71First {
    pub(super) line: usize,
    pub(super) depth_mm: f64,
    pub(super) retract_mm: f64,
}

/// Held parameters from Fanuc `G72` block 1 (`G72 W(d) R(e)`).
#[derive(Clone, Copy, Debug)]
pub(super) struct G72First {
    pub(super) line: usize,
    pub(super) depth_mm: f64,
    pub(super) retract_mm: f64,
}

#[derive(Clone, Copy, Debug)]
struct ProfilePt {
    line: usize,
    rapid: bool,
    r: f64,
    z: f64,
    f: Option<f64>,
}

impl LatheInterp<'_> {
    /// Fanuc `G71` two-block longitudinal roughing cycle (Type I monotonic contour).
    /// Returns the contour end index when contour blocks follow `cur_idx` so the main loop skips them.
    pub(super) fn exec_g71(&mut self, cur_idx: usize, b: &LatheBlock) -> Result<Option<usize>, GcodeError> {
        let line = b.line;
        if self.dialect != LatheDialect::FanucSystemA {
            return Err(GcodeError::UnsupportedCode {
                line,
                code: "G71".to_string(),
                reason: "G71 roughing cycle is supported only in Fanuc lathe mode".to_string(),
            });
        }
        let unit = self.require_unit(line)?;
        if b.p.is_none() && b.q.is_none() {
            let u = b.u.ok_or_else(|| GcodeError::InvalidCycle {
                line,
                message: "G71 block 1 requires U depth of cut".to_string(),
            })?;
            let r = b.r.ok_or_else(|| GcodeError::InvalidCycle {
                line,
                message: "G71 block 1 requires R retract amount".to_string(),
            })?;
            let depth_mm = check_len(line, "G71 U", from_display(u, unit))?;
            let retract_mm = check_len(line, "G71 R", from_display(r, unit))?;
            if depth_mm <= 0.0 || retract_mm < 0.0 {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: "G71 U depth must be > 0 and R retract >= 0".to_string(),
                });
            }
            self.pending_g71 = Some(G71First { line, depth_mm, retract_mm });
            return Ok(None);
        }

        let first = self.pending_g71.take().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "G71 P/Q block requires preceding G71 U R block 1".to_string(),
        })?;
        let (pts, start_idx, end_idx) = self.read_profile(line, b, unit)?;
        let u_fin = match b.u {
            Some(v) => self.x_to_radius_mm(line, 'U', v, unit)?,
            None => 0.0,
        };
        let w_fin = match b.w {
            Some(v) => self.z_to_mm(line, 'W', v, unit)?,
            None => 0.0,
        };
        let start = self.pos;
        let r_min = pts.iter().map(|p| p.r).fold(f64::INFINITY, f64::min);
        let r_max = pts.iter().map(|p| p.r).fold(f64::NEG_INFINITY, f64::max);
        let is_od = start.x >= r_max - 1e-6;
        let finish_r = if is_od { r_min + u_fin.abs() } else { r_max - u_fin.abs() };
        let span = if is_od { start.x - finish_r } else { finish_r - start.x };
        if span > 1e-9 {
            let passes_f = (span / first.depth_mm - 1e-9).ceil();
            if !(passes_f.is_finite() && passes_f >= 1.0 && passes_f <= MAX_CYCLE_PASSES as f64) {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("G71 exceeded {MAX_CYCLE_PASSES} roughing passes"),
                });
            }
            let passes = passes_f as usize;
            self.charge_budget(line, passes.saturating_mul(4) + 1)?;
            let sign = if is_od { -1.0 } else { 1.0 };
            for k in 1..=passes {
                let r_cut = if is_od {
                    (start.x - (k as f64) * first.depth_mm).max(finish_r)
                } else {
                    (start.x + (k as f64) * first.depth_mm).min(finish_r)
                };
                let r_query = r_cut + sign * u_fin.abs();
                let z_stop = profile_z_at_r(&pts, r_query, is_od) + w_fin;
                let cut_to = Point3::new(r_cut, 0.0, z_stop);
                let feed = self.resolve_feed(line, Point3::new(r_cut, 0.0, start.z), cut_to, "G71")?;
                self.emit_move(line, MoveKind::Rapid, Point3::new(r_cut, 0.0, start.z), None)?;
                self.emit_move(line, MoveKind::Feed, cut_to, Some(feed))?;
                let r_ret = r_cut - sign * first.retract_mm;
                self.emit_move(line, MoveKind::Rapid, Point3::new(r_ret, 0.0, z_stop), None)?;
                self.emit_move(line, MoveKind::Rapid, Point3::new(r_ret, 0.0, start.z), None)?;
            }
            self.emit_move(line, MoveKind::Rapid, start, None)?;
        }
        Ok((start_idx > cur_idx).then_some(end_idx))
    }

    /// Fanuc `G72` two-block facing roughing cycle.
    pub(super) fn exec_g72(&mut self, cur_idx: usize, b: &LatheBlock) -> Result<Option<usize>, GcodeError> {
        let line = b.line;
        if self.dialect != LatheDialect::FanucSystemA {
            return Err(GcodeError::UnsupportedCode {
                line,
                code: "G72".to_string(),
                reason: "G72 facing cycle is supported only in Fanuc lathe mode".to_string(),
            });
        }
        let unit = self.require_unit(line)?;
        if b.p.is_none() && b.q.is_none() {
            let w = b.w.ok_or_else(|| GcodeError::InvalidCycle {
                line,
                message: "G72 block 1 requires W depth of cut".to_string(),
            })?;
            let r = b.r.ok_or_else(|| GcodeError::InvalidCycle {
                line,
                message: "G72 block 1 requires R retract amount".to_string(),
            })?;
            let depth_mm = check_len(line, "G72 W", from_display(w, unit))?;
            let retract_mm = check_len(line, "G72 R", from_display(r, unit))?;
            if depth_mm <= 0.0 || retract_mm < 0.0 {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: "G72 W depth must be > 0 and R retract >= 0".to_string(),
                });
            }
            self.pending_g72 = Some(G72First { line, depth_mm, retract_mm });
            return Ok(None);
        }

        let first = self.pending_g72.take().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "G72 P/Q block requires preceding G72 W R block 1".to_string(),
        })?;
        let (pts, start_idx, end_idx) = self.read_profile(line, b, unit)?;
        let u_fin = match b.u {
            Some(v) => self.x_to_radius_mm(line, 'U', v, unit)?,
            None => 0.0,
        };
        let w_fin = match b.w {
            Some(v) => self.z_to_mm(line, 'W', v, unit)?,
            None => 0.0,
        };
        let start = self.pos;
        let z_min = pts.iter().map(|p| p.z).fold(f64::INFINITY, f64::min) + w_fin;
        let r_min = pts.iter().map(|p| p.r).fold(f64::INFINITY, f64::min) + u_fin.abs();
        let span = start.z - z_min;
        if span > 1e-9 {
            let passes_f = (span / first.depth_mm - 1e-9).ceil();
            if !(passes_f.is_finite() && passes_f >= 1.0 && passes_f <= MAX_CYCLE_PASSES as f64) {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("G72 exceeded {MAX_CYCLE_PASSES} roughing passes"),
                });
            }
            let passes = passes_f as usize;
            self.charge_budget(line, passes.saturating_mul(4) + 1)?;
            for k in 1..=passes {
                let z_cut = (start.z - (k as f64) * first.depth_mm).max(z_min);
                let cut_to = Point3::new(r_min, 0.0, z_cut);
                let feed = self.resolve_feed(line, Point3::new(start.x, 0.0, z_cut), cut_to, "G72")?;
                self.emit_move(line, MoveKind::Rapid, Point3::new(start.x, 0.0, z_cut), None)?;
                self.emit_move(line, MoveKind::Feed, cut_to, Some(feed))?;
                let z_ret = z_cut + first.retract_mm;
                self.emit_move(line, MoveKind::Rapid, Point3::new(r_min, 0.0, z_ret), None)?;
                self.emit_move(line, MoveKind::Rapid, Point3::new(start.x, 0.0, z_ret), None)?;
            }
            self.emit_move(line, MoveKind::Rapid, start, None)?;
        }
        Ok((start_idx > cur_idx).then_some(end_idx))
    }

    /// Fanuc `G70 P(ns) Q(nf)` contour finishing cycle.
    pub(super) fn exec_g70(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        if self.dialect != LatheDialect::FanucSystemA {
            return Err(GcodeError::UnsupportedCode {
                line,
                code: "G70".to_string(),
                reason: "G70 finishing cycle is supported only in Fanuc lathe mode".to_string(),
            });
        }
        let unit = self.require_unit(line)?;
        let (pts, _, _) = self.read_profile(line, b, unit)?;
        let start = self.pos;
        self.charge_budget(line, pts.len() + 1)?;
        for pt in pts {
            if let Some(f) = pt.f {
                self.feed_raw = Some(f);
            }
            let to = Point3::new(pt.r, 0.0, pt.z);
            if pt.rapid {
                self.emit_move(pt.line, MoveKind::Rapid, to, None)?;
            } else {
                let feed = self.resolve_feed(pt.line, self.pos, to, "G70")?;
                self.emit_move(pt.line, MoveKind::Feed, to, Some(feed))?;
            }
        }
        self.emit_move(line, MoveKind::Rapid, start, None)
    }

    fn read_profile(
        &self,
        line: usize,
        b: &LatheBlock,
        unit: Unit,
    ) -> Result<(Vec<ProfilePt>, usize, usize), GcodeError> {
        let (p_val, _) = b.p.clone().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "cycle requires P start sequence number".to_string(),
        })?;
        let (q_val, _) = b.q.clone().ok_or_else(|| GcodeError::InvalidCycle {
            line,
            message: "cycle requires Q end sequence number".to_string(),
        })?;
        let ns = parse_seq_num(line, 'P', p_val)?;
        let nf = parse_seq_num(line, 'Q', q_val)?;
        let start_idx = self.lines.iter().position(|l| l.seq == Some(ns)).ok_or_else(|| {
            GcodeError::InvalidCycle { line, message: format!("contour start block N{ns} not found") }
        })?;
        let end_idx = self.lines.iter().position(|l| l.seq == Some(nf)).ok_or_else(|| {
            GcodeError::InvalidCycle { line, message: format!("contour end block N{nf} not found") }
        })?;
        if end_idx < start_idx {
            return Err(GcodeError::InvalidCycle {
                line,
                message: format!("contour end N{nf} precedes start N{ns}"),
            });
        }
        let mut r = self.pos.x;
        let mut z = self.pos.z;
        let mut rapid = false;
        let mut out = Vec::with_capacity(end_idx - start_idx + 1);
        for ll in &self.lines[start_idx..=end_idx] {
            let cb = decode_lathe_block(&ll.parsed, self.dialect)?;
            for g in &cb.g_codes {
                match (g.major, g.minor) {
                    (0, None) => rapid = true,
                    (1, None) => rapid = false,
                    _ => {
                        return Err(GcodeError::InvalidCycle {
                            line: cb.line,
                            message: format!("unsupported {} in G70/G71/G72 contour (G00/G01 only)", g.label('G')),
                        });
                    }
                }
            }
            if let Some(u) = cb.u {
                r += self.x_to_radius_mm(cb.line, 'U', u, unit)?;
            } else if let Some(xv) = cb.x {
                r = self.x_to_radius_mm(cb.line, 'X', xv, unit)?;
            }
            if let Some(w) = cb.w {
                z += self.z_to_mm(cb.line, 'W', w, unit)?;
            } else if let Some(zv) = cb.z {
                z = self.z_to_mm(cb.line, 'Z', zv, unit)?;
            }
            if let Some(f) = cb.f
                && (!f.is_finite() || f <= 0.0)
            {
                return Err(GcodeError::OutOfRange {
                    line: cb.line,
                    message: format!("contour feed rate F ({f}) must be finite and positive"),
                });
            }
            out.push(ProfilePt { line: cb.line, rapid, r, z, f: cb.f });
        }
        Ok((out, start_idx, end_idx))
    }
}

fn parse_seq_num(line: usize, letter: char, val: f64) -> Result<u32, GcodeError> {
    if !val.is_finite() || val < 0.0 || (val - val.round()).abs() > 1e-6 || val > f64::from(u32::MAX) {
        return Err(GcodeError::InvalidCycle {
            line,
            message: format!("invalid sequence number {letter}{val}"),
        });
    }
    Ok(val.round() as u32)
}

/// Find the deepest axial Z where a monotonic contour crosses radius `r_cut`.
fn profile_z_at_r(pts: &[ProfilePt], r_cut: f64, is_od: bool) -> f64 {
    let mut best_z = pts.first().map_or(0.0, |p| p.z);
    for seg in pts.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let (lo, hi) = (a.r.min(b.r), a.r.max(b.r));
        if r_cut >= lo - 1e-9 && r_cut <= hi + 1e-9 {
            let z_hit = if (b.r - a.r).abs() <= 1e-9 {
                a.z.min(b.z)
            } else {
                let t = ((r_cut - a.r) / (b.r - a.r)).clamp(0.0, 1.0);
                a.z + t * (b.z - a.z)
            };
            best_z = best_z.min(z_hit);
        } else if (is_od && a.r <= r_cut && b.r <= r_cut) || (!is_od && a.r >= r_cut && b.r >= r_cut) {
            best_z = best_z.min(a.z.min(b.z));
        }
    }
    best_z
}
