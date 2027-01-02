//! #10159: operations whose contours can need different sides, and a person who does what the text of a
//! refusal says, until the job posts. For the 2D Contour, 2D Chamfer, Plasma Profile and Laser Profile
//! suites. The person knows which contour is a hole and which one is a frame. All else comes from the
//! text. So a text that names a side for one contour, and gives it to an other one too, makes a wrong cut
//! here, and a text that does not help makes a loop.
//! Provenance: our own made-up drawings in public ASCII DXF group codes.

#![allow(dead_code)] // each test binary uses part of it

use super::layouts::{Form, Shape, HOLES_OR_PARTS};
use super::open_contours::{circle, drawing, sides};
use camcraft_app::machining2d::Side;
use camcraft_app::operation::{FeatureSel, GeoSel};
use flecs_ecs::prelude::World;

/// One job. A shape on the layer `frame` is a sheet frame.
pub struct Job {
    pub tag: &'static str,
    /// Each contour with its drawing.
    pub drawn: Vec<(&'static str, Shape)>,
    /// What the one operation of the person cuts, in the order of the picks.
    pub picks: Vec<usize>,
    /// If Auto knows each side.
    pub sure: bool,
}

/// One operation of the person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Op {
    pub picks: Vec<usize>,
    /// The Side of the operation; `None` is Auto.
    pub side: Option<Side>,
    /// The sides in Per-chain overrides.
    pub rows: Vec<(usize, Side)>,
}

const FIRST: &str = "plate";

fn rect(layer: &'static str, r: [f64; 4]) -> Shape {
    Shape { layer, form: Form::Rect(r) }
}

fn ring(layer: &'static str, c: [f64; 3]) -> Shape {
    Shape { layer, form: Form::Ring(c) }
}

/// The plate at `place`, and its hole.
fn plate(place: usize) -> [Shape; 2] {
    let x = 10.0 + 62.0 * place as f64;
    [rect("cut", [x, 10.0, x + 50.0, 90.0]), ring("holes", [x + 25.0, 35.0, 10.0])]
}

/// The second hole of the plate at `place`.
fn hole(place: usize) -> Shape {
    ring("holes", [35.0 + 62.0 * place as f64, 68.0, 8.0])
}

pub fn jobs() -> Vec<Job> {
    let one = |tag, shapes: Vec<Shape>, picks: &[usize]| Job { tag, drawn: shapes.into_iter().map(|s| (FIRST, s)).collect(), picks: picks.to_vec(), sure: false };
    let [a, b, c] = [plate(0), plate(1), plate(2)];
    let framed = || [rect("frame", [84.0, 4.0, 190.0, 96.0]), rect("cut", [100.0, 20.0, 170.0, 80.0]), ring("holes", [135.0, 50.0, 10.0])];
    vec![
        // The finding: https://github.com/NeoTech/Camcraft/pull/10377#issuecomment-8294904664
        one("plate 1 whole, the hole of plate 2", vec![a[0], a[1], b[0], b[1]], &[0, 1, 3]),
        one("the hole of plate 2 is picked first", vec![a[0], a[1], b[0], b[1]], &[3, 1, 0]),
        one("the same with two holes", vec![a[0], a[1], hole(0), b[0], b[1], hole(1)], &[0, 1, 2, 4, 5]),
        one("a plate in a frame", framed().to_vec(), &[1, 2]),
        one("the hole first, in a frame", framed().to_vec(), &[2, 1]),
        one("three plates, one whole", vec![a[0], a[1], b[0], b[1], c[0], c[1]], &[0, 1, 3, 5]),
        one("plate 1 whole, and a plate in a frame", [&a[..], &framed()].concat(), &[0, 1, 3, 4]),
        one("a hole alone, and a part in a frame", [&a[..], &framed()[..2]].concat(), &[1, 3]),
        one("a window and its island, without the plate", vec![rect("cut", [20.0, 20.0, 180.0, 120.0]), rect("holes", [60.0, 40.0, 140.0, 100.0]), ring("stays", [100.0, 70.0, 12.0])], &[1, 2]),
        one("the holes of two plates", vec![a[0], a[1], b[0], b[1]], &[1, 3]),
        Job { tag: "two drawings, one whole", drawn: vec![(FIRST, a[0]), (FIRST, a[1]), ("second", b[0]), ("second", b[1])], picks: vec![0, 1, 3], sure: false },
        one("the island first, without the plate", vec![rect("cut", [20.0, 20.0, 180.0, 120.0]), rect("holes", [60.0, 40.0, 140.0, 100.0]), ring("stays", [100.0, 70.0, 12.0])], &[2, 1]),
        one("plate 1 whole, a hole alone, and a part in a frame", [&a[..], &[rect("cut", [10.0, 120.0, 60.0, 200.0]), ring("holes", [35.0, 160.0, 10.0])], &framed()[..2]].concat(), &[0, 1, 3, 5]),
        // The other way round: nothing that is not cut stands round a pick.
        Job { sure: true, ..one("plate 1 whole, the outline of plate 2", vec![a[0], a[1], b[0], b[1]], &[0, 1, 2]) },
    ]
}

/// A bezel with a wall of 0.5 mm: its two edges are as near to each other as an outline that is drawn twice.
pub fn thin_ring() -> Job {
    let edges = [rect("cut", [40.0, 40.0, 140.0, 100.0]), rect("holes", [40.5, 40.5, 139.5, 99.5])];
    Job { tag: "a thin ring", drawn: edges.map(|s| (FIRST, s)).to_vec(), picks: vec![0, 1], sure: false }
}

impl Job {
    /// Its drawings, by profile. The contours `out` are taken out of them.
    pub fn drawings(&self, out: &[usize]) -> Vec<(&'static str, String)> {
        let of = |name: &str| {
            let here = self.drawn.iter().enumerate().filter(|(i, d)| d.0 == name && !out.contains(i));
            drawing(&here.map(|(_, (_, s))| match s.form { Form::Ring(c) => circle(s.layer, c), Form::Rect(r) => sides(s.layer, r, 0.0) }).collect::<String>())
        };
        let mut names = vec![FIRST];
        names.extend(self.drawn.iter().map(|d| d.0).find(|n| *n != FIRST));
        names.into_iter().map(|n| (n, of(n))).collect()
    }

    pub fn shapes(&self, of: &[usize]) -> Vec<Shape> {
        of.iter().map(|i| self.drawn[*i].1).collect()
    }

    /// The contours that are not in `of`, without the frames: a cut keeps away from them.
    pub fn others(&self, of: &[usize]) -> Vec<Shape> {
        let other = self.drawn.iter().enumerate().filter(|(i, (_, s))| !of.contains(i) && s.layer != "frame");
        other.map(|(_, (_, s))| *s).collect()
    }

    fn right(&self, i: usize) -> Side {
        if self.drawn[i].1.layer == "holes" { Side::Inside } else { Side::Outside }
    }

    /// The pick of contour `i`, and its number in the label "Closed loop <number>".
    pub fn pick(&self, world: &World, i: usize) -> (GeoSel, usize) {
        let (name, shape) = self.drawn[i];
        let [x, y, u, v] = match shape.form { Form::Ring([x, y, r]) => [x - r, y - r, x + r, y + r], Form::Rect(r) => r };
        let (_, sketch) = camcraft_app::sketch::find(world, name).expect("the profile");
        let chains = sketch.data.chains();
        let here = |c: &&camcraft_app::geometry::sketch_chains::ClosedChain| {
            c.layer == shape.layer && chains.find(c.id).and_then(|c| c.bounds()).is_some_and(|(lo, hi)| {
                [lo.x - x, lo.y - y, hi.x - u, hi.y - v].iter().all(|d| d.abs() < 0.01)
            })
        };
        let id = chains.closed.iter().find(here).expect("the contour").id;
        (GeoSel { entity: name.into(), feature: FeatureSel::SketchChain(id) }, chains.index_of(id).expect("its number"))
    }

    fn numbers(&self) -> Vec<usize> {
        use camcraft_app::commands::{Command, DxfOptions, ImportDxf, SetStock};
        let world = camcraft_app::world::new_world();
        let stock = camcraft_app::stock::StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 };
        SetStock::new(&world, stock, camcraft_app::schema::Location::default()).expect("stock").apply(&world);
        for (name, dxf) in self.drawings(&[]) {
            ImportDxf::from_bytes(&world, None, &format!("{name}.dxf"), dxf.as_bytes(), &DxfOptions::default()).expect("dxf").apply(&world);
        }
        (0..self.drawn.len()).map(|i| self.pick(&world, i).1).collect()
    }

    /// The contours of `of` that `names` names: parts with "; " between them, each one a layer or some numbers.
    fn named(&self, names: &str, of: &[usize]) -> Vec<usize> {
        let numbers = self.numbers();
        let quoted = |s: &str, after: &str| s.split_once(after).and_then(|(_, t)| t.split_once('\'')).map(|(name, _)| name.to_owned());
        let mut found = Vec::new();
        for part in names.split("; ") {
            let profile = quoted(part, " of '").unwrap_or_else(|| panic!("no drawing in '{part}'"));
            let here: Vec<usize> = of.iter().copied().filter(|i| self.drawn[*i].0 == profile).collect();
            if let Some(layer) = quoted(part, "each picked contour on layer '") {
                found.extend(here.into_iter().filter(|i| self.drawn[*i].1.layer == layer));
                continue;
            }
            let (_, list) = part.split_once("losed loop").unwrap_or_else(|| panic!("no contour in '{part}'"));
            let (list, _) = list.trim_start_matches('s').split_once('(').expect("the layer comes after the numbers");
            for piece in list.trim().split(", ") {
                let ends: Vec<usize> = piece.split(" to ").map(|n| n.parse().unwrap_or_else(|_| panic!("'{piece}' in '{part}'"))).collect();
                found.extend(here.iter().copied().filter(|i| (ends[0]..=ends[ends.len() - 1]).contains(&numbers[*i])));
            }
        }
        assert!(!found.is_empty(), "'{names}' names no contour of {of:?}");
        found
    }

    /// The side that the person gives to all of `about`; `None` when they need two.
    fn one_side(&self, about: &[usize]) -> Option<Side> {
        let first = self.right(about[0]);
        about.iter().all(|i| self.right(*i) == first).then_some(first)
    }

    /// The contour that the text starts with.
    fn head(&self, text: &str, of: &[usize]) -> usize {
        let (at, _) = text.split_once("': cannot determine").expect("the text names a contour");
        let at = &at[at.rfind("Closed loop").expect("a closed loop")..];
        self.named(&format!("{at}'"), of)[0]
    }

    /// What the person makes of `op` after the text of a 2D Contour or a 2D Chamfer.
    fn obey_side(&self, op: &Op, text: &str) -> Vec<Op> {
        let plain = |picks: Vec<usize>, side| Op { picks, side, rows: Vec::new() };
        if !text.contains("Operation 1: ") {
            // A text that does not say which contours get the Side speaks of the one that it names.
            let about = if text.contains("goes to each contour that the operation cuts") { op.picks.clone() } else { vec![self.head(text, &op.picks)] };
            assert!(text.contains("set Side to Inside") && text.contains("set Side to Outside"), "{}: {text}", self.tag);
            if let Some(side) = self.one_side(&about) {
                return vec![plain(op.picks.clone(), Some(side))];
            }
            assert!(text.contains("If there are both, use two operations, one for each Side."), "{}: {text}", self.tag);
            let of = |side| plain(op.picks.iter().copied().filter(|i| self.right(*i) == side).collect(), Some(side));
            return vec![of(Side::Inside), of(Side::Outside)];
        }
        assert!(text.contains("if all of its contours are holes, set Side to Inside. If all of them are parts or islands, set Side to Outside. If there are both, make two operations of it, one for each Side."), "{}: {text}", self.tag);
        let mut left = op.picks.clone();
        let mut ops = Vec::new();
        for n in 1.. {
            let Some((_, rest)) = text.split_once(&format!("Operation {n}: ")) else { break };
            if rest.starts_with("all the rest of this operation, with Side on Auto") {
                assert!(!left.is_empty(), "{}: nothing is the rest: {text}", self.tag);
                ops.push(plain(std::mem::take(&mut left), None));
                break;
            }
            let names = rest.split_once(". ").expect("a full stop after the names").0;
            let picks = self.named(names, &op.picks);
            assert!(picks.iter().all(|i| left.contains(i)), "{}: a contour is in two operations: {text}", self.tag);
            left.retain(|i| !picks.contains(i));
            for side in [Side::Inside, Side::Outside] {
                let these: Vec<usize> = picks.iter().copied().filter(|i| self.right(*i) == side).collect();
                if !these.is_empty() {
                    ops.push(plain(these, Some(side)));
                }
            }
        }
        assert!(left.is_empty(), "{}: {left:?} are in no operation: {text}", self.tag);
        ops
    }

    /// The same for a Plasma Profile, which has a side for each chain.
    fn obey_rows(&self, op: &Op, text: &str) -> Vec<Op> {
        let rows = match text.split_once("In Per-chain overrides, set the side of ").and_then(|(_, t)| t.split_once(": Inside for each one that is a hole, and Outside for each one that is a part or an island.")) {
            Some((names, _)) => self.named(names, &op.picks).into_iter().map(|i| (i, self.right(i))).collect(),
            None => {
                assert!(text.contains("set each Side to Inside"), "{}: {text}", self.tag);
                let side = self.right(self.head(text, &op.picks));
                op.picks.iter().map(|i| (*i, side)).collect()
            }
        };
        vec![Op { rows, ..op.clone() }]
    }

    /// The same for a Laser Profile, which has no side. `out` are the contours that go out of the drawing.
    fn obey_picks(&self, op: &Op, text: &str, out: &mut Vec<usize>) -> Vec<Op> {
        let head = self.head(text, &op.picks);
        let (frames, more): (Vec<usize>, Vec<usize>) = self.round(head, &op.picks).into_iter().partition(|i| self.drawn[*i].1.layer == "frame");
        let pick = |more: Vec<usize>| vec![Op { picks: [op.picks.clone(), more].concat(), ..op.clone() }];
        if text.contains("Pick also each contour of a part that stands round them") {
            assert!(text.contains("A frame is no contour of a part: take each line of it out of the drawing."), "{}: {text}", self.tag);
            out.extend(frames);
            return pick(more);
        }
        if self.right(head) == Side::Inside {
            assert!(text.contains("If they are holes, pick each contour of the part round them too"), "{}: {text}", self.tag);
            return pick(more);
        }
        assert!(text.contains("If they are parts, take each contour round them out of the drawing."), "{}: {text}", self.tag);
        out.extend(frames.into_iter().chain(more));
        vec![op.clone()]
    }

    /// The contours round `i` that are not in `of`.
    fn round(&self, i: usize, of: &[usize]) -> Vec<usize> {
        let (name, inner) = self.drawn[i];
        let at = match inner.form { Form::Ring([x, y, r]) => [x + r, y], Form::Rect([x, y, ..]) => [x, y] };
        (0..self.drawn.len()).filter(|o| *o != i && !of.contains(o) && self.drawn[*o].0 == name && self.drawn[*o].1.off(at) < 0.0).collect()
    }
}

/// Which words an operation has for the question.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Side,
    Rows,
    Picks,
}

/// The person makes the one operation of `job`, and does what each text says. `run` makes the operations in
/// the drawing without the contours `out`: what is wrong with them and with their post, or the operation that asks,
/// and its text. It gives the texts, the operations at the end, and what is wrong with them.
pub fn follow(job: &Job, kind: Kind, run: impl Fn(&[Op], &[usize]) -> Result<Vec<String>, (usize, String)>) -> (Vec<String>, Vec<Op>, Vec<String>) {
    let (mut ops, mut out, mut texts) = (vec![Op { picks: job.picks.clone(), ..Op::default() }], Vec::new(), Vec::new());
    loop {
        let (i, text) = match run(&ops, &out) {
            Ok(wrong) => return (texts, ops, wrong),
            Err(asks) => asks,
        };
        if !text.contains(HOLES_OR_PARTS) {
            return (texts, ops, vec![format!("it is refused: {text}")]);
        }
        let op = ops.remove(i);
        let before = (op.clone(), out.len());
        let now = match kind {
            Kind::Side => job.obey_side(&op, &text),
            Kind::Rows => job.obey_rows(&op, &text),
            Kind::Picks => job.obey_picks(&op, &text, &mut out),
        };
        let stuck = now.len() == 1 && now[0] == before.0 && out.len() == before.1;
        ops.splice(i..i, now);
        texts.push(text);
        if stuck || texts.len() > 6 {
            return (texts, ops, vec!["the text leads to the same question again".into()]);
        }
    }
}

/// Follow each job. One line for each: how often it asks, and what the operations at the end cut wrong.
pub fn all_end_right(what: &str, kind: Kind, run: impl Fn(&Job, &[Op], &[usize]) -> Result<Vec<String>, (usize, String)>) {
    let mut bad = Vec::new();
    for job in jobs() {
        let (texts, ops, wrong) = follow(&job, kind, |ops, out| run(&job, ops, out));
        println!("{what} | {} | asks {} times | ends with {ops:?} | wrong: {wrong:?}", job.tag, texts.len());
        texts.iter().for_each(|t| println!("    {t}"));
        assert_eq!(texts.is_empty(), job.sure, "{what}, {}: it asks only when a side is not sure", job.tag);
        if !wrong.is_empty() {
            bad.push(format!("{what}, {}: {wrong:?}\n  the text: {}", job.tag, texts.join("\n  then: ")));
        }
    }
    assert!(bad.is_empty(), "a person who does what the text says gets a wrong part:\n{}", bad.join("\n"));
}
