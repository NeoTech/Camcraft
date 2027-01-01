//! The judge of #10170: it reads the posted program, so it sees each move that the machine makes,
//! also one that is in no path (from a cut to the next one, to a tool change and back). It uses no
//! code of the check and of the laws of the post. The document gives it the shape and the place of
//! each body, the zero of the setup and the sizes of the tools.
//! Provenance: the words of RS-274 / ISO 6983, and the distance of the axis of an upright tool to
//! each triangle, cut to the height of each band of the tool.
use super::*;

/// Less than this, mm, is no answer of the judge: the step along the move, and the laws round up.
const NEAR: f64 = 0.25;
/// The height of a return to the machine reference: over each body of these jobs.
pub(super) const HOME: f64 = 200.0;

/// One posted move of the tool with this number.
#[derive(Clone, Debug)]
pub(super) struct Step {
    pub tool: u32,
    /// None: the program does not say where X and Y are.
    pub from: Option<[f64; 2]>,
    pub from_z: f64,
    /// X and Y are no number while the program does not say where they are.
    pub to: [f64; 3],
    /// The middle of an arc, and is it counterclockwise?
    pub arc: Option<([f64; 2], bool)>,
}

/// The words of a block, with no comment.
fn words(line: &str) -> Vec<(char, f64)> {
    let mut text = String::new();
    let mut depth = 0;
    for c in line.split(';').next().unwrap_or_default().chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => text.push(c.to_ascii_uppercase()),
            _ => {}
        }
    }
    let mut out: Vec<(char, String)> = Vec::new();
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        if c.is_ascii_alphabetic() {
            out.push((c, String::new()));
        } else if let Some((_, number)) = out.last_mut() {
            number.push(c);
        }
    }
    out.into_iter().filter_map(|(c, n)| n.parse().ok().map(|v| (c, v))).collect()
}

/// The moves of a milling program in mm, of each post with the words of RS-274.
pub(super) fn read(program: &str) -> Vec<Step> {
    let (mut xy, mut z): (Option<[f64; 2]>, f64) = (None, HOME);
    let (mut next, mut tool, mut motion) = (0, 0, 0);
    // The R plane of the drilling cycle that is on.
    let mut cycle: Option<f64> = None;
    let mut out = Vec::new();
    for line in program.lines() {
        let block = words(line);
        let all = |c: char| block.iter().filter(move |(l, _)| *l == c).map(|(_, v)| *v);
        let has = |c: char, v: f64| all(c).any(|w| (w - v).abs() < 1e-9);
        assert!(!has('G', 20.0) && !has('G', 18.0) && !has('G', 19.0), "the judge reads mm in the XY plane: {line}");
        if let Some(t) = all('T').next() {
            next = t as u32;
        }
        if has('M', 6.0) {
            tool = next;
        }
        for g in all('G').filter(|g| [0.0, 1.0, 2.0, 3.0].contains(g)) {
            (motion, cycle) = (g as u32, None);
        }
        if has('G', 80.0) {
            cycle = None;
        }
        let (x, y, to_z) = (all('X').next(), all('Y').next(), all('Z').next());
        if [28.0, 30.0, 53.0].iter().any(|g| has('G', *g)) {
            if to_z.is_some() {
                out.push(Step { tool, from: xy, from_z: z, to: [xy.map_or(f64::NAN, |p| p[0]), xy.map_or(f64::NAN, |p| p[1]), HOME], arc: None });
                z = HOME;
            }
            // With no axis word each axis goes, X and Y to the stored place.
            if x.is_none() && y.is_none() && to_z.is_none() && !has('G', 53.0) {
                out.push(Step { tool, from: xy, from_z: z, to: [xy.map_or(f64::NAN, |p| p[0]), xy.map_or(f64::NAN, |p| p[1]), HOME], arc: None });
                (xy, z) = (None, HOME);
            }
            if x.is_some() || y.is_some() {
                assert!(z >= HOME, "X and Y go home over each body: {line}");
                xy = None;
            }
            continue;
        }
        // A dwell, a length offset alone and each other block with no axis word moves nothing.
        if has('G', 4.0) || (x.is_none() && y.is_none() && to_z.is_none() && !(motion > 1 && (all('I').next().is_some() || all('J').next().is_some()))) {
            continue;
        }
        let end_z = to_z.unwrap_or(z);
        let end = match (x, y, xy) {
            (Some(x), Some(y), _) => Some([x, y]),
            (x, y, Some(p)) => Some([x.unwrap_or(p[0]), y.unwrap_or(p[1])]),
            (None, None, None) => None,
            _ => panic!("one of X and Y from an unknown place: {line}"),
        };
        if all('G').any(|g| (73.0..80.0).contains(&g) || (81.0..=89.0).contains(&g)) {
            cycle = Some(all('R').next().unwrap_or_else(|| panic!("a cycle states its R plane: {line}")));
        }
        if let (Some(r), Some([x, y])) = (cycle, end) {
            let depth = to_z.expect("a cycle states its depth");
            // Up to the R plane where that is higher, over the hole, down, and back to the R plane.
            let places = [(xy, z.max(r)), (end, z.max(r)), (end, depth), (end, if has('G', 98.0) { z.max(r) } else { r })];
            for (to, to_z) in places {
                let [tx, ty] = to.unwrap_or([f64::NAN; 2]);
                out.push(Step { tool, from: if to.is_none() { None } else { xy }, from_z: z, to: [tx, ty, to_z], arc: None });
                (xy, z) = (to, to_z);
            }
            assert_eq!(xy, Some([x, y]));
            continue;
        }
        let arc = (motion > 1).then(|| {
            let from = xy.unwrap_or_else(|| panic!("an arc from an unknown place: {line}"));
            assert!(all('R').next().is_none(), "the judge reads I and J: {line}");
            ([from[0] + all('I').next().unwrap_or(0.0), from[1] + all('J').next().unwrap_or(0.0)], motion == 3)
        });
        let to = end.unwrap_or([f64::NAN; 2]);
        out.push(Step { tool, from: if end.is_none() { None } else { xy }, from_z: z, to: [to[0], to[1], end_z], arc });
        (xy, z) = (end, end_z);
    }
    out
}

/// The place in XY at a part of the move, 0 to 1.
type At = Box<dyn Fn(f64) -> (f64, f64)>;

impl Step {
    /// The points of the move, 0.2 mm apart. Of a move from an unknown place only its end, and
    /// nothing of one that goes up or down at an unknown place.
    pub(super) fn points(&self) -> Vec<Point3> {
        let [x, y, z] = self.to;
        if x.is_nan() || y.is_nan() {
            return Vec::new();
        }
        let Some([fx, fy]) = self.from else { return vec![Point3::new(x, y, z)] };
        let (long, at): (f64, At) = match self.arc {
            None => ((x - fx).hypot(y - fy), Box::new(move |t| (fx + (x - fx) * t, fy + (y - fy) * t))),
            Some(([cx, cy], ccw)) => {
                let (a, b, turn) = ((fy - cy).atan2(fx - cx), (y - cy).atan2(x - cx), std::f64::consts::TAU);
                let some = |s: f64| if s < 1e-9 { turn } else { s };
                let sweep = if ccw { some((b - a).rem_euclid(turn)) } else { -some((a - b).rem_euclid(turn)) };
                let r = (fx - cx).hypot(fy - cy);
                (r * sweep.abs(), Box::new(move |t| (cx + r * (a + sweep * t).cos(), cy + r * (a + sweep * t).sin())))
            }
        };
        let steps = (long.hypot(z - self.from_z) / 0.2).ceil().max(1.0) as usize;
        let point = |i: usize| {
            let t = i as f64 / steps as f64;
            let (x, y) = at(t);
            Point3::new(x, y, self.from_z + (z - self.from_z) * t)
        };
        (0..=steps).map(point).collect()
    }
}

/// The distance in XY from the axis at (x, y) to the triangle between two heights.
fn apart(t: &[Point3; 3], x: f64, y: f64, lo: f64, hi: f64) -> f64 {
    let mut poly: Vec<[f64; 3]> = t.iter().map(|p| [p.x - x, p.y - y, p.z]).collect();
    for (sign, at) in [(1.0, lo), (-1.0, hi)] {
        let mut cut = Vec::new();
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (dp, dq) = (sign * (p[2] - at), sign * (q[2] - at));
            if dp >= 0.0 {
                cut.push(p);
            }
            if dp * dq < 0.0 {
                let k = dp / (dp - dq);
                cut.push([p[0] + k * (q[0] - p[0]), p[1] + k * (q[1] - p[1]), at]);
            }
        }
        poly = cut;
        if poly.is_empty() {
            return f64::INFINITY;
        }
    }
    let (mut near, mut left, mut right) = (f64::INFINITY, false, false);
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let d = [q[0] - p[0], q[1] - p[1]];
        let long = d[0] * d[0] + d[1] * d[1];
        let k = if long > 0.0 { (-(p[0] * d[0] + p[1] * d[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
        near = near.min((p[0] + k * d[0]).hypot(p[1] + k * d[1]));
        let side = d[0] * -p[1] - d[1] * -p[0];
        left |= side > 1e-12;
        right |= side < -1e-12;
    }
    // The axis goes through a face, and not beside an upright one.
    if left != right { 0.0 } else { near }
}

/// The triangles of each fixture of Setup2 where it stands.
fn bodies(world: &World) -> Vec<[Point3; 3]> {
    let mut out = Vec::new();
    for (_, e) in model::model_entities(world) {
        if camcraft_app::fixture::def_of(world, &e).is_none_or(|d| d.setup.as_deref() != Some("Setup2")) {
            continue;
        }
        // No step of these jobs turns a fixture, so its place is a shift.
        let at = model::transform_of(world, &e).unwrap_or_default();
        assert!(at.rot[3].abs() > 0.999_999, "no fixture is turned");
        let there = |p: Point3| Point3::new(p.x + at.pos.x, p.y + at.pos.y, p.z + at.pos.z);
        out.extend(model::facets_of(world, &e).unwrap_or_default().iter().map(|t| [t.a, t.b, t.c].map(there)));
    }
    out
}

/// Does the tool go through a fixture of Setup2 in this program? None: too near to say.
pub(super) fn strikes(world: &World, program: &str) -> Option<bool> {
    let numbers = camcraft_app::tool_numbers::numbers(world).expect("the tool numbers");
    let (_, zero) = posting::wcs_context(world, Some("Setup1"));
    let from_zero = |p: Point3| Point3::new(p.x - zero[0], p.y - zero[1], p.z - zero[2]);
    let tris: Vec<[Point3; 3]> = bodies(world).into_iter().map(|t| t.map(from_zero)).collect();
    let mut near = false;
    let steps = read(program);
    assert!(steps.iter().filter(|s| s.from.is_some()).count() > 2, "the judge reads the moves:\n{program}");
    for step in steps {
        let points = step.points();
        if points.is_empty() {
            continue;
        }
        let name = numbers.iter().find(|(_, n)| *n == step.tool).map(|(name, _)| name);
        let Some(tool) = name.and_then(|n| model::tool_of(world, &model::find_by_name(world, n)?)) else {
            assert!(step.tool == 0 && step.to[2] >= HOME, "a move with no tool: {step:?}\n{}", program.chars().take(600).collect::<String>());
            continue;
        };
        let shank = tool.flute_len + tool.shank_len;
        let bands = [(0.0, tool.flute_len, tool.diameter / 2.0), (tool.flute_len, shank, tool.shank_d / 2.0), (shank, shank + tool.holder_len, tool.holder_d / 2.0)];
        let reach = bands.iter().fold(0.0_f64, |a, b| a.max(b.2)) + NEAR;
        let side = |of: &dyn Fn(&Point3) -> f64, ps: &[Point3]| ps.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let (all_x, all_y, all_z) = (side(&|p| p.x, &points), side(&|p| p.y, &points), side(&|p| p.z, &points));
        for t in &tris {
            let (sx, sy, sz) = (side(&|p| p.x, t), side(&|p| p.y, t), side(&|p| p.z, t));
            if all_x.1 + reach < sx.0 || all_x.0 - reach > sx.1 || all_y.1 + reach < sy.0 || all_y.0 - reach > sy.1 || all_z.0 - NEAR > sz.1 {
                continue;
            }
            for p in &points {
                for (from, to, r) in bands {
                    let wide = r + NEAR;
                    let clear = p.x + wide < sx.0 || p.x - wide > sx.1 || p.y + wide < sy.0 || p.y - wide > sy.1;
                    if r <= 0.0 || clear || p.z + from - NEAR > sz.1 || p.z + to + NEAR < sz.0 {
                        continue;
                    }
                    if apart(t, p.x, p.y, p.z + from + 0.1, p.z + to - 0.1) < r - 0.1 {
                        return Some(true);
                    }
                    near |= apart(t, p.x, p.y, p.z + from - NEAR, p.z + to + NEAR) < wide;
                }
            }
        }
    }
    (!near).then_some(false)
}

/// A rapid that comes from a place that the program does not state can go through a fixture of Setup2:
/// one that stands higher, in the space over the stock and the place that the rapid goes to, as wide as
/// each part of the tool. With `at_changes` a tool change leaves X and Y at such a place too.
pub(super) fn can_strike(world: &World, program: &str, at_changes: bool) -> bool {
    let numbers = camcraft_app::tool_numbers::numbers(world).expect("the tool numbers");
    let (_, zero) = posting::wcs_context(world, Some("Setup1"));
    let from_zero = |p: Point3| Point3::new(p.x - zero[0], p.y - zero[1], p.z - zero[2]);
    let stock = camcraft_app::setup_stock::effective_stock_facets(world, Some("Setup1")).unwrap_or_default();
    let stock: Vec<Point3> = stock.iter().flat_map(|t| [t.a, t.b, t.c]).map(from_zero).collect();
    let tris: Vec<[Point3; 3]> = bodies(world).into_iter().map(|t| t.map(from_zero)).collect();
    let steps = read(program);
    let (mut last, mut lost) = (0, false);
    for (i, step) in steps.iter().enumerate() {
        lost |= at_changes && last != 0 && step.tool != last;
        last = step.tool;
        let [x, y, z] = step.to;
        let goes = step.from.is_some_and(|[fx, fy]| (fx - x).hypot(fy - y) > 1e-6);
        if (step.from.is_some() && !lost) || z >= HOME {
            lost &= !goes;
            continue;
        }
        let place = if lost && !goes { steps[i..].iter().find(|s| s.from.is_none_or(|[fx, fy]| (fx - s.to[0]).hypot(fy - s.to[1]) > 1e-6)) } else { steps[i..].iter().find(|s| !s.to[0].is_nan()) };
        lost &= !goes;
        let Some(place) = place else { continue };
        let name = numbers.iter().find(|(_, n)| *n == step.tool).map(|(name, _)| name);
        let Some(tool) = name.and_then(|n| model::tool_of(world, &model::find_by_name(world, n)?)) else { continue };
        let shank = tool.flute_len + tool.shank_len;
        let side = |of: &dyn Fn(&Point3) -> f64, ps: &[Point3]| ps.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let (sx, sy) = (side(&|p| p.x, &stock), side(&|p| p.y, &stock));
        let space = ((sx.0.min(place.to[0]), sx.1.max(place.to[0])), (sy.0.min(place.to[1]), sy.1.max(place.to[1])));
        let bands = [(0.0, tool.diameter / 2.0), (tool.flute_len, tool.shank_d / 2.0), (shank, tool.holder_d / 2.0)];
        let meets = |t: &[Point3; 3]| {
            let (tx, ty, tz) = (side(&|p| p.x, t), side(&|p| p.y, t), side(&|p| p.z, t));
            let in_space = |r: f64| tx.0 < space.0.1 + r && tx.1 > space.0.0 - r && ty.0 < space.1.1 + r && ty.1 > space.1.0 - r;
            bands.iter().any(|(from, r)| tz.1 > z + from && in_space(*r))
        };
        if tris.iter().any(meets) {
            return true;
        }
    }
    false
}
