//! Pins of `new_arc_choice` (#8738) for a sketch contour: its closed chains are planned
//! on the part threads, and each follows the rule of the job there too.
//! Provenance: our own fixture, the hole of `new_arc_choice_tests` as sketch outlines.

use std::fmt::Write as _;

use super::super::{collect_job, run_both, run_job};
use super::*;
use super::tests::{CHORDS, Script, between};
use crate::commands::{DxfOptions, History, ImportDxf, ImportModel, SelectPost};
use crate::links::Links;
use crate::machining2d::Side;
use crate::schema::Operation;
use crate::{model, sketch, world::new_world};
use camcraft_motion::parallel::batch_map;
use serde_json::json;

/// What the document has beside the sketch.
#[derive(Clone, Copy, Default)]
struct With<'a> {
    /// A plate round each hole. Its bowed wall stands this much (mm) in the hole.
    plates: Option<f64>,
    script: Option<&'a Script>,
    tilt: Option<Tilt>,
    /// How far (mm) the stock stands over the Top.
    over: f64,
    /// The side is Auto, which is the outside of one chain.
    outside: bool,
}

fn job(tag: &str, n: usize) -> GenJob {
    collected(tag, n, With::default()).expect("a job")
}

/// A closed outline.
type Ring = Vec<[f64; 2]>;

/// A hole of the sketch, and the posts that stand in it: the outline of each, and its
/// bottom and top. All is about the origin of the hole.
struct Cell {
    hole: Ring,
    posts: Vec<(Ring, (f64, f64))>,
}

/// `n` points on a circle of radius `r` about `c`.
fn ring(r: f64, n: u32, c: [f64; 2]) -> Ring {
    (0..n).map(|k| std::f64::consts::TAU * f64::from(k) / f64::from(n)).map(|a| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect()
}

/// The job of a contour in `n` holes of a sketch, 130 mm apart, each with a box on its
/// lower side. That side bows out with R40, in 200 lines that are 0.0004 mm deep.
fn collected(tag: &str, n: usize, more: With) -> Result<GenJob, GenError> {
    let y = (40.0f64 * 40.0 - 30.0 * 30.0).sqrt();
    let (a0, a1) = ((-y).atan2(-30.0), (-y).atan2(30.0));
    let mut hole: Ring = (0..=200).map(|k| a0 + (a1 - a0) * f64::from(k) / 200.0).map(|a| [40.0 * a.cos(), y + 40.0 * a.sin()]).collect();
    hole.extend([[30.0, 40.0], [0.0, 40.0], [-30.0, 40.0]]);
    let ([x0, y0], [x1, y1]) = if more.outside { ([-25.4, -20.7], [-11.4, -14.7]) } else { ([-35.0, -17.0], [3.0, 5.0]) };
    let cells: Vec<Cell> = (0..n).map(|_| Cell { hole: hole.clone(), posts: vec![(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], (-5.0, 20.0))] }).collect();
    let plates = more.plates.map(|inset| {
        let bow = 1.0 - inset / 40.0;
        let inner: Ring = hole.iter().enumerate().map(|(i, &[x, h])| if i > 200 { [x, h] } else { [bow * x, y + bow * (h - y)] }).collect();
        vec![inner; n]
    });
    document(tag, &cells, plates.as_deref(), None, more)
}

/// The job of a contour in two round holes of a plate, with two posts in each. The mesh of
/// the plate, which is the stock too, has the known chord error `coarse` (mm).
fn round_holes(tag: &str, coarse: Option<f64>) -> GenJob {
    let cell = |r, n, [x, y]: [f64; 2], top| {
        let post = |c| (ring(3.0, 12, c), (-12.0, top));
        Cell { hole: ring(r, n, [0.0; 2]), posts: vec![post([x, y]), post([-x, -y])] }
    };
    let cells = [cell(16.0, 418, [10.07338, 0.0], 20.0), cell(13.0, 348, [7.22728, 0.06525], 4.0)];
    let holes: Vec<_> = cells.iter().map(|c| c.hole.clone()).collect();
    document(tag, &cells, Some(&holes), Some(coarse), With::default()).expect("a job")
}

/// The job of a contour in the holes of `cells`, 130 mm apart. `plates` are the holes of
/// the plates round them. With `part` the plates are one part and the stock, and the mesh
/// has this known chord error.
fn document(tag: &str, cells: &[Cell], plates: Option<&[Ring]>, part: Option<Option<f64>>, more: With) -> Result<GenJob, GenError> {
    let n = cells.len();
    let (world, mut h) = (new_world(), History::default());
    let place = |k: usize, [x, y]: [f64; 2]| [60.0 + 130.0 * k as f64 + x, 40.0 + y];
    let mut load = |name: &str, text: String, chord| {
        let file = std::env::temp_dir().join(format!("camcraft-8738-sketch-{}-{tag}-{name}.stl", std::process::id()));
        std::fs::write(&file, text).expect("the plate");
        h.execute(&world, ImportModel::new(&file).expect("the plate reads").renamed(name).with_fidelity(chord));
        let _ = std::fs::remove_file(&file);
    };
    let plate = |(k, hole): (usize, &Ring)| {
        let out: Ring = hole.iter().map(|&[x, y]| (x, y - 13.0)).map(|(x, y)| (x, y, 45.0 / x.abs().max(y.abs()))).map(|(x, y, s)| place(k, [s * x, 13.0 + s * y])).collect();
        between(&out, &hole.iter().map(|&p| place(k, p)).collect::<Vec<_>>(), (0.0, 10.0), None)
    };
    let plates = plates.unwrap_or_default().iter().enumerate().map(plate);
    match part {
        Some(chord) => load("part", plates.collect(), chord),
        None => plates.enumerate().for_each(|(k, text)| load(&format!("plate{k}"), text, None)),
    }
    if part.is_none() {
        load("raw", between(&[[0.0, 0.0], [130.0 * n as f64, 0.0], [130.0 * n as f64, 100.0], [0.0, 100.0]], &[[60.0, 40.0]], (0.0, 10.0), None), None);
    }
    let mut items = Vec::new();
    for (k, cell) in cells.iter().enumerate() {
        for (i, (outline, z)) in cell.posts.iter().enumerate() {
            let m = outline.len() as f64;
            let middle = outline.iter().fold([0.0; 2], |[x, y], p| [x + p[0] / m, y + p[1] / m]);
            let name = format!("item{k}-{i}");
            load(&name, between(&outline.iter().map(|&p| place(k, p)).collect::<Vec<_>>(), &[place(k, middle)], *z, None), None);
            items.push(name);
        }
    }
    // The bowed holes have a tool of 6 mm, the round ones of 8 mm.
    let d = if part.is_some() { 8.0 } else { 6.0 };
    let tool = json!({ "name": "t", "definition": { "kind": "end_mill", "diameter": d, "corner_r": 0.0, "flutes": 2, "flute_len": 16.0, "shank_d": d, "shank_len": 30.0,
        "holder_d": 28.0, "holder_len": 20.0, "rpm": 9000.0, "feed": 900.0, "material_group": "aluminum", "tool_material": "carbide" } });
    for (name, args) in [("set_stock", json!({ "from_model": if part.is_some() { "part" } else { "raw" } })), ("set_raw_stock_only", json!({ "on": part.is_none() })), ("add_tool", tool)] {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
        let reply = crate::mcp::answer_live(&world, &mut h, None, &line).reply.expect("a reply");
        assert!(reply.contains("\"isError\":false"), "{reply}");
    }
    let mut dxf = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (k, cell) in cells.iter().enumerate() {
        write!(dxf, "0\nLWPOLYLINE\n8\nholes\n90\n{}\n70\n1\n", cell.hole.len()).expect("text");
        for [x, y] in cell.hole.iter().map(|&p| place(k, p)) {
            write!(dxf, "10\n{x:.9}\n20\n{y:.9}\n").expect("text");
        }
    }
    if let Some(script) = more.script {
        h.execute(&world, SelectPost::new(&world, script.post()).expect("a post"));
    }
    let file = std::env::temp_dir().join(format!("camcraft-8738-sketch-{}-{tag}.dxf", std::process::id()));
    std::fs::write(&file, dxf + "0\nENDSEC\n0\nEOF\n").expect("the sketch");
    let import = ImportDxf::new(&world, None, &file, &DxfOptions::default());
    let _ = std::fs::remove_file(&file);
    h.execute(&world, import.expect("the sketch reads"));
    let mut picks = Vec::new();
    for entity in items {
        let faces = model::features_of(&world, &model::find_by_name(&world, &entity).expect("the item")).expect("faces").faces.clone();
        picks.extend(faces.iter().map(|f| GeoSel { entity: entity.clone(), feature: FeatureSel::Face(f.id) }));
    }
    let name = sketch::sketches(&world).swap_remove(0).0;
    let (_, sk) = sketch::find(&world, &name).expect("the sketch");
    let chains = sk.data.chains();
    let src = chains.all().map(|c| GeoSel { entity: name.clone(), feature: FeatureSel::SketchChain(c.id()) }).collect::<Vec<_>>();
    assert_eq!(src.len(), n);
    let mut params = seed_params(OpType::Contour.ordinal());
    let OpParams::Contour { side, top_z, bottom_z, retract_z, clearance_z, stepdown, tolerance, stock_to_leave, climb, tab_count, lead, entry, links, tilt, .. } = &mut params else { panic!("a contour") };
    let at_side = if more.outside { Side::Auto } else { Side::Inside };
    (*side, *stepdown, *tolerance, *stock_to_leave, *climb, *tab_count) = (at_side, 5.0, 0.01, 0.0, part.is_some(), 0);
    *tilt = more.tilt;
    (*lead, *entry, *links) = (machining2d::Lead::None, crate::machining3d::Entry3D::Plunge, Links::PLANAR);
    for (z, at) in [(top_z, 10.0 - more.over), (bottom_z, 0.0), (retract_z, 12.0), (clearance_z, 35.0)] {
        *z = Height::of(HeightReference::Fixed, at);
    }
    let area = AreaControls { do_not_touch: DoNotTouch { clearance: 1.0, picks }, ..Default::default() };
    let op = Operation { tool: "t".into(), src: SrcRef::Selection(src), params, stamp: None, setup: None, area, coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None };
    collect_job(&world, &op, "C")
}

fn arcs(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.arc.is_some()).count()
}

fn gouges(found: &[Warning]) -> usize {
    found.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count()
}

fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("a pool")
}

/// What `run` gives of `job` on one part thread, on four, and in a round of two jobs.
fn each_way(job: &GenJob, run: impl Fn(GenJob) -> Made + Sync) -> [Made; 3] {
    let round = pool(4).install(|| batch_map(vec![job.clone(), job.clone()], |_, j| run(j)));
    [pool(1).install(|| run(job.clone())), pool(4).install(|| run(job.clone())), round.into_iter().next().expect("a job")]
}

/// The answer of the job with no new arc, on one thread.
fn lines(job: &GenJob) -> (Toolpath, Vec<Warning>) {
    let mut one = job.clone();
    one.chorded = true;
    pool(1).install(|| run_job(one)).expect("a path")
}

#[test]
fn the_chains_of_a_sketch_have_the_same_path_on_each_number_of_threads() {
    let one = job("same", 4);
    let [serial, threads, round] = each_way(&one, run_job);
    let (new, old) = (arcs(&serial.as_ref().expect("a path").0), arcs(&lines(&one).0));
    assert!(new > old, "control: there are new arcs: {new}, {old}");
    assert!(threads == serial, "four threads give another path");
    assert!(round == serial, "a round of jobs gives another path");
}

#[test]
fn a_sketch_under_a_script_of_chords_has_no_new_arc_on_each_number_of_threads() {
    let script = Script::new("sketch");
    let one = |tag| collected(tag, 4, With { script: Some(&script), ..With::default() }).expect("a job");
    let old = lines(&one("lines"));
    let new = |tag| each_way(&one(tag), run_job).map(|m| m.expect("a path"));
    assert!(new("arcs").iter().all(|(t, _)| arcs(t) > arcs(&old.0)), "control: LinuxCNC's own script has arcs");
    script.write(CHORDS);
    let of = new("chords");
    assert_eq!(of.each_ref().map(|(t, _)| arcs(t)), [arcs(&old.0); 3], "arcs with 1 thread, with 4, in a round");
    assert!(of.iter().all(|m| *m == old), "and the path of the lines");
}

/// The other case with chords, a tilted plane, takes no sketch at all.
#[test]
fn a_sketch_in_a_tilted_plane_is_refused() {
    let tilt = Some(Tilt { basis_version: 1, a_deg: 5.0, b_deg: 0.0, origin: [0.0; 3] });
    let no = collected("tilted", 4, With { tilt, ..With::default() }).err().expect("a refusal").to_string();
    assert!(no.contains("a 3+2 tilted operation is not supported on DXF profile"), "{no}");
}

/// A gouge is a cut more than 0.01 mm deep. The wall stands 0.0088 mm in the hole, and
/// a new arc goes up to 0.0004 mm deeper than its lines: it gouges where they do not.
#[test]
fn a_gouge_of_the_arcs_gives_a_sketch_its_lines_on_each_number_of_threads() {
    let near = collected("near", 4, With { plates: Some(0.0088), ..With::default() }).expect("a job");
    let (ours, found) = run_both(near.clone()).expect("a path");
    let old = lines(&near);
    assert!(gouges(&found) > gouges(&old.1) && arcs(&ours) > arcs(&old.0), "control: the arcs gouge more: {found:?}, {:?}", old.1);
    for made in each_way(&near, run_job) {
        assert!(made.as_ref() == Ok(&old), "{} arcs, {:?}", made.as_ref().map_or(0, |(t, _)| arcs(t)), made.as_ref().map(|(_, found)| found));
    }
    let fine = collected("fine", 4, With { plates: Some(0.0), ..With::default() }).expect("a job");
    for made in each_way(&fine, run_job) {
        let (path, found) = made.expect("a path");
        assert!(path.moves == ours.moves && gouges(&found) == 0, "{found:?}");
    }
}

#[test]
fn a_finding_of_the_arcs_gives_a_sketch_its_lines_on_each_number_of_threads() {
    let one = job("finding", 4);
    let (old, _) = lines(&one);
    let says = |j| settled(j, |j| {
        let (path, _) = run_both(j)?;
        let found = if arcs(&path) > arcs(&old) { vec![Warning::Gouge { at: 0 }] } else { vec![] };
        Ok((path, found))
    });
    let of = each_way(&one, says).map(|m| m.expect("a path"));
    assert_eq!(of.each_ref().map(|(_, found)| found.len()), [0; 3], "findings with 1 thread, with 4, in a round");
    assert!(of.iter().all(|(t, _)| t.moves == old.moves), "and the path of the lines");
}

/// A lost program: with more than one part thread these two holes kept the arcs, and the
/// post was held. The mesh leaves the gouge check 0.0023 mm, which the lines keep.
#[test]
fn a_coarse_plate_with_two_holes_posts_its_lines_on_each_number_of_threads() {
    let one = round_holes("coarse", Some(0.012662));
    let (ours, found) = run_both(one.clone()).expect("a path");
    let old = lines(&one);
    assert!(gouges(&found) > 0 && old.1.is_empty() && arcs(&ours) > arcs(&old.0), "control: only the arcs gouge: {found:?}, {:?}", old.1);
    for made in each_way(&one, run_job) {
        assert!(made.as_ref() == Ok(&old), "{:?}", made.map(|(t, found)| (arcs(&t), found)));
    }
}

/// A member of a pattern folder makes a path as an operation in no folder too.
#[test]
fn both_paths_of_a_member_have_the_lines_in_a_run_without_new_arcs() {
    let mut one = job("member", 4);
    one.alone = Some(Box::new(one.clone()));
    let member = with(one.clone(), &NewArcs::none());
    let alone = run_both(*member.alone.expect("the job in no folder")).expect("a path").0;
    let old = lines(&one).0;
    assert!(arcs(&run_job(one).expect("a path").0) > arcs(&old), "control: there are new arcs");
    assert_eq!(alone.moves, old.moves);
}

/// The stock stands over the Top. So each chain is planned a second time, on the thread of
/// the job, and that plan has the choice of the job too. A chain that is cut on its outside
/// is planned with no part thread.
#[test]
fn a_chain_that_is_planned_again_has_the_choice_too() {
    for (n, outside, over) in [(4, false, 5.0), (1, true, 5.0), (1, true, 0.0)] {
        let one = collected(&format!("again{n}-{over}"), n, With { over, outside, ..With::default() }).expect("a job");
        let old = lines(&one);
        let ours = run_job(one.clone()).expect("a path").0;
        let high = old.0.moves.iter().any(|m| m.kind != crate::cl::MoveKind::Rapid && m.from.z > 10.5 - over);
        assert!(over == 0.0 || high, "control: the entry knows the stock");
        assert!(arcs(&ours) > arcs(&old.0), "control: there are new arcs");
        let says = |job| settled(job, |j| {
            let (t, _) = run_both(j)?;
            let found = if arcs(&t) > arcs(&old.0) { vec![Warning::Gouge { at: 0 }] } else { vec![] };
            Ok((t, found))
        });
        for made in each_way(&one, says) {
            let (t, found) = made.expect("a path");
            assert!(found.is_empty() && t.moves == old.0.moves, "{} arcs for {}", arcs(&t), arcs(&old.0));
        }
    }
}
