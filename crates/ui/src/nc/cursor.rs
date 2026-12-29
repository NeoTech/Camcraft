//! #2221 arc cursor. Provenance: CamCraft CL move and viewport chord law.
use camcraft_app::{
    cl::{Move, MoveKind},
    geometry::Point3,
    sim::Script,
};

/// One selected segment of an immutable script. Walking all the arcs
/// up front can exceed the viewport's path budget on a large program.
#[derive(Default)]
pub(super) struct ArcCursor {
    index: Option<usize>,
    points: Vec<(Point3, Point3)>,
    #[cfg(test)]
    builds: usize,
}

impl ArcCursor {
    fn select(&mut self, script: &Script, index: usize) -> Option<&[(Point3, Point3)]> {
        let segment = script.segs.get(index)?;
        let arc = segment.arc?;
        if self.index != Some(index) {
            let _span = crate::frame_cost::span("ui/nc.arc");
            let mut movement = Move::new(MoveKind::Feed, segment.from, segment.to, segment.feed);
            movement.arc = Some(arc);
            self.points = crate::interact::arc_segments(&movement);
            self.index = Some(index);
            #[cfg(test)]
            {
                self.builds += 1;
            }
        }
        Some(&self.points)
    }
}

impl super::Playback {
    pub(crate) fn arc_at(&mut self, time: f64) -> Option<&[(Point3, Point3)]> {
        let index = self.index(time)?;
        self.cursor.select(&self.script, index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::{
        nc_sim::playback,
        sim::{self, Traverse},
    };

    #[test]
    fn a_full_circle_does_not_collapse_and_a_changed_plane_rebuilds_the_highlight_once() {
        let state = crate::state::State::new();
        let inputs = playback::Inputs { initial_mm: Some([3.0, 0.0, 0.0]), ..Default::default() };
        let text = "G21 G17 G90 G94\nT1 M6\nS1000 M3\nG2 X3 Y0 I-3 J0 F200\nG18 G2 X3 Z0 I-3 K0\nM30\n";
        let nc = playback::parse(&state.world, text, &inputs).expect("two full circles");
        let paths = nc.sections.iter().map(|section| ("circle", &section.toolpath));
        let sc = sim::script(paths, &Traverse::default());
        // PathBuilder also splits vertical arcs at each Z extremum.
        assert_eq!(sc.segs.len(), 6, "two XY halves and four Z-monotone XZ quarters");
        let lines = nc.sections.iter().flat_map(|s| s.move_lines.iter().copied()).collect::<Vec<_>>();
        assert_eq!(lines, [4, 4, 5, 5, 5, 5]);
        assert!((sc.segs[2].to.z - 3.0).abs() < 1e-9);
        assert!((sc.segs[4].to.z + 3.0).abs() < 1e-9);
        let mut cursor = ArcCursor::default();
        let xy = cursor.select(&sc, 0).expect("XY circle");
        assert!(xy.iter().any(|(a, _)| a.y.abs() > 2.9));
        assert!(xy.iter().all(|(a, _)| a.z == 0.0));
        assert!(cursor.select(&sc, 0).is_some());
        assert_eq!(cursor.builds, 1);
        let xz = cursor.select(&sc, 2).expect("XZ circle");
        assert!(xz.iter().any(|(_, b)| b.z > 2.9));
        assert!(xz.iter().all(|(a, _)| a.y == 0.0));
        assert_eq!(cursor.builds, 2);
    }
}
