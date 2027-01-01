//! The jobs of `contour_arc_side`: a drawing in a block of stock, and a height grid of our own that reads the straight ways down of a path.
//! Provenance: our own outlines; the grid is a swept disc. No vendor material consulted.

use super::*;

pub type At = (f64, f64);

/// The corners of `w` x `h` about the origin, counter-clockwise, each cut by `cut`: a round corner of 12 chords, or one chamfer.
fn block(w: f64, h: f64, r: f64, chords: u32) -> Vec<At> {
    let (a, b) = (0.5 * w - r, 0.5 * h - r);
    let turn = move |from: f64, k: u32| (from + 90.0 * f64::from(k) / f64::from(chords.max(1))).to_radians();
    let corner = |(x, y, from): (f64, f64, f64)| (0..=chords).map(move |k| (x + r * turn(from, k).cos(), y + r * turn(from, k).sin()));
    [(a, b, 0.0), (-a, b, 90.0), (-a, -b, 180.0), (a, -b, 270.0)].into_iter().flat_map(corner).collect()
}

pub fn round(w: f64, h: f64, r: f64) -> Vec<At> {
    block(w, h, r, 12)
}

pub fn chamfered(w: f64, h: f64, c: f64) -> Vec<At> {
    block(w, h, c, 1)
}

pub fn square(w: f64, h: f64) -> Vec<At> {
    block(w, h, 0.0, 0)
}

pub fn l_shape() -> Vec<At> {
    vec![(-20.0, -30.0), (20.0, -30.0), (20.0, -10.0), (0.0, -10.0), (0.0, 30.0), (-20.0, 30.0)]
}

pub fn notched() -> Vec<At> {
    vec![(-20.0, -30.0), (20.0, -30.0), (20.0, -8.0), (12.0, -8.0), (12.0, 8.0), (20.0, 8.0), (20.0, 30.0), (-20.0, 30.0)]
}

/// One 2D Contour of a closed outline, and the stock round it.
#[derive(Clone)]
pub struct Job {
    pub outline: Vec<At>,
    pub side: Side,
    /// How far the stock stands past the outline: X minus, X plus, Y minus, Y plus.
    pub past: [f64; 4],
    pub depth: f64,
    pub d: f64,
    pub cuts_at_its_centre: bool,
    pub climb: bool,
    pub lead: Lead,
    pub entry: Entry3D,
    pub links: Links,
    pub stepdown: f64,
    pub tabs: u32,
}

impl Job {
    /// The plate of the issue: 100 x 60 with corners R8, 8 mm deep in steps of 2, D6, down on the Arc entry, in the middle of a block.
    pub fn plate() -> Self {
        let links = Links { level: Link::Retract, ..Links::PLANAR };
        Self {
            outline: round(100.0, 60.0, 8.0), side: Side::Outside, past: [20.0; 4], depth: 8.0, d: 6.0, cuts_at_its_centre: true, climb: true,
            lead: Lead::Arc { radius: 3.0 }, entry: Entry3D::Arc, links, stepdown: 2.0, tabs: 0,
        }
    }

    pub fn params(&self) -> OpParams {
        OpParams::Contour {
            stock_to_leave: 0.0, floor_stock: 0.0, clearance_z: Height::of(HeightReference::TopOfStock, 20.0),
            retract_z: Height::of(HeightReference::TopOfStock, 5.0), top_z: Height::of(HeightReference::TopOfStock, 0.0),
            bottom_z: Height::of(HeightReference::BottomOfStock, 0.0), stepdown: self.stepdown, feed: 1000.0, plunge_feed: 300.0, climb: self.climb,
            side: self.side, lead: self.lead, tolerance: 0.01, tab_count: self.tabs, tab_width: 5.0, tab_height: 3.0, entry: self.entry,
            helix_radius: 2.0, blend_turns: false, blend_radius: None, tilt: None, links: self.links, chain_overrides: Vec::new(),
            picks: Default::default(), finish: None, finish_feed: None,
        }
    }

    /// The box of the stock: X and Y.
    fn span(&self) -> (At, At) {
        let of = |f: fn(&At) -> f64| self.outline.iter().map(f).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (x, y) = (of(|q| q.0), of(|q| q.1));
        ((x.0 - self.past[0], x.1 + self.past[1]), (y.0 - self.past[2], y.1 + self.past[3]))
    }

    /// The document with the stock and this operation, `OP`.
    pub fn open(&self) -> (World, History) {
        self.open_after(None)
    }

    /// The same after an operation `First`, generated, that cuts out a square of 24 mm about `room` down to the bottom of the stock with D12.
    pub fn open_after(&self, room: Option<At>) -> (World, History) {
        let room = room.map(|at| Self {
            outline: square(24.0, 24.0).into_iter().map(|q| (q.0 + at.0, q.1 + at.1)).collect(),
            side: Side::Inside, d: 12.0, cuts_at_its_centre: true, entry: Entry3D::Plunge, links: Links::PLANAR, lead: Lead::None, ..self.clone()
        });
        let (w, mut h) = (new_world(), History::default());
        let (x, y) = self.span();
        let middle = (0.5 * (x.0 + x.1), 0.5 * (y.0 + y.1));
        let at = Location { pos: Point3::new(middle.0, middle.1, 0.0), ..Default::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: x.1 - x.0, dy: y.1 - y.0, dz: self.depth }, at).expect("the stock"));
        if let Some(room) = &room {
            room.draw(&w, &mut h, "room", middle);
            room.add(&w, &mut h, "First", "room");
            generate(&w, &mut h, "First");
        }
        self.draw(&w, &mut h, "part", middle);
        self.add(&w, &mut h, OP, "part");
        (w, h)
    }

    /// Import the outline as the drawing `name`. The origin of a drawing lies on the middle of the stock.
    fn draw(&self, w: &World, h: &mut History, name: &str, middle: At) {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("camcraft-8273-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let points: String = self.outline.iter().map(|q| format!("10\n{}\n20\n{}\n", q.0 - middle.0, q.1 - middle.1)).collect();
        let text = format!(
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n{}\n70\n1\n{points}0\nENDSEC\n0\nEOF\n",
            self.outline.len()
        );
        let file = dir.join(format!("{name}.dxf"));
        std::fs::write(&file, text).expect("the drawing");
        h.execute(w, ImportDxf::new(w, None, &file, &DxfOptions::default()).expect("the import"));
        std::fs::remove_dir_all(&dir).expect("the folder goes");
    }

    /// Add the operation `op` on the drawing `name`, with a tool of its own.
    fn add(&self, w: &World, h: &mut History, op: &str, name: &str) {
        let mills = ["EM-0600-4FL", "EM-1000-4FL", "EM-1200-2FL"];
        let mut mill = catalog().into_iter().find(|(name, t)| mills.contains(name) && t.diameter == self.d).map(|(_, t)| t).expect("the tool");
        mill.center_cutting = self.cuts_at_its_centre;
        let tool = format!("Tool of {op}");
        h.execute(w, AddTool::new(w, &tool, mill).expect("the tool"));
        let source = SrcRef::Selection(vec![GeoSel { entity: name.into(), feature: FeatureSel::SketchLayer("cut".into()) }]);
        h.execute(w, CreateOperation::new(w, op, &tool, source, self.params()).expect("the operation"));
    }

    /// The straight ways down of `path` into the stock: how deep, and how far the stock reaches in under the tool.
    pub fn ways_down(&self, path: &Toolpath) -> Vec<(f64, f64)> {
        self.ways_down_after(None, path)
    }

    /// The same after the path of an operation ahead, with the diameter of its tool.
    pub fn ways_down_after(&self, ahead: Option<(&Toolpath, f64)>, path: &Toolpath) -> Vec<(f64, f64)> {
        let (x, y) = self.span();
        let mut grid = Grid::new(x, y, self.depth);
        if let Some((first, d)) = ahead {
            grid.cut(first, 0.5 * d);
        }
        grid.cut(path, 0.5 * self.d)
    }
}

/// The height of the stock in cells of 0.25 mm.
struct Grid {
    origin: At,
    nx: usize,
    ny: usize,
    top: Vec<f64>,
}

const CELL: f64 = 0.25;

impl Grid {
    fn new(x: At, y: At, top: f64) -> Self {
        let (nx, ny) = (((x.1 - x.0) / CELL).round() as usize, ((y.1 - y.0) / CELL).round() as usize);
        Self { origin: (x.0, y.0), nx, ny, top: vec![top; nx * ny] }
    }

    /// Take the disc of radius `r` at `at` down to `z`. For a tool that comes straight down from `from`: how deep, and how far in from the rim.
    /// Less than 0.2 mm from the rim does not count.
    fn press(&mut self, at: At, z: f64, r: f64, from: f64) -> (f64, f64) {
        let (mut deep, mut far) = (0.0_f64, 0.0_f64);
        let cells = |c: f64, o: f64, n: usize| (((c - r - o) / CELL - 0.5).ceil().max(0.0) as usize)..(((c + r - o) / CELL + 0.5).floor().clamp(0.0, n as f64) as usize);
        for iy in cells(at.1, self.origin.1, self.ny) {
            for ix in cells(at.0, self.origin.0, self.nx) {
                let q = (self.origin.0 + (ix as f64 + 0.5) * CELL - at.0, self.origin.1 + (iy as f64 + 0.5) * CELL - at.1);
                let (d, top) = (q.0.hypot(q.1), &mut self.top[iy * self.nx + ix]);
                if d <= r && *top > z {
                    let through = top.min(from) - z;
                    if d <= r - 0.2 && through > 0.05 {
                        (deep, far) = (deep.max(through), far.max(r - d));
                    }
                    *top = z;
                }
            }
        }
        (deep, far)
    }

    fn cut(&mut self, path: &Toolpath, r: f64) -> Vec<(f64, f64)> {
        let mut ways = Vec::new();
        for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
            if m.arc.is_none() && m.to.z < m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-6 {
                ways.extend(Some(self.press((m.to.x, m.to.y), m.to.z, r, m.from.z)).filter(|w| w.0 > 0.0));
                continue;
            }
            for (a, b) in m.segments3(0.02) {
                let n = ((b.x - a.x).hypot(b.y - a.y) / (0.5 * CELL)).ceil().max(1.0);
                for f in (0..=n as usize).map(|k| k as f64 / n) {
                    self.press((a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f), a.z + (b.z - a.z) * f, r, f64::NEG_INFINITY);
                }
            }
        }
        ways
    }
}
