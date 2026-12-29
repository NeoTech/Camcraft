//! A die window with round corners that is cut in a solid posts the same program as the same
//! window from a drawing (#9435): a 68 x 50 x 20 plate, a 32 x 20 window, corners of one radius.
//! The solid is a STEP file with true cylinders, so its corners are meshed at import.
//! Provenance: our own plate, written as ISO 10303-21 text by this test.
use std::fmt::Write;
use std::{fs, path::Path, process::Command};

const SOLID: &str = include_str!("../../../../examples/agie/die-plate.camscript");
const DRAWN: &str = include_str!("../../../../examples/agie/reentrant-die.camscript");
const PAIR: &str = include_str!("../../../../examples/agie/die-pair.camscript");
const STOCK: &str = "{dx: 68, dy: 50, dz: 20}";

/// One wall of an outline: its start, and the centre and radius of a counter-clockwise arc.
type Wall = ([f64; 2], Option<([f64; 2], f64)>);

/// Whether the arc from `p` to `q` about `c` runs counter-clockwise.
fn ccw(p: [f64; 2], q: [f64; 2], c: [f64; 2]) -> bool {
    (p[0] - c[0]) * (q[1] - c[1]) - (p[1] - c[1]) * (q[0] - c[0]) > 0.0
}

/// A window 20 high and `2 * half` wide about X`mid`, its corners of radius `r`.
fn window(r: f64, mid: f64, half: f64) -> Vec<Wall> {
    let (left, right, y) = (mid - half, mid + half, 10.0 - r);
    vec![
        ([left + r, -10.0], None),
        ([right - r, -10.0], Some(([right - r, -y], r))),
        ([right, -y], None),
        ([right, y], Some(([right - r, y], r))),
        ([right - r, 10.0], None),
        ([left + r, 10.0], Some(([left + r, y], r))),
        ([left, y], None),
        ([left, -y], Some(([left + r, -y], r))),
    ]
}

/// The entities of a STEP file, numbered as they are written.
#[derive(Default)]
struct Step {
    text: String,
    n: usize,
}

impl Step {
    fn put(&mut self, body: &str) -> usize {
        self.n += 1;
        writeln!(self.text, "#{} = {body};", self.n).unwrap();
        self.n
    }

    fn triple(&mut self, kind: &str, p: [f64; 3]) -> usize {
        self.put(&format!("{kind}('',({:?},{:?},{:?}))", p[0], p[1], p[2]))
    }

    fn frame(&mut self, at: [f64; 3], axis: [f64; 3], x: [f64; 3]) -> usize {
        let (at, axis, x) = (self.triple("CARTESIAN_POINT", at), self.triple("DIRECTION", axis), self.triple("DIRECTION", x));
        self.put(&format!("AXIS2_PLACEMENT_3D('',#{at},#{axis},#{x})"))
    }

    fn vertex(&mut self, p: [f64; 3]) -> usize {
        let at = self.triple("CARTESIAN_POINT", p);
        self.put(&format!("VERTEX_POINT('',#{at})"))
    }

    fn line(&mut self, (a, p): (usize, [f64; 3]), (b, q): (usize, [f64; 3])) -> usize {
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        let (at, dir) = (self.triple("CARTESIAN_POINT", p), self.triple("DIRECTION", d.map(|v| v / l)));
        let along = self.put(&format!("VECTOR('',#{dir},1.)"));
        let line = self.put(&format!("LINE('',#{at},#{along})"));
        self.put(&format!("EDGE_CURVE('',#{a},#{b},#{line},.T.)"))
    }

    fn face(&mut self, bounds: &[Vec<(usize, bool)>], surface: usize, same: bool) -> usize {
        let flag = |b: bool| if b { ".T." } else { ".F." };
        let mut ids = Vec::new();
        for (i, edges) in bounds.iter().enumerate() {
            let used: Vec<String> = edges.iter().map(|(e, on)| format!("#{}", self.put(&format!("ORIENTED_EDGE('',*,*,#{e},{})", flag(*on))))).collect();
            let ring = self.put(&format!("EDGE_LOOP('',({}))", used.join(",")));
            ids.push(format!("#{}", self.put(&format!("{}('',#{ring},.T.)", if i == 0 { "FACE_OUTER_BOUND" } else { "FACE_BOUND" }))));
        }
        self.put(&format!("ADVANCED_FACE('',({}),#{surface},{})", ids.join(","), flag(same)))
    }

    /// The side faces of `walls`, and its lower and upper edges in walk order. `hole`: the steel
    /// is outside the outline.
    fn sides(&mut self, walls: &[Wall], hole: bool, faces: &mut Vec<usize>) -> [Vec<usize>; 2] {
        let n = walls.len();
        let ends = [0.0, 20.0].map(|z| walls.iter().map(|(p, _)| [p[0], p[1], z]).map(|p| (self.vertex(p), p)).collect::<Vec<_>>());
        let [low, high] = [0, 1].map(|k| {
            (0..n)
                .map(|i| {
                    let (a, b) = (ends[k][i], ends[k][(i + 1) % n]);
                    let Some((c, r)) = walls[i].1 else { return self.line(a, b) };
                    // A clockwise arc is the edge of a circle whose axis points down.
                    let up = if ccw(walls[i].0, walls[(i + 1) % n].0, c) { 1.0 } else { -1.0 };
                    let at = self.frame([c[0], c[1], a.1[2]], [0.0, 0.0, up], [1.0, 0.0, 0.0]);
                    let circle = self.put(&format!("CIRCLE('',#{at},{r:?})"));
                    self.put(&format!("EDGE_CURVE('',#{},#{},#{circle},.T.)", a.0, b.0))
                })
                .collect::<Vec<_>>()
        });
        let up: Vec<usize> = (0..n).map(|i| self.line(ends[0][i], ends[1][i])).collect();
        for i in 0..n {
            let j = (i + 1) % n;
            let (p, q) = (walls[i].0, walls[j].0);
            let ring = if hole {
                vec![(up[i], true), (high[i], true), (up[j], false), (low[i], false)]
            } else {
                vec![(low[i], true), (up[j], true), (high[i], false), (up[i], false)]
            };
            let turn = walls[i].1.map(|(c, _)| ccw(p, q, c));
            let (frame, kind) = match walls[i].1 {
                // The steel is outside a counter-clockwise cylinder: its face looks at the axis.
                // A clockwise (reentrant) arc has the steel inside: its face looks away.
                Some((c, r)) => (self.frame([c[0], c[1], 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), Some(r)),
                None => {
                    let l = (q[0] - p[0]).hypot(q[1] - p[1]);
                    let s = if hole { -1.0 / l } else { 1.0 / l };
                    (self.frame([p[0], p[1], 0.0], [(q[1] - p[1]) * s, (p[0] - q[0]) * s, 0.0], [0.0, 0.0, 1.0]), None)
                }
            };
            let surface = match kind {
                Some(r) => self.put(&format!("CYLINDRICAL_SURFACE('',#{frame},{r:?})")),
                None => self.put(&format!("PLANE('',#{frame})")),
            };
            faces.push(self.face(&[ring], surface, turn != Some(true)));
        }
        [low, high]
    }
}

/// The plate with `windows` as a STEP file.
fn plate(windows: &[Vec<Wall>]) -> String {
    let mut s = Step::default();
    let mut faces = Vec::new();
    let outer: Vec<Wall> = [[-34.0, -25.0], [34.0, -25.0], [34.0, 25.0], [-34.0, 25.0]].map(|p| (p, None)).to_vec();
    let out = s.sides(&outer, false, &mut faces);
    let holes: Vec<_> = windows.iter().map(|w| s.sides(w, true, &mut faces)).collect();
    let with = |v: &[usize]| v.iter().map(|e| (*e, true)).collect::<Vec<_>>();
    let back = |v: &[usize]| v.iter().rev().map(|e| (*e, false)).collect::<Vec<_>>();
    let low = std::iter::once(back(&out[0])).chain(holes.iter().map(|h| with(&h[0]))).collect::<Vec<_>>();
    let high = std::iter::once(with(&out[1])).chain(holes.iter().map(|h| back(&h[1]))).collect::<Vec<_>>();
    for (z, bounds) in [(0.0, low), (20.0, high)] {
        let frame = s.frame([0.0, 0.0, z], [0.0, 0.0, if z > 0.0 { 1.0 } else { -1.0 }], [1.0, 0.0, 0.0]);
        let plane = s.put(&format!("PLANE('',#{frame})"));
        faces.push(s.face(&bounds, plane, true));
    }
    let all: Vec<String> = faces.iter().map(|f| format!("#{f}")).collect();
    let shell = s.put(&format!("CLOSED_SHELL('',({}))", all.join(",")));
    let solid = s.put(&format!("MANIFOLD_SOLID_BREP('plate',#{shell})"));
    let mm = s.put("( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )");
    let rad = s.put("( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) )");
    let sr = s.put("( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() )");
    let tol = s.put(&format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#{mm},'distance_accuracy_value','confusion accuracy')"));
    let context = s.put(&format!(
        "( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{tol})) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr})) REPRESENTATION_CONTEXT('','3D') )"
    ));
    let origin = s.frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let shape = s.put(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{origin},#{solid}),#{context})"));
    let app = s.put("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
    let product_context = s.put(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let product = s.put(&format!("PRODUCT('plate','plate','',(#{product_context}))"));
    let formation = s.put(&format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let definition_context = s.put(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
    let definition = s.put(&format!("PRODUCT_DEFINITION('design','',#{formation},#{definition_context})"));
    let is = s.put(&format!("PRODUCT_DEFINITION_SHAPE('','',#{definition})"));
    s.put(&format!("SHAPE_DEFINITION_REPRESENTATION(#{is},#{shape})"));
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('plate','2026-12-28T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
        s.text
    )
}

/// The outline as a DXF chain of lines and arcs. A DXF arc runs counter-clockwise: a clockwise
/// wall is written from its end to its start.
fn drawing(walls: &[Wall]) -> String {
    let angle = |c: [f64; 2], p: [f64; 2]| ((p[1] - c[1]).atan2(p[0] - c[0]).to_degrees().round() as i64).rem_euclid(360);
    let mut out = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (i, (p, arc)) in walls.iter().enumerate() {
        let q = walls[(i + 1) % walls.len()].0;
        match arc {
            None => write!(out, "0\nLINE\n8\nprofile\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", p[0], p[1], q[0], q[1]).unwrap(),
            Some((c, r)) => {
                let (from, to) = if ccw(*p, q, *c) { (*p, q) } else { (q, *p) };
                write!(out, "0\nARC\n8\nprofile\n10\n{}\n20\n{}\n40\n{r}\n50\n{}\n51\n{}\n", c[0], c[1], angle(*c, from), angle(*c, to)).unwrap();
            }
        }
    }
    out + "0\nENDSEC\n0\nEOF\n"
}

/// Run `script` beside `file`, and give the ISO, SBL and SBR files of the job `name`.
fn iso(file: (&str, &str), script: &str, name: &str) -> Result<[String; 3], String> {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("examples/agie");
    fs::create_dir_all(&at).unwrap();
    fs::write(at.join(file.0), file.1).unwrap();
    fs::write(at.join("job.camscript"), script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .current_dir(dir.path())
        .env("CAMCRAFT_NO_SEED", "1")
        .args(["script", "examples/agie/job.camscript"])
        .output()
        .unwrap();
    let job: &Path = &dir.path().join(name);
    if out.status.success() {
        Ok(["ISO", "SBL", "SBR"].map(|ext| fs::read_to_string(job.join(format!("{name}.{ext}"))).unwrap()))
    } else {
        assert!(!job.exists(), "a refused job writes no file");
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

/// `script` with each `from` replaced; a text that is not there is an error of the test.
fn with(script: &str, changes: &[(&str, &str)]) -> String {
    changes.iter().fold(script.to_owned(), |s, (from, to)| {
        assert!(s.contains(from), "{from}");
        s.replace(from, to)
    })
}

fn solid_of(walls: &[Wall], stock: &str) -> Result<[String; 3], String> {
    let script = with(SOLID, &[("die-plate.obj", "plate.step"), ("{dx: 70, dy: 70, dz: 20}", stock), ("[-5.5, 0]", "[0, -5]"), ("DIE20", "WINDOW")]);
    iso(("plate.step", &plate(&[walls.to_vec()])), &script, "WINDOW")
}

fn drawn_of(walls: &[Wall]) -> Result<[String; 3], String> {
    let script = with(DRAWN, &[("{dx: 80, dy: 60, dz: 20}", STOCK), ("[0, -7]", "[0, -5]"), ("REENT20", "WINDOW")]);
    iso(("reentrant-die.dxf", &drawing(walls)), &script, "WINDOW")
}

fn solid(r: f64) -> Result<String, String> {
    solid_of(&window(r, 0.0, 16.0), STOCK).map(|[iso, ..]| iso)
}

fn drawn(r: f64) -> Result<String, String> {
    drawn_of(&window(r, 0.0, 16.0)).map(|[iso, ..]| iso)
}

/// An L window of 32 x 20, its notch 12 x 10 at the upper right, every corner of radius `r`:
/// five corners turn left, the reentrant one turns right.
fn l_window(r: f64) -> Vec<Wall> {
    let v = [[-16.0, -10.0], [16.0, -10.0], [16.0, 0.0], [4.0, 0.0], [4.0, 10.0], [-16.0, 10.0]];
    let unit = |a: [f64; 2], b: [f64; 2]| {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    let mut out = Vec::new();
    for i in 0..v.len() {
        let (at, din, dout) = (v[i], unit(v[(i + 5) % 6], v[i]), unit(v[i], v[(i + 1) % 6]));
        let turn = if din[0] * dout[1] - din[1] * dout[0] > 0.0 { 1.0 } else { -1.0 };
        let t1 = [at[0] - din[0] * r, at[1] - din[1] * r];
        out.push((t1, Some(([t1[0] - din[1] * turn * r, t1[1] + din[0] * turn * r], r))));
        out.push(([at[0] + dout[0] * r, at[1] + dout[1] * r], None));
    }
    out
}

/// A 32 x 20 window of planar facets only: each corner of radius `r` is `n` facets.
fn faceted(r: f64, n: usize) -> Vec<Wall> {
    let corners = [(16.0 - r, 10.0 - r, 0.0f64), (r - 16.0, 10.0 - r, 90.0), (r - 16.0, r - 10.0, 180.0), (16.0 - r, r - 10.0, 270.0)];
    corners
        .iter()
        .flat_map(|&(x, y, from)| {
            (0..=n).map(move |i| {
                let t = (from + 90.0 * i as f64 / n as f64).to_radians();
                ([x + r * t.cos(), y + r * t.sin()], None)
            })
        })
        .collect()
}

#[test]
fn a_window_of_a_solid_posts_the_arcs_of_its_drawing() {
    for r in [0.5, 1.0, 3.0, 5.0, 9.0, 9.5] {
        let from_solid = solid(r).unwrap_or_else(|why| panic!("R{r} from the solid: {why}"));
        assert_eq!(from_solid.matches(" G03 ").count(), 4, "R{r}: {from_solid}");
        assert_eq!(from_solid, drawn(r).unwrap_or_else(|why| panic!("R{r} from the drawing: {why}")), "R{r}");
    }
}

/// The control leaves out an arc that is smaller than the rough offset of 0.245 mm.
#[test]
fn a_corner_that_the_control_cannot_cut_is_refused_with_the_rule_of_the_arc() {
    let why = solid(0.2).expect_err("R0.2 is smaller than the rough offset");
    assert!(why.contains("The arcs of the solid cannot be written as arcs: Native arc offset rule"), "{why}");
}

/// The writer of a die pair has straight walls only: its refusal names the way round.
#[test]
fn a_pair_of_round_windows_names_the_drawing_as_the_way_round() {
    let pair = [window(3.0, -15.0, 10.0), window(3.0, 15.0, 10.0)];
    let script = with(PAIR, &[("die-pair.obj", "die-pair.step"), ("{dx: 130, dy: 70, dz: 20}", STOCK), ("-35.5", "-15"), ("24.5", "15"), ("DUODI20", "WINDOW")]);
    let why = iso(("die-pair.step", &plate(&pair)), &script, "WINDOW").expect_err("arcs in a pair");
    assert!(why.contains("The arcs of a solid are written as arcs only in a job of one die opening. Import each opening as a DXF drawing"), "{why}");
}

/// Pins a behaviour that is green on main (#9764, after #9719): the reentrant corner of a solid
/// window posts for the first time. Mutation: in `agie_solid::walls` write `let turn = sweep;`.
#[test]
fn an_l_window_of_a_solid_posts_its_reentrant_corner_as_g02_like_its_drawing() {
    let walls = l_window(3.0);
    let from_solid = solid_of(&walls, STOCK).unwrap_or_else(|why| panic!("the solid: {why}"));
    let from_drawing = drawn_of(&walls).unwrap_or_else(|why| panic!("the drawing: {why}"));
    assert_eq!((from_solid[0].matches(" G03 ").count(), from_solid[0].matches(" G02 ").count()), (5, 1), "{}", from_solid[0]);
    assert_eq!(from_solid, from_drawing);
}

/// Pins a behaviour that is green on main: 12 facets stand 0.0203 mm off a circle of R9.5, past
/// the chord of the importer, so the walls stay straight. Mutation: add 0.02 to the chord in
/// `agie_solid_walls`: the window then posts four `G03` in place of 53 `G01`.
#[test]
fn a_window_of_twelve_facets_a_corner_keeps_its_straight_walls() {
    let [iso, ..] = solid_of(&faceted(9.5, 12), STOCK).unwrap_or_else(|why| panic!("{why}"));
    assert_eq!((iso.matches(" G03 ").count(), iso.matches(" G01 ").count()), (0, 53), "{iso}");
}

/// A stock of 260 mm in Y is past the 250 mm of travel: the refusal says so one time, and a
/// solid has no DXF to name. Mutation: in `posting_agie.rs` write `Some(arcs) => format!("{why}. {arcs}")`.
#[test]
fn a_refusal_of_a_solid_window_says_its_reason_once_and_names_no_drawing() {
    let why = solid_of(&window(3.0, 0.0, 16.0), "{dx: 68, dy: 260, dz: 20}").expect_err("the stock is past the travel");
    assert_eq!(why.matches("working span").count(), 1, "{why}");
    assert!(!why.contains("DXF"), "{why}");
}
