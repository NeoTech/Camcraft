//! #10159: two holes of one operation for which side Auto asks for two different reasons, in one
//! drawing and in two drawings. For the 2D Contour, 2D Chamfer, Plasma Profile and Laser Profile
//! suites. Only the question "holes or parts" names a side as its answer. So a fault of the drawing
//! at the other hole must be told first: with the side stated, nothing asks for it any more.
//! Provenance: our own made-up drawings in public ASCII DXF group codes.

#![allow(dead_code)] // each test binary uses part of it

use super::layouts::{Form, Shape, HOLES_OR_PARTS};
use super::open_contours::{circle, drawing, hatch, sides};
use camcraft_app::geometry::sketch_chains::SketchChainRef;
use camcraft_app::operation::{FeatureSel, GeoSel};
use flecs_ecs::prelude::World;

/// Why Auto has no side for a hole, in the order in which the reasons are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// An other contour crosses the hole.
    Crossing,
    /// The outline round the hole has a gap.
    Gap,
    /// The outline round the hole is only a HATCH.
    Hatch,
    /// The outline round the hole is drawn twice.
    Twice,
    /// The outline round the hole is good, and the operation does not cut it.
    NotCut,
}

pub const ALL: [Reason; 5] = [Reason::Crossing, Reason::Gap, Reason::Hatch, Reason::Twice, Reason::NotCut];

impl Reason {
    /// Words that the text has for this reason and for no other one.
    pub fn says(self) -> &'static str {
        match self {
            Self::Crossing => "crosses or touches a loop",
            Self::Gap => "a contour that is not closed",
            Self::Hatch => "a HATCH on layer 'fill'",
            Self::Twice => "two contours lie on each other",
            Self::NotCut => HOLES_OR_PARTS,
        }
    }

    /// The plate at `place` with its hole, and with this fault.
    fn draw(self, place: usize) -> String {
        let plate = outline(place);
        let [x, y, u, v] = plate;
        let [cx, cy, r] = hole(place);
        let round = match self {
            Self::Crossing => sides("cut", plate, 0.0) + &circle("other", [cx + 14.0, cy, r]),
            Self::Gap => sides("cut", plate, 0.025),
            Self::Hatch => hatch("fill", plate),
            Self::Twice => sides("cut", plate, 0.0) + &sides("again", [x + 0.3, y + 0.3, u - 0.3, v - 0.3], 0.0),
            Self::NotCut => sides("cut", plate, 0.0),
        };
        circle("holes", [cx, cy, r]) + &round
    }
}

fn outline(place: usize) -> [f64; 4] {
    let x = 10.0 + 90.0 * place as f64;
    [x, 10.0, x + 80.0, 90.0]
}

fn hole(place: usize) -> [f64; 3] {
    let [x, y, ..] = outline(place);
    [x + 40.0, y + 40.0, 10.0]
}

/// The two plates, each with its hole.
pub fn shapes() -> Vec<Shape> {
    let of = |place| [Shape { layer: "cut", form: Form::Rect(outline(place)) }, Shape { layer: "holes", form: Form::Ring(hole(place)) }];
    [of(0), of(1)].concat()
}

/// The drawings of the holes with the reasons `pair`, by profile: one with the two, or one for each.
pub fn drawings(pair: [Reason; 2], one: bool) -> Vec<(&'static str, String)> {
    let [a, b] = [pair[0].draw(0), pair[1].draw(1)];
    if one { vec![("plate", drawing(&(a + &b)))] } else { vec![("plate", drawing(&a)), ("second", drawing(&b))] }
}

/// Each pair of two reasons in each order of the picks, in one drawing and in two. A pair with its first
/// fault repaired is one of them too, so the next text is also read.
pub fn pairs() -> Vec<([Reason; 2], bool)> {
    let two = ALL.iter().flat_map(|a| ALL.iter().map(move |b| [*a, *b])).filter(|[a, b]| a != b);
    two.flat_map(|pair| [(pair, true), (pair, false)]).collect()
}

/// The picks of the two holes, in the order of their places; with `plates`, the outlines too.
pub fn picks(world: &World, one: bool, plates: bool) -> Vec<GeoSel> {
    let chain = |place: usize, layer: &str| {
        let entity = if one || place == 0 { "plate" } else { "second" };
        let [cx, ..] = hole(place);
        let (_, sketch) = camcraft_app::sketch::find(world, entity).expect("the profile");
        let here = |c: &SketchChainRef| c.is_closed() && c.bounds().is_some_and(|(lo, hi)| lo.x < cx && cx < hi.x);
        let id = sketch.data.chains().by_layer(layer).into_iter().find(here).expect("the contour").id();
        GeoSel { entity: entity.into(), feature: FeatureSel::SketchChain(id) }
    };
    let layers: &[&str] = if plates { &["holes", "cut"] } else { &["holes"] };
    (0..2).flat_map(|place| layers.iter().map(move |l| (place, *l))).map(|(place, l)| chain(place, l)).collect()
}

/// The text for `pair` tells the reason that comes first, and it offers no side as the answer for a
/// hole in a good plate.
pub fn tells_the_first(tag: &str, text: &str, pair: [Reason; 2]) {
    let first = pair[0].min(pair[1]);
    assert!(text.contains(first.says()), "{tag}: {first:?} is not told first: {text}");
    for not in ["set Side to", "set each Side to", HOLES_OR_PARTS] {
        assert!(!text.contains(not), "{tag}: '{not}' leads past {first:?}: {text}");
    }
}
