//! #10170: random jobs with fixtures of another setup, against a judge of our own. No program
//! posts with no question while the tool goes through such a fixture, and the question holds no
//! clear program. The judge reads the posted program, with the moves between the cuts
//! (`posted_moves`). The default count is small; `cargo --config "env.CAMCRAFT_RANDOM_JOBS='1600'"`
//! reads more, and it prints the counts.
//! Provenance: our own jobs, over the job of `turn_fixture_casting`.
use super::between_cuts::{post, select};
use super::import_into_casting::{source, typed_heights};
use super::posted_moves::strikes;
use super::turn_fixture_casting::casting;
use super::version_into_casting::{import_over, insert_plate_in, insert_vise_in};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::{
    ConfirmFixturesOff, CreatePatternFolder, DeleteEntity, ImportFixture, MarkOperationReviewed, MoveFixture, MoveModel, SetOperationSetup, SetStockSourceOnly, TagFixture,
};
use camcraft_app::commands::turn_places::review_notes;
use camcraft_app::fixture_elsewhere::questions;
use camcraft_app::schema::{PatternKind, PatternOrder};

const QUESTION: &str = "Are they all off the machine";
/// The tools of the further cuts, with the width of a slot for each.
const TOOLS: [(&str, f64); 2] = [("EM-0400-2FL", 6.0), ("EM-1000-4FL", 12.0)];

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

fn names(world: &World) -> Vec<String> {
    camcraft_app::setup::operation_order(world).into_iter().map(|(name, _)| name).collect()
}

/// One or two further slots, and often a folder with copies of all the cuts. The middle of two cuts
/// that follow each other, or None.
fn more_cuts(r: &mut Random, world: &World, h: &mut History, first: (f64, f64), said: &mut String) -> Option<(f64, f64)> {
    let clear = |r: &mut Random| r.from(18.0, 45.0);
    let e = model::find_by_name(world, "Slot")?;
    let mut op = model::operation_of(world, &e)?;
    if let OpParams::Slot { clearance_z, retract_z, .. } = &mut op.params {
        (*clearance_z, *retract_z) = (Height::fixed(clear(r)), Some(Height::fixed(12.0)));
    }
    let mut params = retype_params(&op.params, OpType::Slot as usize);
    e.entity_view(world).set(op);
    let (mut members, mut at, mut middle) = (vec!["Slot".to_owned()], first, None);
    for i in 0..r.below(3) {
        let (tool, wide) = TOOLS[r.below(2)];
        if model::find_by_name(world, tool).is_none() {
            let def = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t)?;
            h.execute(world, AddTool::new(world, tool, def).ok()?);
        }
        let (x, y, high) = (r.from(-44.0, 44.0), r.from(-20.0, 20.0), clear(r));
        let OpParams::Slot { a, b, width, top_z, bottom_z, clearance_z, retract_z, .. } = &mut params else { return None };
        ((a.x, a.y), (b.x, b.y), *width) = ((x - 5.0, y), (x + 5.0, y), wide);
        (*top_z, *bottom_z, *clearance_z, *retract_z) = (Height::fixed(10.0), Height::fixed(r.from(5.2, 9.0)), Height::fixed(high), Some(Height::fixed(12.0)));
        let name = format!("Slot {}", i + 2);
        h.execute(world, CreateOperation::new(world, &name, tool, SrcRef::Stock, params.clone()).ok()?);
        *said += &format!(", {name} at {x:.2} {y:.2} with {tool}, clearance {high:.2}");
        middle = Some((f64::midpoint(at.0, x), f64::midpoint(at.1, y)));
        (at, members) = ((x, y), [members, vec![name]].concat());
    }
    if members.len() == 1 || r.below(2) == 0 {
        let (order, spacing, count) = ([PatternOrder::ByTool, PatternOrder::ByPart][r.below(2)], r.from(24.0, 80.0), 2 + u32::from(r.below(3) == 0));
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing };
        *said += &format!(", {kind:?} {order:?}");
        h.execute(world, CreatePatternFolder::new(world, &kind, order, &members).ok()?);
        middle = middle.filter(|_| r.below(2) == 0).or(Some((at.0 + spacing / 2.0, at.1)));
    }
    middle
}

fn generated(world: &World, h: &mut History) -> bool {
    names(world).iter().all(|name| GenerateOperation::new(world, name).map(|cmd| h.execute(world, cmd)).is_ok())
}

fn raw_stock_only(world: &World, h: &mut History) {
    if let Ok(mark) = SetStockSourceOnly::new(world, true) {
        h.execute(world, mark);
    }
}

/// A job: the cut, one or two fixtures of Setup2, and the step that brings each one there. The text
/// says what it is, and the flag that a fixture stands between two cuts.
fn job(r: &mut Random) -> Option<(World, History, String, bool)> {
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
    }
    let middle = if r.below(2) == 0 { more_cuts(r, &world, &mut h, (cx, cy), &mut said) } else { None };
    let name = ["Fanuc", "Haas", "LinuxCNC", "Mach4"][r.below(4)];
    select(&world, &mut h, name);
    said += &format!(", {name}");
    if r.below(3) == 0 {
        // The path is there before the fixture, and it can get old.
        raw_stock_only(&world, &mut h);
        generated(&world, &mut h);
        said += ", generated first";
    }
    for i in 0..1 + r.below(2) {
        let between = middle.filter(|_| i == 0);
        said += &format!("; {}", fixture(r, &world, &mut h, i, between.unwrap_or((cx, cy)), between.is_some())?);
    }
    if kind == OpType::Slot && r.below(5) == 0 {
        slot_to(&world, ends, floor - 0.2);
        said += "; then 0.2 mm deeper";
    }
    Some((world, h, said, middle.is_some()))
}

/// One fixture of Setup2, by a random step. It is often near this point; `high`: it can reach over
/// the clearance height.
fn fixture(r: &mut Random, world: &World, h: &mut History, i: usize, (cx, cy): (f64, f64), high: bool) -> Option<String> {
    let name = format!("Jaw {i}");
    let (dx, dy, dz) = (r.from(3.0, 24.0), r.from(3.0, 24.0), r.from(4.0, 20.0));
    let top = if high { r.from(12.0, 60.0) } else if r.below(8) == 0 { r.from(30.0, 90.0) } else { r.from(4.0, 26.0) };
    let deg = [0.0, 0.0, r.from(0.0, 90.0)][r.below(3)];
    let near = if high { 6.0 } else { [6.0, 14.0, 30.0, 80.0][r.below(4)] };
    let mut x = cx + r.from(-near, near);
    let mut y = cy + r.from(-near, near);
    if !high && r.below(5) == 0 {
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

/// The jobs by the judge (through a fixture, clear) and the first answer of the post: it posts, a
/// question, a note only, another refusal.
type Table = [[usize; 4]; 2];

/// The person marks each note as read.
fn read_the_notes(world: &World, h: &mut History) {
    for name in names(world) {
        if !review_notes(world, &model::find_by_name(world, &name).expect("the operation")).is_empty() {
            h.execute(world, MarkOperationReviewed::new(world, &name).expect("review"));
        }
    }
}

/// The person says yes to each question that waits. Was there one?
fn yes_to_all(world: &World, h: &mut History) -> bool {
    let waits: Vec<String> = questions(world).into_iter().filter(|q| !q.answered).filter_map(|q| q.setup).collect();
    waits.iter().for_each(|setup| h.execute(world, ConfirmFixturesOff::yes(world, setup).expect("a question that waits")));
    !waits.is_empty()
}

/// The counts, and the jobs that are not right.
#[derive(Default)]
struct Counts {
    end: Table,
    /// The same for the jobs with a fixture between two cuts or copies.
    between: Table,
    /// Too near to say; no job or no path; no program after each answer.
    left_out: [usize; 3],
    /// The program goes through a fixture, and it posts with no word, or after the notes only.
    wrong: Vec<String>,
    /// The program is clear, and the question holds it.
    needless: Vec<String>,
}

fn add(to: &mut Table, more: Table) {
    (0..2).for_each(|a| (0..4).for_each(|b| to[a][b] += more[a][b]));
}

fn read(seed: u64, all: &mut Counts) {
    let mut r = Random(seed);
    let made = job(&mut r).and_then(|(world, mut h, said, between)| {
        raw_stock_only(&world, &mut h);
        generated(&world, &mut h).then_some((world, h, said, between))
    });
    let Some((world, mut h, said, between)) = made else {
        all.left_out[1] += 1;
        return;
    };
    let noted = names(&world).iter().any(|n| !review_notes(&world, &model::find_by_name(&world, n).expect("the operation")).is_empty());
    let first = post(&world);
    read_the_notes(&world, &mut h);
    let after_notes = post(&world);
    let waits = yes_to_all(&world, &mut h);
    let Ok(program) = post(&world) else {
        all.left_out[2] += 1;
        return;
    };
    let Some(hit) = strikes(&world, &program) else {
        all.left_out[0] += 1;
        return;
    };
    let how = match &first {
        Ok(_) => 0,
        Err(why) if why.contains(QUESTION) => 1,
        Err(_) if noted => 2,
        Err(_) => 3,
    };
    let mut one = Table::default();
    one[usize::from(!hit)][how] = 1;
    add(&mut all.end, one);
    if between {
        add(&mut all.between, one);
    }
    if hit && (first.is_ok() || after_notes.is_ok()) {
        all.wrong.push(format!("job {seed}: {said}"));
    }
    if !hit && waits {
        all.needless.push(format!("job {seed}: {said}"));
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
            add(&mut all.end, one.end);
            add(&mut all.between, one.between);
            (0..3).for_each(|i| all.left_out[i] += one.left_out[i]);
            all.wrong.extend(one.wrong);
            all.needless.extend(one.needless);
        }
    });
    println!("{jobs} jobs; [posts, question, note only, another refusal]: through a fixture {:?}, clear {:?}", all.end[0], all.end[1]);
    println!("of these with a fixture between two cuts: through a fixture {:?}, clear {:?}", all.between[0], all.between[1]);
    println!("too near to say, not made, no program after each answer: {:?}", all.left_out);
    println!("through a fixture with no question: {}\n{}", all.wrong.len(), all.wrong.join("\n"));
    println!("clear, and held by the question: {}\n{}", all.needless.len(), all.needless.join("\n"));
    assert!(all.end[0][1] > 0 && all.end[1][0] > 0, "the jobs say something");
    assert!(all.wrong.is_empty() && all.needless.is_empty(), "{} go through a fixture with no question, {} are held and clear", all.wrong.len(), all.needless.len());
}
