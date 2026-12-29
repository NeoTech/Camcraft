//! 2-axis lathe dwell (`G04`), reference returns (`G28`/`G30`), target coordinates, and XZ linear/arc motion.
//! Provenance: clean-room implementation from RS-274/NGC (NISTIR 6556 §3.5.3, §3.5.8), Fanuc 0i-F (B-64602EN/01 §3.26.1), and LinuxCNC `G18` arc rules.

use camcraft_cl::cl::{ArcPlane, MoveKind};
use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::{Unit, from_display};

use crate::arc::resolve_arc;
use crate::domain::{check_dwell, check_len, check_point};
use crate::types::{DistanceMode, DwellEvent, GcodeError};

use super::LatheBlock;
use super::interp::{LatheInterp, LatheMotion};

impl LatheInterp<'_> {
    pub(super) fn exec_dwell(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        let secs = if let Some((v, ref raw)) = b.p {
            self.options.dialect.g4_dwell_unit.to_seconds(v, raw.contains('.'))
        } else if let Some(v) = b.x.or(b.u) {
            v
        } else {
            return Err(GcodeError::Syntax {
                line,
                message: "G04 dwell requires P, X, or U duration".to_string(),
            });
        };
        let seconds = check_dwell(line, secs)?;
        let after_move = self.current.move_lines.len().checked_sub(1);
        self.dwells.push(DwellEvent { line, seconds, section: self.current.index, after_move });
        Ok(())
    }

    pub(super) fn exec_ref_return(&mut self, b: &LatheBlock, is_g28: bool) -> Result<(), GcodeError> {
        let line = b.line;
        let code = if is_g28 { "G28" } else { "G30" };
        let unit = self.require_unit(line)?;
        let refs = &self.options.references;
        let ref_pt = if is_g28 { refs.g28 } else { refs.g30 }.ok_or_else(|| {
            GcodeError::MissingReferencePosition { line, code: code.to_string() }
        })?;
        let org = refs.wcs_origin(self.work_offset).ok_or_else(|| {
            GcodeError::MissingReferencePosition {
                line,
                code: format!("{code} in G{}", self.work_offset.g_code()),
            }
        })?;
        // Both inputs are in machine mm. A common Y offset is valid,
        // but projecting a different reference Y would hide motion.
        if ref_pt.y != org.y {
            return Err(GcodeError::UnsupportedCode {
                line, code: code.into(),
                reason: "reference Y differs from the work origin Y on a two-axis lathe".into(),
            });
        }
        let ref_wcs = check_point(line, code, Point3::new(ref_pt.x - org.x, 0.0, ref_pt.z - org.z))?;
        let move_x = b.x.is_some() || b.u.is_some() || !b.has_axis_words();
        let move_z = b.z.is_some() || b.w.is_some() || !b.has_axis_words();
        if b.has_axis_words() {
            let mid = self.target_point(b, unit)?;
            if (mid.x - self.pos.x).abs() > 1e-12 || (mid.z - self.pos.z).abs() > 1e-12 {
                self.emit_move(line, MoveKind::Rapid, mid, None)?;
            }
        }
        let end = Point3::new(
            if move_x { ref_wcs.x } else { self.pos.x },
            0.0,
            if move_z { ref_wcs.z } else { self.pos.z },
        );
        self.current.z_is_machine = move_z;
        self.emit_move(line, MoveKind::Rapid, end, None)
    }

    pub(super) fn target_point(&self, b: &LatheBlock, unit: Unit) -> Result<Point3, GcodeError> {
        let line = b.line;
        if b.x.is_some() && b.u.is_some() {
            return Err(GcodeError::Syntax {
                line,
                message: "cannot specify both X and U on the same block".to_string(),
            });
        }
        if b.z.is_some() && b.w.is_some() {
            return Err(GcodeError::Syntax {
                line,
                message: "cannot specify both Z and W on the same block".to_string(),
            });
        }
        let x = if let Some(u) = b.u {
            self.pos.x + self.x_to_radius_mm(line, 'U', u, unit)?
        } else if let Some(xv) = b.x {
            let r = self.x_to_radius_mm(line, 'X', xv, unit)?;
            match self.distance {
                DistanceMode::Absolute => r,
                DistanceMode::Incremental => self.pos.x + r,
            }
        } else {
            self.pos.x
        };
        let z = if let Some(w) = b.w {
            self.pos.z + self.z_to_mm(line, 'W', w, unit)?
        } else if let Some(zv) = b.z {
            let zm = self.z_to_mm(line, 'Z', zv, unit)?;
            match self.distance {
                DistanceMode::Absolute => zm,
                DistanceMode::Incremental => self.pos.z + zm,
            }
        } else {
            self.pos.z
        };
        check_point(line, "lathe target point", Point3::new(x, 0.0, z))
    }

    pub(super) fn exec_motion(&mut self, b: &LatheBlock) -> Result<(), GcodeError> {
        let line = b.line;
        if self.motion == LatheMotion::DrillG83 && (b.has_g(83, None) || b.has_axis_words()) {
            return self.exec_g83(b);
        }
        if self.motion == LatheMotion::ThreadG32 && (b.has_g(32, None) || b.has_axis_words()) {
            return self.exec_g32(b);
        }
        if self.motion == LatheMotion::ThreadG33 && (b.has_g(33, None) || b.has_axis_words()) {
            return self.exec_g33(b);
        }
        if !b.has_axis_words() && b.i.is_none() && b.k.is_none() && b.r.is_none() {
            return Ok(());
        }
        let unit = self.require_unit(line)?;
        let to = self.target_point(b, unit)?;
        if b.z.is_some() && self.distance == DistanceMode::Absolute {
            self.current.z_is_machine = false;
        }
        match self.motion {
            LatheMotion::Rapid => self.emit_move(line, MoveKind::Rapid, to, None),
            LatheMotion::Linear => {
                let feed = self.resolve_feed(line, self.pos, to, "G1")?;
                self.emit_move(line, MoveKind::Feed, to, Some(feed))
            }
            LatheMotion::ArcCw | LatheMotion::ArcCcw => {
                let ccw = self.motion == LatheMotion::ArcCcw;
                let feed = self.resolve_feed(line, self.pos, to, if ccw { "G3" } else { "G2" })?;
                // I and K are always radial in G18 (even under G7 diameter mode).
                let i_mm = b.i.map(|v| check_len(line, "word I", from_display(v, unit))).transpose()?;
                let k_mm = b.k.map(|v| check_len(line, "word K", from_display(v, unit))).transpose()?;
                let r_mm = b.r.map(|v| check_len(line, "word R", from_display(v, unit))).transpose()?;
                let resolved = resolve_arc(
                    line, self.pos, to, ArcPlane::Xz, ccw, self.arc_center,
                    [i_mm, None, k_mm], r_mm, self.options.dialect.arc_radius_tolerance_mm,
                )?;
                self.sync_section();
                if let Some(mid) = resolved.split_mid {
                    self.current.push_arc(line, mid, feed, resolved.center_words, ccw);
                }
                self.current.push_arc(line, to, feed, resolved.center_words, ccw);
                self.pos = to;
                self.has_moved = true;
                Ok(())
            }
            LatheMotion::None => Err(GcodeError::InvalidModal {
                line,
                message: "axis motion with no active motion mode (G0/G1/G2/G3)".to_string(),
            }),
            LatheMotion::ThreadG32 | LatheMotion::ThreadG33 | LatheMotion::DrillG83 => Ok(()),
        }
    }
}
