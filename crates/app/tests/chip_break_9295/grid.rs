//! #9295, the comparison grid: a seeded grid of Drill jobs that state no chip-break retract,
//! posted through every shipped post. With `CAMCRAFT_9295_GRID_OUT` set, each program (or its
//! refusal) is written to that directory, one file for each job and post; the same file run on
//! `origin/main` writes the other side, and the two directories must be equal byte for byte.
//!
//! Provenance: our own harness over our own fixtures (common::solid_part). No vendor material.

use super::common::solid_part::{circle, plate, rect};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock, SetUnits};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::units::Unit;
use flecs_ecs::prelude::World;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The jobs of the grid.
pub const JOBS: usize = 760;

/// A small seeded generator (xorshift64*): the grid is the same on every host and every tree.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[(self.next() % of.len() as u64) as usize]
    }
    /// A length in `lo..hi` on a 0.05 mm raster.
    fn len(&mut self, lo: f64, hi: f64) -> f64 {
        let steps = ((hi - lo) / 0.05).round().max(1.0) as u64;
        lo + (self.next() % steps) as f64 * 0.05
    }
}

/// One job: a plate with one hole, a catalog drill, a cycle and its numbers.
pub struct Job {
    pub tool: &'static str,
    pub dia: f64,
    pub thick: f64,
    pub r_over: f64,
    pub bottom: f64,
    pub cycle: CycleChoice,
    pub peck: f64,
    pub inch: bool,
}

pub fn jobs() -> Vec<Job> {
    let mut r = Rng(0x9295_0000_C0FF_EE01);
    let tools = [("DR-0300", 3.0), ("DR-0400", 4.0), ("DR-0600", 6.0), ("DR-0800", 8.0), ("DR-1000", 10.0)];
    let cycles = [CycleChoice::Peck, CycleChoice::Peck, CycleChoice::Peck, CycleChoice::Auto, CycleChoice::Auto, CycleChoice::Deep, CycleChoice::Drill];
    (0..JOBS)
        .map(|_| {
            let (tool, dia) = r.pick(&tools);
            let thick = r.len(4.0, 45.0);
            Job {
                tool,
                dia,
                thick,
                r_over: r.len(0.5, 4.0),
                bottom: r.len(0.5, (thick - 0.5).max(0.6)),
                cycle: r.pick(&cycles),
                peck: r.pick(&[0.0, 0.0, 0.3, 0.5, 0.8, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0]),
                inch: r.next().is_multiple_of(5),
            }
        })
        .collect()
}

pub fn params(j: &Job) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(j.thick + 25.0),
        retract_z: None,
        top_z: Height::fixed(j.thick + j.r_over),
        bottom_z: Some(Height::fixed(j.bottom)),
        cycle: j.cycle,
        peck: j.peck,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: j.dia / 2.0 + 1.0, entry_z: j.thick, floor_z: 0.0, through: false, stepped: false }],
        cross: Vec::new(),
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None, chip_break: Default::default(),
    }
}

/// The job's document with its operation generated, or the refusal on the way.
pub fn world_of(j: &Job, p: OpParams, picomax: bool) -> Result<World, String> {
    let mut f = Vec::new();
    plate(&rect(-30.0, -30.0, 30.0, 30.0), Some((&circle((0.0, 0.0), j.dia / 2.0 + 1.0, 48), 0.0)), 0.0, j.thick, &mut f);
    world_on(j, p, picomax, f, 60.0, None)
}

/// [`world_of`] on the part `f` (the facets of a plate from Z0 to the job's thickness), in a
/// stock `dx` wide; `flute` is a long-series drill's flute length in place of the catalog's.
pub fn world_on(j: &Job, p: OpParams, picomax: bool, f: Vec<camcraft_app::geometry::Triangle>, dx: f64, flute: Option<f64>) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(f)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy: 60.0, dz: j.thick + 0.5 }, Default::default()).map_err(|e| format!("{e:?}"))?);
    if picomax {
        let m = camcraft_app::machine::parse_mch(include_str!("../../../../assets/machines/fehlmann-picomax55.mch")).map_err(|e| e.to_string())?;
        h.execute(&world, LoadMachine::new(&world, "fehlmann-picomax55.mch".into(), Some(m)).map_err(|e| format!("{e:?}"))?);
    }
    if j.inch {
        h.execute(&world, SetUnits::new(&world, Unit::Inches).map_err(|e| format!("{e:?}"))?);
    }
    let mut t = catalog().into_iter().find(|(n, _)| *n == j.tool).map(|(_, t)| t).ok_or("catalog")?;
    if let Some(len) = flute {
        t.flute_len = len;
    }
    h.execute(&world, AddTool::new(&world, j.tool, t).map_err(|e| format!("{e:?}"))?);
    h.execute(&world, CreateOperation::new(&world, "D1", j.tool, SrcRef::Entity("plate".into()), p).map_err(|e| format!("create: {e:?}"))?);
    h.execute(&world, GenerateOperation::new(&world, "D1").map_err(|e| format!("generate: {e:?}"))?);
    Ok(world)
}

/// Every shipped post: `(stem, text)`, in name order.
pub fn posts() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
    let mut v: Vec<(String, String)> = std::fs::read_dir(&dir)
        .expect("the post folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "cps"))
        .map(|p| (p.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned(), std::fs::read_to_string(&p).expect("a post").replace("\r\n", "\n")))
        .collect();
    v.sort();
    v
}

/// Post `world` through `cps`: the program, or the refusal.
pub fn post(world: &World, cps: &str, tag: &str) -> Result<String, String> {
    let nc: PathBuf = std::env::temp_dir().join(format!("camcraft-9295-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&nc);
    let r = posting::post_script(world, &nc, cps).map(|p| p.program);
    let _ = std::fs::remove_file(&nc);
    r
}

#[test]
#[ignore = "heavy lane (#9295 2d/drill): 760 documents through every shipped post, over its 60 s budget in debug - run with --release -- --ignored"]
fn the_default_grid_posts_and_writes_its_programs_for_the_main_comparison() {
    let out = std::env::var_os("CAMCRAFT_9295_GRID_OUT").map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).expect("the output directory");
    }
    let posts = posts();
    let all = jobs();
    let (posted, pecked) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let lanes = std::thread::available_parallelism().map_or(2, usize::from).min(32);
    std::thread::scope(|s| {
        for lane in 0..lanes {
            let (posts, all, out, posted, pecked) = (&posts, &all, &out, &posted, &pecked);
            s.spawn(move || {
                for (i, j) in all.iter().enumerate().filter(|(i, _)| i % lanes == lane) {
                    let worlds = [world_of(j, params(j), false), world_of(j, params(j), true)];
                    for (stem, cps) in posts {
                        let text = match &worlds[usize::from(stem.starts_with("heidenhain"))] {
                            Ok(w) => match post(w, cps, &format!("grid-{i}-{stem}")) {
                                Ok(program) => {
                                    posted.fetch_add(1, Ordering::Relaxed);
                                    pecked.fetch_add(usize::from(program.contains("G73")), Ordering::Relaxed);
                                    format!("OK\n{program}")
                                }
                                Err(why) => format!("REFUSED\n{why}\n"),
                            },
                            Err(why) => format!("NO PATH\n{why}\n"),
                        };
                        if let Some(dir) = out {
                            std::fs::write(dir.join(format!("{i:04}-{stem}.txt")), text).expect("write");
                        }
                    }
                }
            });
        }
    });
    let (posted, pecked) = (posted.into_inner(), pecked.into_inner());
    println!("grid: {JOBS} jobs x {} posts, {posted} programs, {pecked} with a G73", posts.len());
    assert!(posted >= 500 && pecked >= 100, "the grid must post: {posted} programs, {pecked} with a G73");
}
