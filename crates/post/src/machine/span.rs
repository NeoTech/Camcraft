//! The stroke law of a linear slide (#5767). `travel` judges each position
//! against `-L..L` about the work origin, because the preset is not known. It
//! cannot see a program whose positions are all inside that band but whose
//! whole excursion is longer than the slide: X-300 to X+300 on a 500 mm slide.
//! `stroke` (the physical slide length) judges the span of every position that
//! a program reaches in one set-up. Where the file does not say where the
//! preset stands, a program that passes still names the check that remains.
//!
//! Provenance: our own reading of slide geometry (a slide reaches only the
//! positions inside its own length); no vendor material.

use super::judge::{move_extremes, say};
use super::{Machine, MachineCheck};
use crate::cl::{Move, Toolpath};

/// A span beyond the stroke by more than this (mm) is a finding: the
/// words of a program are 1 um at best, thus float dust is not one.
const SPAN_SLACK: f64 = 1e-6;

/// The least and the most of each linear axis that a program reaches, in
/// one set-up (one work origin): every move, rapids included, arc bulges
/// included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    min: [f64; 3],
    max: [f64; 3],
    /// A position that is not a finite number was seen.
    bad: bool,
}

impl Default for Extent {
    fn default() -> Self {
        Extent { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3], bad: false }
    }
}

impl Extent {
    /// An extent with no position in it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add every position that one move reaches.
    pub fn add_move(&mut self, mv: &Move) {
        for p in move_extremes(mv) {
            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                if v.is_finite() {
                    self.min[k] = self.min[k].min(v);
                    self.max[k] = self.max[k].max(v);
                } else {
                    self.bad = true;
                }
            }
        }
    }

    /// Add every move of a path.
    pub fn add_path(&mut self, path: &Toolpath) {
        path.moves.iter().for_each(|mv| self.add_move(mv));
    }

    /// The length that the program reaches along axis `k`, `None` for
    /// an axis that it never reached.
    #[must_use]
    pub fn span(&self, k: usize) -> Option<f64> {
        let (lo, hi) = (*self.min.get(k)?, *self.max.get(k)?);
        (lo <= hi).then_some(hi - lo)
    }
}

impl MachineCheck {
    /// Judge the span of one set-up against each stated stroke. `label`
    /// names the set-up in the finding. A program that fits still gets a
    /// note: the file does not say where the preset stands on the slide, so
    /// the control must be checked.
    pub fn check_span(&mut self, machine: &Machine, label: &str, extent: &Extent) {
        if extent.bad {
            say(self, format!("{label}: a move has a position that is not a finite number"));
        }
        for k in 0..3 {
            let Some(ax) = machine.axis(k) else { continue };
            let (Some(stroke), Some(span)) = (ax.stroke, extent.span(k)) else { continue };
            if span > stroke + SPAN_SLACK {
                say(
                    self,
                    format!(
                        "{label}: the program spans {span:.3} mm in {}, the slide is {stroke:.3} mm long",
                        ax.name
                    ),
                );
            } else {
                let note = format!(
                    "{label}: {} spans {span:.3} of the {stroke:.3} mm slide; the machine file does not state where the preset stands, so check at the control that the preset leaves the whole span on the slide",
                    ax.name
                );
                if !self.notes.contains(&note) {
                    self.notes.push(note);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{ArcMove, ArcPlane, MoveKind};
    use crate::geo2d::Point2;
    use crate::geometry::Point3;
    use crate::machine::AxisLimits;

    fn machine(stroke: Option<f64>) -> Machine {
        let ax = |n: &str| AxisLimits { name: n.into(), travel: Some((-500.0, 500.0)), stroke, ..Default::default() };
        Machine { model: "SpanMill".into(), axes: vec![ax("X"), ax("Y"), ax("Z")], ..Default::default() }
    }

    fn line(a: [f64; 3], b: [f64; 3]) -> Move {
        Move::new(MoveKind::Feed, Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]), Some(100.0))
    }

    fn judged(m: &Machine, moves: Vec<Move>) -> MachineCheck {
        let mut e = Extent::new();
        e.add_path(&Toolpath::new(moves));
        let mut out = MachineCheck::default();
        out.check_span(m, "Setup 1", &e);
        out
    }

    #[test]
    fn endpoints_inside_the_band_that_span_more_than_the_slide_are_refused() {
        let out = judged(&machine(Some(500.0)), vec![line([-300.0, 0.0, 0.0], [300.0, 0.0, 0.0])]);
        assert_eq!(out.problems.len(), 1, "{:?}", out.problems);
        assert!(out.problems[0].contains("spans 600.000 mm in X") && out.problems[0].contains("500.000"), "{:?}", out.problems);
    }

    #[test]
    fn two_moves_that_each_fit_but_together_do_not_are_refused() {
        let out = judged(
            &machine(Some(500.0)),
            vec![line([0.0, 0.0, 0.0], [-300.0, 0.0, 0.0]), line([-300.0, 0.0, 0.0], [0.0, 0.0, 0.0]), line([0.0, 0.0, 0.0], [250.0, 0.0, 0.0])],
        );
        assert!(out.problems.iter().any(|p| p.contains("in X")), "{:?}", out.problems);
    }

    #[test]
    fn y_and_z_are_judged_too() {
        let out = judged(&machine(Some(500.0)), vec![line([0.0, -300.0, -300.0], [0.0, 300.0, 300.0])]);
        assert!(out.problems.iter().any(|p| p.contains("in Y")) && out.problems.iter().any(|p| p.contains("in Z")), "{:?}", out.problems);
    }

    #[test]
    fn the_bulge_of_an_arc_counts() {
        // Both endpoints stand at Y 0, so the endpoints alone span 0 in Y. The
        // half circle of radius 300 bulges to Y+300, past the 250 mm slide of Y.
        let mut mv = line([300.0, 0.0, 0.0], [-300.0, 0.0, 0.0]);
        mv.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
        let mut m = machine(None);
        m.axes[1].stroke = Some(250.0);
        let out = judged(&m, vec![mv]);
        assert!(out.problems.iter().any(|p| p.contains("spans 300.000 mm in Y")), "{:?}", out.problems);
        let flat = judged(&m, vec![line([300.0, 0.0, 0.0], [-300.0, 0.0, 0.0])]);
        assert!(flat.problems.is_empty(), "the same endpoints without the arc fit the slide: {:?}", flat.problems);
    }

    #[test]
    fn a_program_that_fits_posts_and_names_the_check_that_remains() {
        let out = judged(&machine(Some(500.0)), vec![line([-200.0, 0.0, 0.0], [250.0, 0.0, 0.0])]);
        assert!(out.problems.is_empty(), "{:?}", out.problems);
        assert!(out.notes.iter().any(|n| n.contains("spans 450.000 of the 500.000 mm slide") && n.contains("preset")), "{:?}", out.notes);
    }

    #[test]
    fn a_machine_that_states_no_stroke_judges_no_span() {
        let out = judged(&machine(None), vec![line([-300.0, 0.0, 0.0], [300.0, 0.0, 0.0])]);
        assert!(out.problems.is_empty() && out.notes.is_empty(), "{:?} {:?}", out.problems, out.notes);
    }

    #[test]
    fn a_position_that_is_not_a_number_is_refused() {
        let out = judged(&machine(None), vec![line([0.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0])]);
        assert!(out.problems.iter().any(|p| p.contains("not a finite number")), "{:?}", out.problems);
    }
}
