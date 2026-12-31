//! Longitudinal display section of the current playback stock.
//! Provenance: our own scan lines over camcraft's signed stock field
//! (stock_sim::SdfField). No revolved approximation or target is involved.
//! Sample once per published field, spindle origin and meridian. This is
//! a picture at display resolution and cannot clear a gouge or a fixture.

use camcraft_app::stock_view::FieldView;

pub(crate) mod outline;

/// Imported lathe NC approaches along X. A generated turning path about
/// world +Z approaches along Y. The section need not be axisymmetric.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Meridian {
    X,
    Y,
}

/// A rectangle of remaining material in millimetres, increasing along
/// world Z and up the signed radius relative to the spindle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Span {
    pub(crate) z: [f64; 2],
    pub(crate) radial: [f64; 2],
}

/// Retain the blank's extents after cutting so that seeking never changes
/// the scale. The radial range is centred on zero even for eccentric stock.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
    pub(crate) axis_xy: [f64; 2],
    pub(crate) z: [f64; 2],
    pub(crate) radial: [f64; 2],
    pub(crate) cell_mm: f64,
    pub(crate) pitch_mm: f64,
    pub(crate) spans: Vec<Span>,
}

// At most this many whole intervals per direction plus clipped end cells.
// In particular the cost does not grow with an arbitrarily fine stock grid.
const SIDE: usize = 192;

/// Sample the centre of each interval between world lattice planes. Anchor
/// to world zero like the field, never to the offset of the workpiece.
fn edges([lo, hi]: [f64; 2], pitch: f64) -> Option<Vec<f64>> {
    let first = (lo / pitch).floor();
    let end = (hi / pitch).ceil();
    if !lo.is_finite() || !hi.is_finite() || lo >= hi || !(1.0..=(SIDE + 2) as f64).contains(&(end - first)) {
        return None;
    }
    let mut out = vec![lo];
    for i in 1..(end - first) as usize {
        let plane = (first + i as f64) * pitch;
        if lo < plane && plane < hi {
            out.push(plane);
        }
    }
    out.push(hi);
    Some(out)
}

/// None means the field or its coordinates are unavailable. An empty
/// section of a valid field is a successful sample with no spans.
pub(crate) fn sample(view: &FieldView, axis: impl Into<Option<[f64; 2]>>, meridian: Meridian) -> Option<Section> {
    let _span = crate::frame_cost::span("stock/turn_section");
    let field = view.stock.field()?;
    let cell_mm = field.cell();
    let bounds = field.bounds();
    let axis_xy = axis.into().unwrap_or_else(|| [bounds.min.x.midpoint(bounds.max.x), bounds.min.y.midpoint(bounds.max.y)]);
    if !axis_xy.iter().all(|v| v.is_finite())
        || !bounds.min.is_finite()
        || !bounds.max.is_finite()
        || !cell_mm.is_finite()
        || cell_mm <= 0.0
        || view.cell != cell_mm
    {
        return None;
    }
    let (along, normal) = match meridian {
        Meridian::X => (0, 1),
        Meridian::Y => (1, 0),
    };
    let lo = [bounds.min.x, bounds.min.y];
    let hi = [bounds.max.x, bounds.max.y];
    let z = [bounds.min.z, bounds.max.z];
    let extent = (hi[along] - lo[along]).max(z[1] - z[0]);
    let pitch_mm = (extent / cell_mm / SIDE as f64).ceil().max(1.0) * cell_mm;
    let radius = (lo[along] - axis_xy[along]).abs().max((hi[along] - axis_xy[along]).abs());
    if !(2.0 * radius).is_finite() || radius <= 0.0 || !pitch_mm.is_finite() || hi[normal] <= lo[normal] {
        return None;
    }
    let zs = edges(z, pitch_mm)?;
    let rows = edges([lo[along], hi[along]], pitch_mm)?;
    let mut section = Section { axis_xy, z, radial: [-radius, radius], cell_mm, pitch_mm, spans: Vec::new() };
    if axis_xy[normal] < lo[normal] || axis_xy[normal] > hi[normal] {
        return Some(section);
    }
    let mut previous = Vec::new();
    let mut runs = Vec::new();
    for pair in rows.windows(2) {
        let mut xy = axis_xy;
        xy[along] = pair[0].midpoint(pair[1]);
        let distance = field.column_sampler(xy[0], xy[1]);
        runs.clear();
        let mut start = None;
        for (i, ends) in zs.windows(2).enumerate() {
            let d = distance(ends[0].midpoint(ends[1]));
            if !d.is_finite() {
                return None;
            }
            if d < 0.0 {
                start.get_or_insert(i);
            } else if let Some(first) = start.take() {
                runs.push((first, i));
            }
        }
        if let Some(first) = start {
            runs.push((first, zs.len() - 1));
        }
        // Coalesce identical neighbouring rows. An empty row breaks a run,
        // preserving even a single sampled air gap through a bore.
        let radial = [pair[0] - axis_xy[along], pair[1] - axis_xy[along]];
        if previous == runs {
            for s in section.spans.iter_mut().rev().take(runs.len()) {
                s.radial[1] = radial[1];
            }
        } else {
            section.spans.extend(runs.iter().map(|&(a, b)| Span { z: [zs[a], zs[b]], radial }));
        }
        std::mem::swap(&mut previous, &mut runs);
    }
    Some(section)
}

#[cfg(test)]
mod tests;
