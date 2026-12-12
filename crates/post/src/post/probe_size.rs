//! The size of a rectangular boss or pocket in the intermediate stream
//! (#6144): the `SIZE hi lo span` word of a `FOUND ... AXIS`, read from
//! two opposite trips, and the `ProbeSize` properties of `onProbeSize`.
//! Provenance: general touch-probe practice (a width is the distance of
//! opposite trips; the stylus ball enters both alike); our own record
//! names and text form, beside `probe_rec.rs`.

use serde_json::{json, Value};
use std::collections::BTreeMap;

use super::probe_rec::{um, FoundAxisRec, FoundRec, AXES};

/// A size read from two opposite trips on one axis. The found size
/// deviation is `(trip hi - trip lo) - span`, `span` the nominal
/// distance of the two trips: the stylus ball enters both trips alike
/// and cancels out, and a positive deviation is a larger feature for a
/// boss and for a pocket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeRec {
    /// The measurement whose nominal trip is the higher coordinate.
    pub hi: u32,
    pub lo: u32,
    pub span: f64,
}

impl FoundRec {
    /// The size records, `None` when the op asks for no size.
    #[must_use]
    pub fn size_props(&self) -> Option<BTreeMap<String, Value>> {
        let sizes: Vec<Value> = self
            .axes
            .iter()
            .filter_map(|a| {
                let s = a.size?;
                Some(json!({"Axis": AXES.get(a.axis).copied().unwrap_or("X"), "Hi": s.hi, "Lo": s.lo, "Span": s.span}))
            })
            .collect();
        if sizes.is_empty() {
            return None;
        }
        let mut m = BTreeMap::new();
        m.insert("command".into(), json!("ProbeSize"));
        m.insert("SetWorkOffset".into(), self.set_wcs.map_or(json!(-1), |s| json!(s)));
        m.insert("Tolerance".into(), json!(self.tol_mm));
        m.insert("Sizes".into(), Value::Array(sizes));
        Some(m)
    }
}

/// Set the size of each axis of `out` that has exactly two of the
/// `trips` (axis, measurement, nominal trip on that axis).
pub(super) fn read_sizes(out: &mut [FoundAxisRec], trips: &[(usize, u32, f64)]) {
    for a in out {
        let on: Vec<(u32, f64)> = trips.iter().filter(|t| t.0 == a.axis).map(|t| (t.1, t.2)).collect();
        if let [p, q] = on[..] {
            let (hi, lo) = if p.1 >= q.1 { (p, q) } else { (q, p) };
            a.size = Some(SizeRec { hi: hi.0, lo: lo.0, span: hi.1 - lo.1 });
        }
    }
}

/// ` SIZE hi lo span` (the span in microns), or nothing without a size.
pub(super) fn write_size(s: &mut String, size: Option<SizeRec>, q: impl Fn(f64) -> String) {
    if let Some(z) = size {
        s.push_str(&format!(" SIZE {} {} {}", z.hi, z.lo, q(z.span)));
    }
}

/// The optional `SIZE hi lo span` after an axis's measurements: two of
/// the axis's own measurements (it has exactly two) and a positive span.
pub(super) fn parse_size<'a>(
    it: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
    name: &str,
    measures: &[u32],
) -> Result<Option<SizeRec>, String> {
    if it.peek() != Some(&"SIZE") {
        return Ok(None);
    }
    it.next();
    let mut k = || it.next().and_then(|t| t.parse::<u32>().ok());
    let (Some(hi), Some(lo)) = (k(), k()) else {
        return Err(format!("FOUND AXIS {name} SIZE needs two measurements"));
    };
    let span = um(it.next(), "FOUND SIZE span")?;
    let own = measures.len() == 2 && measures.contains(&hi) && measures.contains(&lo);
    if hi == lo || !own || span <= 0.0 {
        return Err(format!(
            "FOUND AXIS {name} SIZE needs the axis's two measurements and a positive span"
        ));
    }
    Ok(Some(SizeRec { hi, lo, span }))
}
