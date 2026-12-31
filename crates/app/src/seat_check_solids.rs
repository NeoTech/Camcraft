//! The steel of a fixture with known sizes as convex pieces, and how deep two fixtures stand in
//! each other (#10176, `seat_check_each_other`).
//!
//! - **The steel, not the drawn envelope.** Where the mesh is drawn wider than its sizes say, the
//!   piece has the size: a jaw is as wide as `jaw_width`, a round face goes through its circle, and
//!   a nest is open over all of the box round it. So steel that fits on the machine is no overlap.
//! - **No seam.** Pieces of one body go through each other where the body is one solid: a thin
//!   plate that stands half in the jaw and half in the bed is all in one piece.
//! - **What the sizes do not tell** has a [`Part`]: the bed of a vise and the body of a chuck have
//!   ledges and slots for clamps, a plate and a 1-2-3 block have holes for studs, and the heel of
//!   a clamp is what the user puts there, a step block or a block. These pairs are not read. The
//!   strap is drawn level, and a tail can be higher: behind the stud it is not read against the two.
//!
//! Provenance: the separating axis test for convex solids, still and moving (public literature:
//! Gottschalk, Lin and Manocha, "OBBTree", 1996; Ericson, "Real-Time Collision Detection", 2005);
//! our own code over the frames of `vise`, `modvise`, `plate`, `accessory` and `camcraft_sim::chuck`.

use std::f64::consts::TAU;

use camcraft_sim::chuck::{ColletChuck, Grip, JawChuck, SIDES};

use crate::accessory::Accessory;
use crate::accessory::nest::{Nest, NestShape};
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::held_stock::{Range, TOL};
use crate::modvise::JawParams;
use crate::schema::{FixtureDef, Location};
use crate::vise::{ViseParams, ViseStyle};
use crate::vise_grip;

/// What a piece is, where the sizes do not tell all of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Steel,
    /// The bed of a vise or the body of a chuck.
    Bed,
    /// A plate with holes.
    Plate,
    /// A block: its holes are drawn solid.
    Block,
    StepBlock,
    /// The strap of a clamp from its toe to its stud.
    Strap,
    /// The strap behind the stud, where a step block or a block can carry it, also higher than the toe.
    Tail,
    /// The heel that each clamp is drawn with.
    Heel,
    Stud,
}

impl Part {
    /// Do the sizes say that the two cannot share a place?
    fn reads(self, o: Self) -> bool {
        let open = |a, b| {
            matches!(
                (a, b),
                (Self::Strap | Self::Tail | Self::Heel | Self::Stud, Self::Bed)
                    | (Self::Stud, Self::Plate | Self::Block)
                    | (Self::Tail | Self::Heel, Self::Block | Self::StepBlock)
            )
        };
        !open(self, o) && !open(o, self)
    }

    /// Is `o` in the way of a move? Also the tail of a strap: out of the strap into its tail is no way out.
    fn stops(self, o: Self) -> bool {
        let tail = |a, b| matches!((a, b), (Self::Tail, Self::Block | Self::StepBlock));
        self.reads(o) || tail(self, o) || tail(o, self)
    }
}

/// A convex prism in the setup.
struct Piece {
    part: Part,
    points: Vec<Point3>,
    /// The unit normals of its faces and the unit directions of its edges, each one time.
    faces: Vec<Point3>,
    edges: Vec<Point3>,
}

/// A fixture as its pieces, and the three directions of its frame.
pub(super) struct Body {
    pieces: Vec<Piece>,
    axes: [Point3; 3],
}

fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// `a` with the length 1; `None` for one with no direction.
fn unit(a: Point3) -> Option<Point3> {
    let len = dot(a, a).sqrt();
    (len > 1e-9).then(|| Point3::new(a.x / len, a.y / len, a.z / len))
}

/// A maker of pieces in the frame of one fixture.
struct Maker {
    at: Location,
    pieces: Vec<Piece>,
}

impl Maker {
    fn body(self) -> Body {
        let turn = |x, y, z| quat_rotate_point(self.at.rot, Point3::new(x, y, z));
        Body { axes: [turn(1.0, 0.0, 0.0), turn(0.0, 1.0, 0.0), turn(0.0, 0.0, 1.0)], pieces: self.pieces }
    }

    /// The prism over the convex outline `poly` in x and y, and `z`. An empty one is left out.
    fn prism(&mut self, part: Part, poly: &[(f64, f64)], z: Range) {
        if z.1 - z.0 <= 0.0 {
            return;
        }
        let turn = |x, y, z| quat_rotate_point(self.at.rot, Point3::new(x, y, z));
        let up = turn(0.0, 0.0, 1.0);
        let (mut faces, mut edges) = (vec![up], vec![up]);
        for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let Some(edge) = unit(turn(dx, dy, 0.0)) else { continue };
            // The two long sides of a box have one direction.
            if edges.iter().any(|e| dot(*e, edge).abs() > 1.0 - 1e-12) {
                continue;
            }
            edges.push(edge);
            faces.extend(unit(turn(dy, -dx, 0.0)));
        }
        let points = poly.iter().flat_map(|(x, y)| [z.0, z.1].map(|z| transform_point(Point3::new(*x, *y, z), self.at.pos, self.at.rot))).collect();
        self.pieces.push(Piece { part, points, faces, edges });
    }

    fn cuboid(&mut self, part: Part, x: Range, y: Range, z: Range) {
        if x.1 > x.0 && y.1 > y.0 {
            self.prism(part, &[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)], z);
        }
    }

    /// The bed, the jaws and the screw housing. `bare`: the hard plate is off the jaw on that
    /// side, the one of +y for `true`. A grip step and a lip are cut in the plate.
    fn vise(&mut self, p: &ViseParams, bare: Option<bool>) {
        let (wide, narrow) = (vise_grip::around(0.0, p.width), vise_grip::around(0.0, p.jaw_width));
        let (faces, back, top) = (vise_grip::jaws(p), p.jaw_body_depth, vise_grip::jaw_reach(p));
        // The frame of a vise with a grip step is on the step.
        let floor = -p.seat_height();
        let under = floor - p.base_height;
        let front = match p.style {
            ViseStyle::Standard => back - p.length,
            ViseStyle::SelfCentering(_) => -0.5 * p.length,
        };
        self.cuboid(Part::Bed, wide, (front, front + p.length), (under, floor));
        // From its face to its back, both read from the face of the jaw.
        let mut jaw = |from: f64, to: f64, z: Range| {
            for plus in [false, true] {
                let from = if bare == Some(plus) { from.max(p.jaw_thickness) } else { from };
                let y = if plus { (faces.1 + from, faces.1 + to) } else { (faces.0 - to, faces.0 - from) };
                self.cuboid(Part::Steel, narrow, y, z);
                self.cuboid(Part::Bed, narrow, y, (under, z.1));
            }
        };
        jaw(0.0, back, (floor, top));
        match &p.style {
            ViseStyle::Standard => {
                let housing = (front, front + p.housing_length);
                self.cuboid(Part::Steel, wide, housing, (floor, floor + p.housing_height));
                self.cuboid(Part::Bed, wide, housing, (under, floor + p.housing_height));
            }
            ViseStyle::SelfCentering(sc) => {
                if sc.has_grip() {
                    jaw(-sc.grip_width, back, (floor, 0.0));
                }
                if sc.lip_height > 0.0 {
                    jaw(0.0, sc.lip_depth.min(back), (floor, top + sc.lip_height));
                }
            }
        }
    }

    /// The body, the insert on its face, and what goes through the two.
    fn mod_jaw(&mut self, j: &JawParams) {
        let (x, face) = (j.centre_x(), j.face_y());
        let front = face - j.jaw_thickness;
        let rear = front - j.body_length;
        self.cuboid(Part::Steel, vise_grip::around(x, j.body_width), (rear, front), (0.0, j.body_height));
        self.cuboid(Part::Steel, vise_grip::around(x, j.jaw_width), (front, face), (0.0, j.jaw_height));
        self.cuboid(Part::Steel, vise_grip::around(x, j.body_width.min(j.jaw_width)), (rear, face), (0.0, j.body_height.min(j.jaw_height)));
    }

    /// A soft jaw, open over the box round its nest.
    fn soft_jaw(&mut self, [width, height, thickness]: [f64; 3], nest: Option<&Nest>) {
        let (x, y, z) = (vise_grip::around(0.0, width), (0.0, thickness), (0.0, height));
        let Some(n) = nest else { return self.cuboid(Part::Steel, x, y, z) };
        self.cuboid(Part::Steel, x, y, (0.0, height - n.depth));
        // A nest that cannot be read leaves only the steel under it.
        let Some((nx, ny)) = n.cut().and_then(|cut| bounds(&cut)) else { return };
        self.cuboid(Part::Steel, (x.0, nx.0.min(x.1)), y, z);
        self.cuboid(Part::Steel, (nx.1.max(x.0), x.1), y, z);
        self.cuboid(Part::Steel, x, (y.0, ny.0.min(y.1)), z);
        self.cuboid(Part::Steel, x, (ny.1.max(y.0), y.1), z);
    }

    /// The round body from `r_in` to `r_out`, inside its two circles.
    fn ring(&mut self, r_in: f64, r_out: f64, z: Range) {
        let step = TAU / SIDES as f64;
        // The flats of the bore are on its circle.
        let r_in = r_in / (0.5 * step).cos();
        for k in 0..SIDES {
            let ((s0, c0), (s1, c1)) = ((k as f64 * step).sin_cos(), ((k + 1) as f64 * step).sin_cos());
            self.prism(Part::Bed, &[(r_in * c0, r_in * s0), (r_out * c0, r_out * s0), (r_out * c1, r_out * s1), (r_in * c1, r_in * s1)], z);
        }
    }

    fn jaw_chuck(&mut self, c: &JawChuck, jaws: u32) {
        self.ring(0.5 * c.bore_diameter, 0.5 * c.body_diameter, (-c.body_length, 0.0));
        let (r0, half) = (0.5 * c.grip_diameter, 0.5 * c.jaw_width);
        for k in 0..jaws {
            let (s, cos) = (TAU * f64::from(k) / f64::from(jaws)).sin_cos();
            let mut jaw = |u: Range, z: Range| {
                let corner = |u: f64, v: f64| (u * cos - v * s, u * s + v * cos);
                self.prism(Part::Steel, &[corner(u.0, -half), corner(u.1, -half), corner(u.1, half), corner(u.0, half)], z);
            };
            let (grip, step) = match c.grip {
                Grip::Outside => ((r0, r0 + c.jaw_length), (r0 - c.step_depth, r0 + c.jaw_length)),
                // Its face is an arc: the box ends where the arc starts.
                Grip::Inside => {
                    let shoulder = |r: f64| (r * r - half * half).max(0.0).sqrt();
                    ((r0 - c.jaw_length, shoulder(r0)), (r0 - c.jaw_length, shoulder(r0 + c.step_depth)))
                }
            };
            jaw(grip, (0.0, c.jaw_height));
            if c.stepped() {
                jaw(step, (0.0, c.step_height));
            }
        }
    }

    fn collet_chuck(&mut self, c: &ColletChuck) {
        let bore = 0.5 * c.collet_bore;
        self.ring(bore, 0.5 * c.nose_diameter, (-c.nose_length, 0.0));
        self.ring(bore, 0.5 * c.body_diameter, (-c.nose_length - c.body_length, -c.nose_length));
    }

    fn accessory(&mut self, a: &Accessory) {
        match *a {
            Accessory::Parallels { height, thickness, length, spacing } => {
                let (x, near, far) = (vise_grip::around(0.0, length), 0.5 * spacing, 0.5 * spacing + thickness);
                self.cuboid(Part::Steel, x, (-far, -near), (0.0, height));
                self.cuboid(Part::Steel, x, (near, far), (0.0, height));
            }
            Accessory::Block { length, width, height } => {
                self.cuboid(Part::Block, vise_grip::around(0.0, length), vise_grip::around(0.0, width), (0.0, height));
            }
            // Each step with all the steel behind it.
            Accessory::StepBlock { steps, rise, run, width } => (0..steps).for_each(|i| {
                let y = (f64::from(i) * run, f64::from(steps) * run);
                self.cuboid(Part::StepBlock, vise_grip::around(0.0, width), y, (0.0, f64::from(i + 1) * rise));
            }),
            Accessory::StrapClamp { strap_length, strap_width, strap_thickness, stud_diameter, stud_height, stud_offset, heel_length, clamp_height } => {
                let (y, top) = (vise_grip::around(0.0, strap_width), clamp_height + strap_thickness);
                self.cuboid(Part::Strap, (0.0, stud_offset), y, (clamp_height, top));
                self.cuboid(Part::Tail, (stud_offset, strap_length), y, (clamp_height, top));
                self.cuboid(Part::Heel, (strap_length - heel_length, strap_length), y, (0.0, top));
                let r = 0.5 * stud_diameter;
                let round: Vec<(f64, f64)> = (0..16).map(|k| (TAU * f64::from(k) / 16.0).sin_cos()).map(|(s, c)| (stud_offset + r * c, r * s)).collect();
                self.prism(Part::Stud, &round, (0.0, top + stud_height));
            }
            Accessory::SoftJaw { width, height, thickness, ref spec } => self.soft_jaw([width, height, thickness], spec.nest.as_ref()),
            Accessory::RotarySubplate { length, width, thickness, bore_x, bore_y, .. } => {
                self.cuboid(Part::Plate, (-bore_x, length - bore_x), (-bore_y, width - bore_y), (0.0, thickness));
            }
            Accessory::ThreeJawChuck(ref c) => self.jaw_chuck(c, 3),
            Accessory::FourJawChuck(ref c) => self.jaw_chuck(c, 4),
            Accessory::ColletChuck(ref c) => self.collet_chuck(c),
        }
    }
}

/// The box round a nest: along the jaw, and into it.
fn bounds(shape: &NestShape) -> Option<(Range, Range)> {
    match shape {
        NestShape::Circle { diameter, centre } => Some((vise_grip::around(centre[0], *diameter), vise_grip::around(centre[1], *diameter))),
        NestShape::Outline { loops } => {
            let over = |k: usize| loops.iter().flatten().map(|p| p[k]).fold((f64::INFINITY, f64::NEG_INFINITY), |r: Range, v| (r.0.min(v), r.1.max(v)));
            let (x, y) = (over(0), over(1));
            (x.0 <= x.1 && y.0 <= y.1).then_some((x, y))
        }
    }
}

impl Piece {
    fn along(&self, n: Point3) -> Range {
        self.points.iter().map(|p| dot(*p, n)).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)))
    }

    /// The directions along which two convex solids can be apart, one after the other: most pieces
    /// that are apart are so along a face.
    fn sides<'a>(&'a self, o: &'a Self) -> impl Iterator<Item = Point3> + 'a {
        let edges = self.edges.iter().flat_map(|a| o.edges.iter().filter_map(|b| unit(a.cross(*b))));
        self.faces.iter().chain(&o.faces).copied().chain(edges)
    }

    /// Do the two share more than a touch?
    fn meets(&self, o: &Self) -> bool {
        self.part.reads(o.part)
            && self.sides(o).all(|n| {
                let (a, b) = (self.along(n), o.along(n));
                (a.1 - b.0).min(b.1 - a.0) > TOL
            })
    }

    /// Between which distances along the unit direction `d` it is in `o`.
    fn in_it(&self, o: &Self, d: Point3) -> Option<Range> {
        if !self.part.stops(o.part) {
            return None;
        }
        let mut out = (f64::NEG_INFINITY, f64::INFINITY);
        for n in self.sides(o) {
            let (a, b, rate) = (self.along(n), o.along(n), dot(d, n));
            let (near, far) = (b.0 - a.1, b.1 - a.0);
            if rate.abs() < 1e-9 {
                // It moves along this side. A touch of the side is no contact.
                if near >= -TOL || far <= TOL {
                    return None;
                }
                continue;
            }
            let (p, q) = (near / rate, far / rate);
            out = (out.0.max(p.min(q)), out.1.min(p.max(q)));
            if out.1 <= out.0 {
                return None;
            }
        }
        Some(out)
    }
}

impl Body {
    /// The steel that the sizes in `def` say, at `at`; `None` for a fixture without sizes.
    pub(super) fn of(def: &FixtureDef, at: Location) -> Option<Self> {
        let mut m = Maker { at, pieces: Vec::new() };
        if let Some(p) = &def.vise {
            m.vise(p, None);
        } else if let Some(j) = &def.mod_jaw {
            m.mod_jaw(j);
        } else if let Some(a) = &def.accessory {
            m.accessory(a);
        } else {
            let p = def.plate.plate.as_ref()?.params.as_ref()?;
            m.cuboid(Part::Plate, (0.0, p.length), (0.0, p.width), (-p.thickness, 0.0));
        }
        Some(m.body())
    }

    /// The vise `p` at `at` with no hard plate on the jaw on the side of its +y (`plus`), or on the other one.
    pub(super) fn with_a_bare_jaw(p: &ViseParams, at: Location, plus: bool) -> Self {
        let mut m = Maker { at, pieces: Vec::new() };
        m.vise(p, Some(plus));
        m.body()
    }

    /// How deep the two stand in each other, mm: the shortest straight move along a side of one of
    /// the two after which no piece is in another. `None` when they are clear or touch.
    pub(super) fn depth_in(&self, o: &Self) -> Option<f64> {
        if !self.pieces.iter().any(|a| o.pieces.iter().any(|b| a.meets(b))) {
            return None;
        }
        let ways = self.axes.iter().chain(&o.axes).flat_map(|d| [*d, Point3::new(-d.x, -d.y, -d.z)]);
        ways.map(|d| {
            // Out of one piece it can come into the next one.
            let mut full: Vec<Range> = self.pieces.iter().flat_map(|a| o.pieces.iter().filter_map(move |b| a.in_it(b, d))).collect();
            full.sort_by(|a, b| a.0.total_cmp(&b.0));
            full.iter().fold(0.0, |gone, r| if r.0 <= gone + TOL { r.1.max(gone) } else { gone })
        })
        .reduce(f64::min)
    }
}
