use camcraft_app::geometry::{Point3, Triangle};
use camcraft_motion::drilling::{recognize, recognize_counterbores};

#[test]
fn diag() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let (mesh, _) = camcraft_app::geometry::import::step::parse_with_chord(&std::fs::read(p).unwrap()).unwrap();
    let tris: Vec<Triangle> = mesh.facets.to_vec();
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    let (mut ylo, mut yhi) = (f64::MAX, f64::MIN);
    for t in &tris { for q in [t.a, t.b, t.c] { lo = lo.min(q.z); hi = hi.max(q.z); ylo = ylo.min(q.y); yhi = yhi.max(q.y);} }
    eprintln!("z {lo}..{hi} y {ylo}..{yhi} n={}", tris.len());
    let show = |tag: &str, v: &[Triangle]| {
        let hs = recognize(v);
        eprintln!("{tag}: {} holes", hs.len());
        for c in recognize_counterbores(v) { eprintln!("  {tag} RING xy=({:.3},{:.3}) r={:.3} z={:.3}..{:.3} hole_r={:.3} mouth={}", c.xy.x, c.xy.y, c.radius, c.floor_z, c.entry_z, c.hole_radius, c.at_mouth); }
        for h in &hs { eprintln!("  {tag} xy=({:.3},{:.3}) r={:.3} entry={:.3} floor={:.3} through={} stepped={}", h.xy.x, h.xy.y, h.radius, h.entry_z, h.floor_z, h.through, h.stepped); }
    };
    show("model", &tris);
    let f = |q: Point3| Point3::new(q.x, ylo + yhi - q.y, lo + hi - q.z);
    let flipped: Vec<Triangle> = tris.iter().map(|t| Triangle::new(f(t.a), f(t.c), f(t.b))).collect();
    show("flipped-mirror", &flipped);
    let g = |q: Point3| Point3::new(q.x, ylo + yhi - q.y, lo + hi - q.z);
    let rot: Vec<Triangle> = tris.iter().map(|t| Triangle::new(g(t.a), g(t.b), g(t.c))).collect();
    show("flipped-rot", &rot);
}
