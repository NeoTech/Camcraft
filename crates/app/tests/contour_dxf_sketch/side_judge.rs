//! #10159: random drawings against a judge. The judge knows the side of each contour because it drew
//! the part: an outline, a hole, an island that stays, a frame. It shares no code with the law and
//! reads no nesting. A side that the job does not ask about must be the side of the judge.
//!
//! Two kinds are counted apart, because the lines alone cannot say what they are. A frame that is
//! picked is an outline that the job cuts. A frame round outlines with nothing in them, with the whole
//! drawing taken, is the same drawing as a plate with holes.
//! Gate map: covers app::operation (dxf_sides, contour_sketch_pick), geometry::sketch_chains (turned).
//! Provenance: our own tests over our own made-up drawings.

use std::collections::BTreeMap;

use super::open_contours::{circle, drawing, lines};
use super::*;

/// A closed shape that the judge can make larger or smaller.
#[derive(Clone, Copy)]
enum Shape {
    Circle([f64; 3]),
    Box([f64; 4]),
    /// A box without its upper right quarter.
    Ell([f64; 4]),
}

impl Shape {
    /// The least X and Y.
    fn low(self) -> [f64; 2] {
        match self {
            Self::Circle([x, y, r]) => [x - r, y - r],
            Self::Box([x, y, ..]) | Self::Ell([x, y, ..]) => [x, y],
        }
    }

    fn grown(self, d: f64) -> Self {
        let wide = |[x, y, u, v]: [f64; 4]| [x - d, y - d, u + d, v + d];
        match self {
            Self::Circle([x, y, r]) => Self::Circle([x, y, r + d]),
            Self::Box(b) => Self::Box(wide(b)),
            Self::Ell(b) => Self::Ell(wide(b)),
        }
    }

    fn draw(self, layer: &str) -> String {
        match self {
            Self::Circle(c) => circle(layer, c),
            Self::Box([x, y, u, v]) => lines(layer, &[[x, y, u, y], [u, y, u, v], [u, v, x, v], [x, v, x, y]]),
            // The inner corner of a grown shape stands on the middle of the box, so its width stays even.
            Self::Ell([x, y, u, v]) => {
                let (a, b) = ((x + u) / 2.0, (y + v) / 2.0);
                lines(layer, &[[x, y, u, y], [u, y, u, b], [u, b, a, b], [a, b, a, v], [a, v, x, v], [x, v, x, y]])
            }
        }
    }
}

/// A contour of the judge. Its number is its layer.
struct Contour {
    shape: Shape,
    /// The side of the cut; `None` is a frame, which no cut of the part takes.
    outside: Option<bool>,
}

struct Sheet {
    all: Vec<Contour>,
    kind: String,
}

impl Sheet {
    /// The contours in the one frame, when each of them is an outline: then no line tells that frame
    /// from a plate with holes.
    fn like_a_plate(&self) -> Option<Vec<usize>> {
        let mut frames = self.all.iter().filter(|c| c.outside.is_none());
        let (Some(Contour { shape: Shape::Box([_, _, u, v]), .. }), None) = (frames.next(), frames.next()) else { return None };
        let held: Vec<usize> = (0..self.all.len())
            .filter(|&i| self.all[i].outside.is_some() && self.all[i].shape.low()[0] < *u && self.all[i].shape.low()[1] < *v)
            .collect();
        held.iter().all(|&i| self.all[i].outside == Some(true)).then_some(held)
    }
}

struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / (1_u64 << 31) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n - 1)
    }

    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.unit() * (hi - lo)
    }
}

/// One to four parts, each with up to four holes, islands in the holes, and holes in the islands.
fn sheet(dice: &mut Dice) -> Sheet {
    let mut all = Vec::new();
    let parts = 1 + dice.below(4);
    for part in 0..parts {
        let (x, y) = ((part % 2) as f64 * 130.0, (part / 2) as f64 * 130.0);
        let outline = match dice.below(3) {
            0 => Shape::Circle([x + 50.0, y + 50.0, 50.0]),
            1 => Shape::Box([x, y, x + 100.0, y + 100.0]),
            _ => Shape::Ell([x, y, x + 100.0, y + 100.0]),
        };
        all.push(Contour { shape: outline, outside: Some(true) });
        // The places are in the lower left, which each outline has.
        for place in 0..dice.below(4) {
            let (cx, cy) = [(x + 32.0, y + 32.0), (x + 32.0, y + 60.0), (x + 60.0, y + 32.0)][place];
            let r = dice.between(3.0, 11.0);
            let hole = if dice.below(2) == 0 { Shape::Circle([cx, cy, r]) } else { Shape::Box([cx - r, cy - r, cx + r, cy + r]) };
            all.push(Contour { shape: hole, outside: Some(false) });
            if r > 6.0 && dice.below(2) == 0 {
                all.push(Contour { shape: Shape::Circle([cx, cy, r / 2.0]), outside: Some(true) });
                if dice.below(3) == 0 {
                    all.push(Contour { shape: Shape::Circle([cx, cy, r / 5.0]), outside: Some(false) });
                }
            }
        }
    }
    let mut kind = Vec::new();
    // A line that is drawn again, 0 to 0.5 mm off.
    if dice.below(3) == 0 {
        let of = &all[dice.below(all.len())];
        let d = [0.0, 0.5, dice.between(0.0, 0.5)][dice.below(3)] * [1.0, -1.0][dice.below(2)];
        let again = Contour { shape: of.shape.grown(d), outside: of.outside };
        all.push(again);
        kind.push("drawn twice");
    }
    match dice.below(5) {
        0 => {
            all.push(Contour { shape: Shape::Box([-10.0, -10.0, 250.0, 250.0]), outside: None });
            kind.push("one frame");
        }
        1 => {
            all.push(Contour { shape: Shape::Box([-10.0, -10.0, 250.0, 250.0]), outside: None });
            all.push(Contour { shape: Shape::Box([-20.0, -20.0, 260.0, 260.0]), outside: None });
            kind.push("two frames");
        }
        2 => {
            all.push(Contour { shape: Shape::Box([-10.0, -10.0, 110.0, 110.0]), outside: None });
            kind.push("a frame round the first part");
        }
        _ => {}
    }
    let kind = if kind.is_empty() { "no frame, no double line".to_owned() } else { kind.join(" and ") };
    Sheet { all, kind }
}

fn pick(i: usize) -> GeoSel {
    GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(format!("c{i}")) }
}

/// The jobs of a sheet: all of the part, a random part of it, one contour, all with the frames, and
/// the whole drawing.
fn jobs(sheet: &Sheet, dice: &mut Dice) -> Vec<(&'static str, SrcRef)> {
    let of = |keep: &mut dyn FnMut(usize) -> bool| -> Vec<GeoSel> {
        (0..sheet.all.len()).filter(|&i| sheet.all[i].outside.is_some() && keep(i)).map(pick).collect()
    };
    let one = dice.below(sheet.all.len());
    let mut out = vec![
        ("all of the part", of(&mut |_| true)),
        ("the holes", of(&mut |i| sheet.all[i].outside == Some(false))),
        ("some contours", of(&mut |_| dice.below(2) == 0)),
        ("one contour", of(&mut |i| i == one)),
    ];
    if sheet.all.iter().any(|c| c.outside.is_none()) {
        out.push(("the frames too", (0..sheet.all.len()).map(pick).collect()));
    }
    let mut out: Vec<_> = out.into_iter().filter(|(_, p)| !p.is_empty()).map(|(t, p)| (t, SrcRef::Selection(p))).collect();
    out.push(("the whole drawing", SrcRef::Entity("plate".into())));
    out
}

#[derive(Default, Debug)]
struct Count {
    right: usize,
    asks: usize,
    /// Asks, and the plain nesting of `main` has each side right.
    right_on_main: usize,
    wrong: usize,
}

/// What the plain nesting says: the reading before this rule.
fn on_main(world: &World, layer: &str) -> Option<bool> {
    use camcraft_app::geometry::sketch_chains::LoopRole;
    let (_, sketch) = sketch::find(world, "plate")?;
    let chain = sketch.data.chains().closed.iter().find(|c| c.layer == layer)?;
    chain.nesting.as_ref().ok().map(|n| n.role == LoopRole::Outer)
}

fn world_of(dxf: &str) -> World {
    let world = new_world();
    let shape = StockShape::Box { dx: 400.0, dy: 400.0, dz: 10.0 };
    SetStock::new(&world, shape, Location::default()).expect("stock").apply(&world);
    ImportDxf::from_bytes(&world, None, "plate.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf").apply(&world);
    world
}

fn run_judge(seed: u64, rounds: usize) {
    let mut dice = Dice(seed);
    let mut table: BTreeMap<(String, &'static str), Count> = BTreeMap::new();
    for round in 0..rounds {
        let sheet = sheet(&mut dice);
        let dxf = drawing(&sheet.all.iter().enumerate().map(|(i, c)| c.shape.draw(&format!("c{i}"))).collect::<String>());
        let world = world_of(&dxf);
        for (job, src) in jobs(&sheet, &mut dice) {
            let infos = operation::sketch_chain_infos_fresh(&world, &src);
            assert!(!infos.is_empty(), "round {round}, {job}: no chain");
            let truth = |layer: &str| sheet.all[layer[1..].parse::<usize>().expect("a number")].outside;
            let told = |i: &operation::SketchChainInfo| i.auto_side.map(|s| s == Side::Outside);
            let row = table.entry((sheet.kind.clone(), job)).or_default();
            // One chain that asks refuses the operation, so only a job with no question can be wrong.
            if infos.iter().any(|i| told(i).is_none()) {
                row.asks += 1;
                row.right_on_main += usize::from(infos.iter().all(|i| truth(&i.layer).is_none() || on_main(&world, &i.layer) == truth(&i.layer)));
                continue;
            }
            let wrong: Vec<_> = infos.iter().filter(|i| truth(&i.layer).is_some() && told(i) != truth(&i.layer)).map(|i| i.layer.as_str()).collect();
            if wrong.is_empty() {
                row.right += 1;
                continue;
            }
            row.wrong += 1;
            let held = sheet.like_a_plate().filter(|_| job == "the whole drawing").unwrap_or_default();
            let like_a_hole = wrong.iter().all(|layer| held.iter().any(|i| *layer == format!("c{i}")));
            assert!(job == "the frames too" || like_a_hole, "round {round}, {}, {job}: {wrong:?} on the wrong side with no word\n{dxf}", sheet.kind);
        }
    }
    println!("{rounds} drawings, seed {seed}");
    println!("{:44} {:20} {:>7} {:>7} {:>24} {:>7}", "drawing", "job", "right", "asks", "asks, right on main", "wrong");
    for ((kind, job), c) in &table {
        println!("{kind:44} {job:20} {:7} {:7} {:24} {:7}", c.right, c.asks, c.right_on_main, c.wrong);
    }
    // The judge must see both answers, or it proves nothing.
    let sum = |f: fn(&Count) -> usize| table.values().map(f).sum::<usize>();
    assert!(sum(|c| c.right) > rounds / 4 && sum(|c| c.asks) > rounds / 4, "{table:?}");
}

#[test]
fn no_side_is_wrong_without_a_question() {
    run_judge(10159, 250);
}

/// The proof of the issue: `cargo test -p camcraft-app --test files_c side_judge -- --ignored --nocapture`.
#[test]
#[ignore = "10,000 drawings: about a minute"]
fn no_side_is_wrong_without_a_question_in_many_drawings() {
    run_judge(20261230, 10_000);
}
