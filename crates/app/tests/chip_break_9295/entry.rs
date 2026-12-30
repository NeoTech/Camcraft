//! #9295 (third pre-review of #9508): how the tool gets to the first hole of an operation whose
//! holes are posted as plain moves. With the clearance plane at the R plane or under it, the
//! generator's rapid to R had no length and was dropped, so the first block of the operation was
//! the feed of the first peck. A post that writes only the end of a move then fed the tool
//! slantwise through the part, out of the hole before or out of the tool change place: the
//! Centroid mill post, a user's own post, and five lathe posts. The other mill posts were right
//! because each writes a rapid to the start of the first cut itself.
//!
//! The rule that is pinned: in every program each hole is entered from a rapid over it, at its
//! own XY, on R ([`super::hole_reader`]): with the clearance plane over, at and under R, for two
//! operations with one tool, after a tool change, for the copies of a pattern in both orders, and
//! for a canned hole that stands first, on the axis of a pecked one or beside it.
//!
//! A post can also believe a wrong height. After a canned cycle with G98 the control goes back to
//! the initial level. When the program never stated one, that is the tool change height, and the
//! Centroid mill post believes R: it left out the Z of the one rapid to R, and the first peck was
//! fed from up there, in the same operation (the round 4 sweep) and in the one after it (the
//! checker). So the path opens with three rapids: to R, over R and to R.
//!
//! Provenance: our own fixtures (common::solid_part) and our own small post. No vendor material.

use super::common::solid_part::{circle, plate_cell, rect, walls};
use super::grid::{params, post, posts, world_on, Job};
use super::hole_reader::{each_hole_is_cut, Hole as Read};
use super::holes_of;
use camcraft_app::cl::{ChipBreak, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, LoadMachine};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::options::OptionValue;
use camcraft_app::posting::post_script_with_script_options;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::tools::catalog;
use camcraft_app::{machine, model};
use flecs_ecs::prelude::World;
use std::collections::BTreeMap;

pub(super) const THICK: f64 = 20.0;
pub(super) const R: f64 = THICK + 2.0;
pub(super) const PITCH: f64 = 20.0;
/// A second tool is this much shorter than the first one, mm.
pub(super) const SHORTER: f64 = 8.0;
/// The clearance plane over R, at R and under R (and still over the stock, 0.5 mm thicker).
const PLANES: [f64; 3] = [R + 5.0, R, R - 1.0];

/// The smallest post: it writes where a move ends and nothing else, as a user's own post may.
const OWN: &str = r#"description = "Own small post"; extension = "nc";
function xyz(p) { return " X" + p.X.toFixed(3) + " Y" + p.Y.toFixed(3) + " Z" + p.Z.toFixed(3); }
function onOpen() { writeln("G21 G90"); }
function onSection() { writeln("T1 M6"); writeln("S1000 M3"); }
function onRapid() { writeln("G0" + xyz(properties)); }
function onLinear() { writeln("G1" + xyz(properties) + " F" + properties.FeedRate.toFixed(0)); }
function onClose() { writeln("M30"); }
"#;

/// A Drill operation over holes `(x, depth)`, its clearance plane at `clearance`.
pub(super) fn drill(j: &Job, at: &[(f64, f64)], clearance: f64, retract: Option<f64>) -> OpParams {
    let mut p = params(j);
    if let OpParams::Drill { bottom_z, clearance_z, holes, chip_break, .. } = &mut p {
        (*bottom_z, *clearance_z, *chip_break) = (None, Height::fixed(clearance), ChipBreak { retract });
        *holes = at.iter().map(|&(x, d)| Hole { xy: Point2::new(x, 0.0), radius: 4.0, entry_z: THICK, floor_z: THICK - d, through: false, stepped: false }).collect();
    }
    p
}

pub(super) fn job(cycle: CycleChoice) -> Job {
    Job { tool: "DR-0600", dia: 6.0, thick: THICK, r_over: R - THICK, bottom: 0.0, cycle, peck: 4.0, inch: false }
}

/// The part: a plate with three through holes in a row, and the first operation over it.
pub(super) fn first(p: OpParams, picomax: bool) -> World {
    let edge = [-1.5 * PITCH, -0.5 * PITCH, 0.5 * PITCH, 1.5 * PITCH];
    let outer: Vec<_> = edge.iter().map(|x| (*x, -30.0)).chain(edge.iter().rev().map(|x| (*x, 30.0))).collect();
    let mut f = Vec::new();
    walls(&outer, 0.0, THICK, true, &mut f);
    for x in [-PITCH, 0.0, PITCH] {
        plate_cell(&rect(x - 0.5 * PITCH, -30.0, x + 0.5 * PITCH, 30.0), Some((&circle((x, 0.0), 4.0, 48), 0.0)), 0.0, THICK, &mut f);
    }
    world_on(&job(CycleChoice::Peck), p, picomax, f, 3.0 * PITCH, Some(45.0)).unwrap_or_else(|e| panic!("{e}"))
}

pub(super) fn also(world: &World, name: &str, tool: &str, p: OpParams) {
    let mut h = History::default();
    if tool != "DR-0600" {
        let mut t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        (t.flute_len, t.shank_len) = (45.0, t.shank_len - SHORTER);
        assert!(t.shank_len > 0.0, "{tool}: a shank");
        h.execute(world, AddTool::new(world, tool, t).expect("tool"));
    }
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("plate".into()), p).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

pub(super) fn path(world: &World, name: &str) -> Toolpath {
    model::toolpath_of(world, &model::find_by_name(world, name).expect("op")).unwrap_or_else(|| panic!("{name} has no path")).path.clone()
}

/// The second operation's tool, or the copies of the first operation. After a canned one: the
/// first operation states no retract, and its hole keeps its cycle.
#[derive(Clone, Copy, Debug)]
enum Then {
    SameTool,
    OtherTool,
    Copies(PatternOrder),
    /// The first operation starts with a canned hole on the axis of a pecked one, or beside it.
    CannedFirst,
    CannedBeside,
    AfterCanned,
    AfterCannedOther,
}

/// The document and its holes in program order. `planes`: the clearance planes of the first and
/// of the second operation.
fn document(then: Then, planes: [f64; 2], retract: Option<f64>, picomax: bool) -> (World, Vec<Read>) {
    let (peck, auto) = (job(CycleChoice::Peck), job(CycleChoice::Auto));
    let clearance = planes[0];
    let one = match then {
        Then::AfterCanned | Then::AfterCannedOther => drill(&auto, &[(-PITCH, 4.0)], clearance, None),
        Then::CannedFirst => drill(&auto, &[(-PITCH, 4.0), (-PITCH, 12.0)], clearance, retract),
        Then::CannedBeside => drill(&auto, &[(-PITCH, 4.0), (0.0, 12.0)], clearance, retract),
        _ => drill(&peck, &[(-PITCH, 12.0)], clearance, retract),
    };
    let world = first(one, picomax);
    let mut holes = holes_of(&path(&world, "D1"));
    match then {
        Then::Copies(order) => {
            let mut h = History::default();
            let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 3, spacing: PITCH };
            h.execute(&world, CreatePatternFolder::new(&world, &row, order, &["D1".to_owned()]).expect("folder"));
            h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
            let one = holes[0].clone();
            holes.extend([PITCH, 2.0 * PITCH].map(|d| Read { xy: [one.xy[0] + d, one.xy[1]], ..one.clone() }));
        }
        _ => {
            let tool = if matches!(then, Then::OtherTool | Then::AfterCannedOther) { "DR-0500" } else { "DR-0600" };
            also(&world, "D2", tool, drill(&peck, &[(PITCH, 12.0)], planes[1], retract));
            holes.extend(holes_of(&path(&world, "D2")));
        }
    }
    (world, holes)
}

const LAYOUTS: [Then; 6] = [Then::SameTool, Then::OtherTool, Then::Copies(PatternOrder::ByTool), Then::Copies(PatternOrder::ByPart), Then::CannedFirst, Then::CannedBeside];

/// The Centroid mill post with its option for the initial level.
const G98: &str = "centroid-mill with G98";

fn write(world: &World, stem: &str, cps: &str, tag: &str) -> Result<String, String> {
    if !stem.starts_with(G98) {
        return post(world, cps, tag);
    }
    let nc = std::env::temp_dir().join(format!("camcraft-9295-{tag}-{}.nc", std::process::id()));
    let options = BTreeMap::from([("cycleRetract".to_owned(), OptionValue::Str("G98".into()))]);
    let r = post_script_with_script_options(world, &nc, cps, Some(&options)).map(|p| p.program);
    let _ = std::fs::remove_file(&nc);
    r
}

/// Each hole of the document is entered right in the program of each of `all`, but for the posts
/// that `main` gets wrong there (`skip`). Returns how many posts wrote a program, and the refusals.
fn entered(then: Then, planes: [f64; 2], all: &[(String, String)], tag: &str, skip: &[&str]) -> (usize, Vec<String>) {
    let docs = [document(then, planes, Some(0.2), false), document(then, planes, Some(0.2), true)];
    let (mut wrote, mut refused) = (0, Vec::new());
    for (n, (stem, cps)) in all.iter().enumerate().filter(|(_, (stem, _))| !skip.contains(&stem.as_str())) {
        let (world, holes) = &docs[usize::from(stem.starts_with("heidenhain"))];
        let program = match write(world, stem, cps, &format!("entry-{tag}-{}-{n}", planes[1])) {
            Ok(p) => p,
            Err(e) => {
                refused.push(format!("{stem}: {e}"));
                continue;
            }
        };
        each_hole_is_cut(&program, holes).unwrap_or_else(|e| panic!("{stem}, {then:?}, clearance Z{planes:?}, R Z{R}: {e}\n{program}"));
        let canned = matches!(then, Then::CannedBeside | Then::AfterCanned | Then::AfterCannedOther);
        assert!(!stem.starts_with(G98) || program.contains("G98") == canned, "the option is read where a hole is canned:\n{program}");
        wrote += 1;
    }
    (wrote, refused)
}

/// The shipped posts, the small one and Centroid with G98.
fn all_posts() -> Vec<(String, String)> {
    let mut all = posts();
    let centroid = all.iter().find(|(s, _)| s == "centroid-mill").expect("shipped").1.clone();
    all.extend([("own".into(), OWN.into()), (G98.into(), centroid)]);
    all
}

#[test]
fn each_hole_of_every_program_is_entered_from_a_rapid_over_it_at_every_clearance_plane() {
    let all = all_posts();
    std::thread::scope(|s| {
        for (i, then) in LAYOUTS.into_iter().enumerate() {
            let all = &all;
            s.spawn(move || {
                for clearance in PLANES {
                    let (wrote, refused) = entered(then, [clearance; 2], all, &i.to_string(), &[]);
                    // RichAuto writes a program for one tool and refuses the second one by name.
                    let want = if matches!(then, Then::OtherTool) { 20 } else { 21 };
                    assert_eq!(wrote, want, "{then:?}, clearance Z{clearance}: the 19 shipped mill posts, the small one and G98; refused: {refused:#?}");
                }
            });
        }
    });
}

/// The operation before states no retract and keeps its canned cycle, and the clearance planes of
/// the two differ. Beside the shipped posts: copies of the Centroid mill post, as a user has one,
/// that believe any height after such a cycle. Whatever a post believes, the path's three rapids
/// bring the tool to R.
#[test]
fn an_operation_after_a_canned_one_is_entered_on_r_whatever_height_the_post_believes() {
    let mut all = all_posts();
    let centroid = all.iter().find(|(s, _)| s == "centroid-mill").expect("shipped").1.clone();
    let belief = "cycleInitZ = zKnown ? curZ : Number(p.R);";
    assert_eq!(centroid.matches(belief).count(), 1, "the line that states what the post believes");
    for z in [R - 6.0, 0.0, R - 0.0005, R + 0.0005, R + 1.0, R + 5.0, 300.0] {
        all.push((format!("{G98}, believes Z{z}"), centroid.replace(belief, &format!("cycleInitZ = {z:?};"))));
    }
    let pairs = [[R, R], [R, R + 5.0], [R, R + 1.0], [R, R + 0.0005], [R - 0.5, R - 0.5], [R + 5.0, R], [R + 5.0, R + 5.0]];
    std::thread::scope(|s| {
        for (i, planes) in pairs.into_iter().enumerate() {
            let all = &all;
            s.spawn(move || {
                for then in [Then::AfterCanned, Then::AfterCannedOther] {
                    // The first operation is `main`'s path: the small post feeds it slantwise there (#9651).
                    let skip: &[&str] = if planes[0] > R { &[] } else { &["own"] };
                    let (wrote, refused) = entered(then, planes, all, &format!("after{i}"), skip);
                    let want = 28 - skip.len() - usize::from(matches!(then, Then::AfterCannedOther));
                    assert_eq!(wrote, want, "{then:?}, {planes:?}; refused: {refused:#?}");
                }
            });
        }
    });
}

/// The path itself: with a retract stated it opens with a rapid that ends over the first hole on
/// R, from the clearance plane or from R if that is higher, as the path of `main` does where its
/// rapid has a length, and then goes over R and back. With none stated it is the path of `main`,
/// which begins with the first cut when the clearance plane is not over R.
#[test]
fn a_path_with_a_stated_retract_opens_with_a_rapid_over_the_first_hole() {
    for clearance in PLANES {
        for then in [Then::SameTool, Then::CannedFirst, Then::CannedBeside] {
            let (world, holes) = document(then, [clearance; 2], Some(0.2), false);
            let t = path(&world, "D1");
            let over = clearance.max(R + 1.0);
            let zs: Vec<_> = t.moves[..3].iter().map(|m| (m.kind, m.from.z, m.to.z)).collect();
            let rapid = MoveKind::Rapid;
            assert_eq!(zs, [(rapid, clearance.max(R), R), (rapid, R, over), (rapid, over, R)], "{then:?}, clearance Z{clearance}");
            assert!(t.moves[..3].iter().all(|m| [[m.from.x, m.from.y], [m.to.x, m.to.y]] == [holes[0].xy; 2]));
            assert_eq!(t.cycles.iter().map(|c| c.first_move).min(), Some(3), "the first hole's chain begins after the rapids");
            assert_eq!(t.moves[3].kind, MoveKind::Plunge);
            let (plain, _) = document(then, [clearance; 2], None, false);
            let p = path(&plain, "D1");
            assert_eq!(p.moves[0].kind == MoveKind::Rapid, clearance > R, "none stated, {then:?}, clearance Z{clearance}");
            let own = usize::from(clearance > R);
            assert_eq!(p.moves[..own], t.moves[..own], "`main`'s approach stands first");
        }
    }
}

/// The approach that a lathe post writes: its blocks up to the first one that cuts (a feed, a
/// canned cycle) or states a feed, without their numbers.
fn approach(program: &str) -> Vec<String> {
    let cuts = |w: &str| matches!(w, "G01" | "G1" | "G83") || w.starts_with("CYCLE") || w.strip_prefix('F').is_some_and(|v| v.parse::<f64>().is_ok());
    let block = |l: &str| l.split_whitespace().filter(|w| !(w.starts_with('N') && w[1..].parse::<u32>().is_ok())).map(str::to_owned).collect::<Vec<_>>();
    let code = |l: &&str| !l.starts_with([';', '(']);
    program.lines().filter(code).map(block).take_while(|b| !b.iter().any(|w| cuts(w))).map(|b| b.join(" ")).collect()
}

/// A mill-turn machine, the hole on the centre line, each shipped lathe post. `main` refuses the
/// canned cycle there when the clearance plane is not over R (on four posts because it is the
/// section's first motion), since the post does not know where the tool stands. The path now says
/// it: the program's approach is, block for block, the one that `main` writes for the same
/// operation with nothing stated and its clearance plane over R. Two rapids of Z alone follow it.
#[test]
fn a_lathe_post_approaches_the_hole_as_it_does_from_a_clearance_plane_over_r() {
    let options = |stem: &str| -> Option<BTreeMap<String, OptionValue>> {
        let said: &[(&str, &str)] = match stem {
            "sinumerik-lathe" => &[("toolChangeMode", "direct"), ("toolChangeFixedPoint", "fp1")],
            "doosan-puma-lathe" => &[
                ("gcodeSystem", "A"),
                ("machineUnits", "mm"),
                ("dpiMode", "1"),
                ("leastInputIncrement", "0.001mm"),
                ("tWordDigits", "4"),
                ("spindlePWord", "none"),
                ("extendedOffsets", "0"),
                ("g76Format", "two-block"),
            ],
            _ => return None,
        };
        Some(said.iter().map(|(k, v)| ((*k).to_owned(), OptionValue::Str((*v).to_owned()))).collect())
    };
    let run = |clearance: f64, retract: Option<f64>, stem: &str, cps: &str| {
        let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], clearance, retract), false);
        let mut h = History::default();
        let mch = machine::parse_mch(include_str!("../../../../assets/machines/millturn.mch")).expect("the mill-turn");
        h.execute(&world, LoadMachine::new(&world, "millturn.mch".into(), Some(mch)).expect("machine"));
        h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
        let nc = std::env::temp_dir().join(format!("camcraft-9295-entry-{stem}-{clearance}-{}-{}.nc", retract.is_some(), std::process::id()));
        let r = post_script_with_script_options(&world, &nc, cps, options(stem).as_ref()).map(|p| p.program);
        let _ = std::fs::remove_file(&nc);
        r
    };
    let lathes: Vec<_> = posts().into_iter().filter(|(s, _)| s.ends_with("-lathe")).collect();
    assert_eq!(lathes.len(), 6, "the shipped lathe posts");
    let mut same = 0;
    for (stem, cps) in &lathes {
        let main = run(PLANES[0], None, stem, cps).map(|p| approach(&p));
        for clearance in PLANES {
            let program = run(clearance, Some(0.2), stem, cps).unwrap_or_else(|e| panic!("{stem}, clearance Z{clearance}: refused: {e}"));
            let got = approach(&program);
            let (own, two) = got.split_at(got.len() - 2);
            let z = |b: &String| b.split_whitespace().find_map(|w| w.strip_prefix('Z')).and_then(|v| v.parse::<f64>().ok());
            assert_eq!([z(&two[0]), z(&two[1])], [Some(clearance.max(R + 1.0)), Some(R)], "{stem}, clearance Z{clearance}: over R and back:\n{program}");
            assert!(own.iter().rev().take(2).any(|b| z(b) == Some(R) && b.contains("G0")), "{stem}, clearance Z{clearance}: first to R:\n{program}");
            match &main {
                Ok(want) => assert_eq!(own, want, "{stem}, clearance Z{clearance}:\n{program}"),
                // The Puma post refuses `main`'s G83 on this machine file for a word that plain moves do not have.
                Err(e) => assert!(stem == "doosan-puma-lathe" && e.contains("g83PeckMode"), "{stem}: {e}"),
            }
            same += usize::from(main.is_ok());
        }
    }
    assert_eq!(same, 15, "five lathe posts write `main`'s approach at three clearance planes");
}
