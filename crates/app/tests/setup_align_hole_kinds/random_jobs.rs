//! #10170: random jobs with fixtures of another setup, against a judge of our own. No program
//! posts with no word to the user while the tool goes through such a fixture. The default count is
//! small; `cargo --config "env.CAMCRAFT_RANDOM_JOBS='1200'"` reads more, and it prints the counts.
//! Provenance: the distance of the axis of an upright tool to each triangle, cut to the height of
//! each band of the tool. Of the check and of the laws of the post the judge uses no code. The
//! document gives it the path, the shape and the place of each body, and the sizes of the tool.
use super::import_into_casting::{source, typed_heights};
use super::turn_fixture_casting::casting;
use super::version_into_casting::{import_over, insert_plate_in, insert_vise_in};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{
    CreatePatternFolder, DeleteEntity, ImportFixture, MarkOperationReviewed, MoveFixture, MoveModel, SetOperationSetup, SetStockSourceOnly, TagFixture,
};
use camcraft_app::commands::turn_places::review_notes;
use camcraft_app::schema::{PatternKind, PatternOrder};

const QUESTION: &str = "Are they all off the machine";
/// Less than this, mm, is no answer of the judge: the step along the path, and the laws round up.
const NEAR: f64 = 0.25;

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn from(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.below(10_001) as f64 / 10_000.0
    }
}

fn turned(tris: Vec<Triangle>, deg: f64, pos: Point3) -> Vec<Triangle> {
    let (sin, cos) = deg.to_radians().sin_cos();
    let p = |q: Point3| Point3::new(q.x * cos - q.y * sin + pos.x, q.x * sin + q.y * cos + pos.y, q.z + pos.z);
    tris.into_iter().map(|t| Triangle::new(p(t.a), p(t.b), p(t.c))).collect()
}

/// A round bar with 24 sides, about the origin.
fn bar(r: f64, high: f64) -> Vec<Triangle> {
    let at = |i: usize, z: f64| {
        let a = std::f64::consts::TAU * (i % 24) as f64 / 24.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let (lo, hi) = (-high / 2.0, high / 2.0);
    let mut t = Vec::new();
    for i in 0..24 {
        let (a, b) = (at(i, 0.0), at(i + 1, 0.0));
        quad(&mut t, [at(i, lo), at(i + 1, lo), at(i + 1, hi), at(i, hi)], [a.x + b.x, a.y + b.y, 0.0]);
        t.push(Triangle::new(Point3::new(0.0, 0.0, hi), at(i, hi), at(i + 1, hi)));
        t.push(Triangle::new(Point3::new(0.0, 0.0, lo), at(i + 1, lo), at(i, lo)));
    }
    t
}

fn slot_to(world: &World, (a, b): ([f64; 2], [f64; 2]), floor: f64) {
    let e = model::find_by_name(world, "Slot").expect("the slot");
    let mut op = model::operation_of(world, &e).expect("params");
    if let OpParams::Slot { a: from, b: to, bottom_z, .. } = &mut op.params {
        ((from.x, from.y), (to.x, to.y), *bottom_z) = ((a[0], a[1]), (b[0], b[1]), Height::fixed(floor));
    }
    e.entity_view(world).set(op);
}

fn generated(world: &World, h: &mut History) -> bool {
    GenerateOperation::new(world, "Slot").map(|cmd| h.execute(world, cmd)).is_ok()
}

fn raw_stock_only(world: &World, h: &mut History) {
    if let Ok(mark) = SetStockSourceOnly::new(world, true) {
        h.execute(world, mark);
    }
}

/// A job: the cut, one or two fixtures of Setup2, and the step that brings each one there. The text
/// says what it is.
fn job(r: &mut Random) -> Option<(World, History, String)> {
    let (world, mut h) = casting();
    let mut said = String::new();
    let kind = [OpType::Slot, OpType::Slot, OpType::Slot, OpType::Face, OpType::Pocket, OpType::Contour][r.below(6)];
    // The stock reaches from X-50 to X50 and from Y-30 to Y30, so some cuts run out of it.
    let (cx, cy, long, way) = (r.from(-56.0, 56.0), r.from(-34.0, 34.0), r.from(2.0, 10.0), r.from(0.0, 3.0));
    let ends = ([cx - long * way.cos(), cy - long * way.sin()], [cx + long * way.cos(), cy + long * way.sin()]);
    let floor = r.from(5.2, 9.0);
    if kind == OpType::Slot {
        slot_to(&world, ends, floor);
    } else {
        typed_heights(&world, kind);
    }
    let on_part = r.below(3) == 0;
    if on_part {
        source(&world, "part");
    }
    said += &format!("{kind:?} {ends:.2?} to Z{floor:.2}, on the part={on_part}");
    if r.below(8) == 0 {
        let deg = [90.0, 180.0, 37.0][r.below(3)];
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, deg]).ok()?);
        said += &format!(", Setup1 turned by {deg}");
    } else if r.below(8) == 0 {
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: r.from(10.0, 40.0) };
        said += &format!(", {kind:?}");
        h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Slot".into()]).ok()?);
    }
    if r.below(3) == 0 {
        // The path is there before the fixture, and it can get old.
        raw_stock_only(&world, &mut h);
        generated(&world, &mut h);
        said += ", generated first";
    }
    for i in 0..1 + r.below(2) {
        said += &format!("; {}", fixture(r, &world, &mut h, i, (cx, cy))?);
    }
    if kind == OpType::Slot && r.below(5) == 0 {
        slot_to(&world, ends, floor - 0.2);
        said += "; then 0.2 mm deeper";
    }
    Some((world, h, said))
}

/// One fixture of Setup2, by a random step. It is often near the cut.
fn fixture(r: &mut Random, world: &World, h: &mut History, i: usize, (cx, cy): (f64, f64)) -> Option<String> {
    let name = format!("Jaw {i}");
    let (dx, dy, dz) = (r.from(3.0, 24.0), r.from(3.0, 24.0), r.from(4.0, 20.0));
    let top = if r.below(8) == 0 { r.from(30.0, 90.0) } else { r.from(4.0, 26.0) };
    let deg = [0.0, 0.0, r.from(0.0, 90.0)][r.below(3)];
    let near = [6.0, 14.0, 30.0, 80.0][r.below(4)];
    let mut x = cx + r.from(-near, near);
    let mut y = cy + r.from(-near, near);
    if r.below(5) == 0 {
        // Against a side of the stock, and not in it.
        (x, y) = if r.below(2) == 0 { (50.0 + dx / 2.0, y) } else { (x, 30.0 + dy / 2.0) };
    }
    let place = Point3::new(x, y, top - dz / 2.0);
    let shape = |grow: f64| match i32::try_from(near as usize + i).unwrap_or(0) % 3 {
        0 => turned(bar(dx / 2.0 + grow, dz), deg, place),
        _ => turned(block(dx + grow, dy, dz), deg, place),
    };
    let mesh = |t: Vec<Triangle>| ImportModel::from_mesh(&name, Mesh::from_facets(t));
    let away = |t: Vec<Triangle>| turned(t, 0.0, Point3::new(500.0, 400.0, 0.0));
    let to = |x: f64, y: f64, z: f64| Location { pos: Point3::new(x, y, z), ..Default::default() };
    let what = match r.below(12) {
        0 | 1 => {
            h.execute(world, ImportFixture::new(world, mesh(shape(0.0)), Some("Setup2")).ok()?);
            "import"
        }
        2 => {
            h.execute(world, mesh(shape(0.0)));
            h.execute(world, TagFixture::new(world, &name, Some("Setup2")).ok()?);
            "tag"
        }
        3 => {
            h.execute(world, mesh(shape(0.0)));
            h.execute(world, TagFixture::new(world, &name, Some("Setup1")).ok()?);
            h.execute(world, TagFixture::new(world, &name, Some("Setup2")).ok()?);
            "tag of Setup1, then of Setup2"
        }
        4 => {
            h.execute(world, ImportFixture::new(world, mesh(shape(0.0)), Some("Setup1")).ok()?);
            import_over(world, h, &name, shape(0.5));
            "import of another shape and another setup"
        }
        5 => {
            h.execute(world, ImportFixture::new(world, mesh(away(shape(0.0))), Some("Setup2")).ok()?);
            h.execute(world, MoveFixture::new(world, &name, to(-500.0, -400.0, 0.0)).ok()?);
            "move"
        }
        6 => {
            h.execute(world, ImportFixture::new(world, mesh(away(shape(0.0))), Some("Setup2")).ok()?);
            h.execute(world, camcraft_app::commands::UpdateModel::new(world, &name, Mesh::from_facets(shape(0.0))).ok()?);
            "new version"
        }
        7 => {
            h.execute(world, ImportFixture::new(world, mesh(shape(0.0)), Some("Setup2")).ok()?);
            h.execute(world, MoveModel::new(world, "blank", to(r.from(-40.0, 40.0), 0.0, 0.0)).ok()?);
            "the casting moves"
        }
        8 => {
            h.execute(world, ImportFixture::new(world, mesh(shape(0.0)), Some("Setup2")).ok()?);
            let long = r.from(60.0, 180.0);
            h.execute(world, SetStock::new(world, StockShape::Box { dx: long, dy: 60.0, dz: 20.0 }, to(0.0, 0.0, -10.0)).ok()?);
            if let Ok(gone) = DeleteEntity::new(world, "blank") {
                h.execute(world, gone);
            }
            "a new stock"
        }
        9 => {
            h.execute(world, SetOperationSetup::new(world, "Slot", Some("Setup2")).ok()?);
            h.execute(world, ImportFixture::new(world, mesh(shape(0.0)), Some("Setup2")).ok()?);
            h.execute(world, SetOperationSetup::new(world, "Slot", Some("Setup1")).ok()?);
            "the operation comes"
        }
        n => {
            let far = Point3::new(700.0, 700.0, 0.0);
            let body = if n == 10 { insert_vise_in(world, h, "Setup2", far) } else { insert_plate_in(world, h, "Setup2", far) };
            let e = model::find_by_name(world, &body)?;
            let high = model::facets_of(world, &e)?.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
            let pos = to(x + r.from(-160.0, 160.0), y + r.from(-160.0, 160.0), top.min(20.0) - high);
            h.execute(world, MoveFixture::new(world, &body, pos).ok()?);
            return Some(format!("{body} at {:.2?}", [pos.pos.x, pos.pos.y, pos.pos.z]));
        }
    };
    Some(format!("{name} ({what}): {dx:.2} x {dy:.2} x {dz:.2} at {:.2?}, turned by {deg:.1}", [place.x, place.y, place.z]))
}

/// The points of the path, 0.2 mm apart, at each copy of the pattern.
fn points(world: &World) -> Vec<Point3> {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    let Some(tp) = model::toolpath_of(world, &e) else { return Vec::new() };
    let mut out = Vec::new();
    for m in &tp.path.moves {
        assert!(m.axis.is_none_or(|a| a[2] > 0.999_999), "the judge reads an upright tool");
        let (a, b) = (m.from, m.to);
        let mut put = |long: f64, at: &dyn Fn(f64) -> (f64, f64)| {
            let steps = (long.hypot(b.z - a.z) / 0.2).ceil().max(1.0) as usize;
            out.extend((0..=steps).map(|i| {
                let t = i as f64 / steps as f64;
                let (x, y) = at(t);
                Point3::new(x, y, a.z + (b.z - a.z) * t)
            }));
        };
        match m.arc {
            None => put((b.x - a.x).hypot(b.y - a.y), &|t| (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)),
            Some(arc) => {
                let c = arc.center;
                let (from, end) = ((a.y - c.y).atan2(a.x - c.x), (b.y - c.y).atan2(b.x - c.x));
                let turn = std::f64::consts::TAU;
                let sweep = if arc.ccw { (end - from).rem_euclid(turn) } else { -(from - end).rem_euclid(turn) };
                let r = (a.x - c.x).hypot(a.y - c.y);
                put(r * sweep.abs(), &|t| (c.x + r * (from + sweep * t).cos(), c.y + r * (from + sweep * t).sin()));
            }
        }
    }
    let folders = camcraft_app::pattern_folder::folders(world).into_iter();
    let copies: Vec<f64> = folders.filter_map(|(_, d)| if let PatternKind::Linear { spacing, .. } = d.kind { Some(spacing) } else { None }).collect();
    let moved: Vec<Point3> = copies.iter().flat_map(|s| out.iter().map(move |p| Point3::new(p.x + s, p.y, p.z))).collect();
    out.extend(moved);
    out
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

/// Does the tool go through a fixture of Setup2? None: too near to say.
fn strikes(world: &World) -> Option<bool> {
    let op = model::operation_of(world, &model::find_by_name(world, "Slot")?)?;
    let tool = model::tool_of(world, &model::find_by_name(world, &op.tool)?)?;
    let shank = tool.flute_len + tool.shank_len;
    let bands = [(0.0, tool.flute_len, tool.diameter / 2.0), (tool.flute_len, shank, tool.shank_d / 2.0), (shank, shank + tool.holder_len, tool.holder_d / 2.0)];
    let path = points(world);
    let mut near = false;
    for (_, e) in model::model_entities(world) {
        if camcraft_app::fixture::def_of(world, &e).is_none_or(|d| d.setup.as_deref() != Some("Setup2")) {
            continue;
        }
        // No step turns a fixture, so its place is a shift.
        let at = model::transform_of(world, &e).unwrap_or_default();
        assert!(at.rot[3].abs() > 0.999_999, "no fixture is turned");
        let tris: Vec<[Point3; 3]> =
            model::facets_of(world, &e)?.iter().map(|t| [t.a, t.b, t.c].map(|p| Point3::new(p.x + at.pos.x, p.y + at.pos.y, p.z + at.pos.z))).collect();
        for t in &tris {
            let side = |of: fn(&Point3) -> f64| t.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
            let (sx, sy, sz) = (side(|p| p.x), side(|p| p.y), side(|p| p.z));
            for p in &path {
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

/// The counts, and the jobs that are not right.
#[derive(Default)]
struct Counts {
    /// By the judge (through a fixture, clear), then: posts, a question, a note only, another refusal.
    end: [[usize; 4]; 2],
    /// The user confirms each note, and answers no question: the program posts through a fixture.
    after_review: usize,
    near: usize,
    not_made: usize,
    wrong: Vec<String>,
    needless: Vec<String>,
}

fn read(seed: u64, all: &mut Counts) {
    let mut r = Random(seed);
    let Some((world, mut h, said)) = job(&mut r) else {
        all.not_made += 1;
        return;
    };
    raw_stock_only(&world, &mut h);
    if !generated(&world, &mut h) {
        all.not_made += 1;
        return;
    }
    let post = |w: &World| posting::post_setup_unwritten(w).map(|p| p.program.len()).map_err(|e| e.to_string());
    let end = post(&world);
    let noted = !review_notes(&world, &model::find_by_name(&world, "Slot").expect("the operation")).is_empty();
    let Some(hit) = strikes(&world) else {
        all.near += 1;
        return;
    };
    let how = match &end {
        Ok(_) => 0,
        Err(why) if why.contains(QUESTION) => 1,
        Err(_) if noted => 2,
        Err(_) => 3,
    };
    all.end[usize::from(!hit)][how] += 1;
    let line = format!("job {seed}: {said}: {:?}", end.as_ref().map_err(|why| why.chars().take(300).collect::<String>()));
    if hit && how == 0 {
        all.wrong.push(line.clone());
    }
    if !hit && how != 0 {
        all.needless.push(line);
    }
    if noted {
        h.execute(&world, MarkOperationReviewed::new(&world, "Slot").expect("review"));
        all.after_review += usize::from(hit && post(&world).is_ok());
    }
}

#[test]
fn no_random_job_posts_through_a_fixture_of_another_setup_with_no_word() {
    let jobs: u64 = std::env::var("CAMCRAFT_RANDOM_JOBS").ok().and_then(|n| n.parse().ok()).unwrap_or(40);
    const LANES: u64 = 4;
    let lane = |k: u64| {
        let mut all = Counts::default();
        (0..jobs).filter(|i| i % LANES == k).for_each(|i| read(10_170_000 + i * 7919, &mut all));
        all
    };
    let mut all = Counts::default();
    std::thread::scope(|s| {
        let lanes: Vec<_> = (0..LANES).map(|k| s.spawn(move || lane(k))).collect();
        for one in lanes {
            let one = one.join().expect("a lane");
            (0..2).for_each(|a| (0..4).for_each(|b| all.end[a][b] += one.end[a][b]));
            all.after_review += one.after_review;
            all.near += one.near;
            all.not_made += one.not_made;
            all.wrong.extend(one.wrong);
            all.needless.extend(one.needless);
        }
    });
    println!("{jobs} jobs; [posts, question, note only, another refusal]: through a fixture {:?}, clear {:?}", all.end[0], all.end[1]);
    println!("post through a fixture after the review of the notes: {}; too near to say {}; not made {}", all.after_review, all.near, all.not_made);
    println!("needless: {}\n{}", all.needless.len(), all.needless.join("\n"));
    assert!(all.end[0][1] + all.end[1][0] > 0, "the jobs say something");
    assert!(all.wrong.is_empty() && all.after_review == 0, "{} post with no word:\n{}", all.wrong.len(), all.wrong.join("\n"));
}
