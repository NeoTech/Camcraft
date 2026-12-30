//! #9295: a Peck hole with a stated chip-break retract reaches every post as the plain moves
//! of its chain - no cycle record, so no post writes a canned chip-break cycle (G73 and its
//! like), whose back-off the control fixes or takes from a machine parameter. The audit runs
//! one such hole (peck 0.3 mm, retract 0.2 mm) through each shipped mill post and reads the
//! program back: it holds the chain's Z positions in order, each hop 0.2 mm, and no
//! canned-cycle word; or the post refuses by name (the list of those is pinned and empty).
//! A hole that states no retract keeps its cycle record: the program it posted before.
//!
//! Provenance: our own audit over the shipped posts; the cycle words are the public RS-274 /
//! ISO 6983 canned cycles, Siemens CYCLE8x calls and the Klartext CYCL DEF / CYCL CALL words.
//!
//! Gate map: covers assets/posts/*.cps (the chain of a hole), camcraft_post::post::deep_chain,
//! camcraft_post::post::engine.

use super::deep_peck_chain::{cycle_words, mill, posts, read, z_words, LATHE_POSTS, NO_MILL_DRILLING};
use camcraft_post::cl::{ChipBreak, Cycle, CycleKind, MoveKind, PathBuilder, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{cnc, dump, engine, Dump};

const R: f64 = 1.0;
const HOP_PLANE: f64 = 5.0;
const BOTTOM: f64 = -2.0;
const PECK: f64 = 0.3;

/// The mill posts that refuse the chain by name. None: every one writes it.
const REFUSE_THE_CHAIN: [&str; 0] = [];

/// The posts that write a canned chip-break cycle for a hole that states no retract.
const G73_POSTS: [&str; 9] = ["centroid-mill", "doosan-dnm", "fanuc", "grblhal", "haas", "linuxcnc", "mach3", "mach4", "mazak"];

/// The Z positions of the chain from the first peck to the return to R, as motion makes them.
fn chain_zs(retract: f64) -> Vec<f64> {
    let mut zs = Vec::new();
    let mut t = (R - PECK).max(BOTTOM);
    loop {
        zs.push(t);
        if t <= BOTTOM + 1e-9 {
            break;
        }
        zs.push((t + retract).min(R));
        t = (t - PECK).max(BOTTOM);
    }
    zs.push(R);
    zs.iter().map(|z| (z * 1000.0).round() / 1000.0).collect()
}

/// One Peck hole (R 1, bottom -2, peck 0.3) whose chain hops `hop`; `stated` is what the cycle carries.
fn program(hop: f64, stated: Option<f64>) -> Toolpath {
    let at = |z: f64| Point3::new(10.0, 10.0, z);
    let mut b = PathBuilder::new(at(HOP_PLANE));
    b.push(MoveKind::Rapid, at(R), None);
    let fm = b.moves_len();
    let zs = chain_zs(hop);
    for (i, z) in zs.iter().enumerate() {
        let plunge = i % 2 == 0 && i + 1 < zs.len();
        b.push(if plunge { MoveKind::Plunge } else { MoveKind::Rapid }, at(*z), plunge.then_some(100.0));
    }
    b.push_cycle(Cycle {
        kind: CycleKind::Peck,
        xy: Point2::new(10.0, 10.0),
        r_z: R,
        bottom_z: BOTTOM,
        entry_z: 0.0,
        peck: PECK,
        dwell: 0.0,
        first_move: fm,
        deep: None,
        chip_break: ChipBreak { retract: stated },
    });
    b.push(MoveKind::Rapid, at(HOP_PLANE), None);
    b.finish()
}

fn stream(hop: f64, stated: Option<f64>) -> String {
    let d = Dump {
        op_name: "Peck",
        tool_number: 4,
        tool_name: "DRILL 3",
        tool_kind: "drill",
        tool_diameter: 3.0,
        rpm: 2400.0,
        clearance_z: HOP_PLANE,
        retract_z: HOP_PLANE,
        top_z: 0.0,
        stock: [-50.0, 50.0, -50.0, 50.0],
        stock_top_z: 0.0,
        stock_bottom_z: Some(-30.0),
        ..Dump::default()
    };
    cnc::serialize(&dump(&program(hop, stated), &d))
}

/// Whether `zs` holds `want` as one unbroken run (each within 0.6 of the last posted decimal).
fn holds_run(zs: &[f64], want: &[f64], scale: f64) -> bool {
    zs.windows(want.len()).any(|w| w.iter().zip(want).all(|(z, v)| (z - v / scale).abs() < 6e-5 * if scale > 1.0 { 1.0 } else { 10.0 }))
}

fn mill_posts() -> Vec<String> {
    posts().into_iter().filter(|s| !NO_MILL_DRILLING.contains(&s.as_str()) && !LATHE_POSTS.contains(&s.as_str())).collect()
}

#[test]
fn every_mill_post_makes_the_stated_hop_with_plain_moves_or_refuses_by_name() {
    for retract in [0.2, 0.05, 1.0, 2.5] {
        let text = stream(retract, Some(retract));
        assert!(!text.contains("CYCLE"), "the dump hands no cycle record to a post for this hole:\n{text}");
        assert!(text.contains("PARAM DeepPeckChain true"), "the section is marked as a chain of plain moves:\n{text}");
        let want = chain_zs(retract);
        let mut refused: Vec<String> = Vec::new();
        for stem in mill_posts() {
            let out = match engine::run(&read(&format!("assets/posts/{stem}.cps")), &mill(&stem), &text) {
                Ok(o) if o.warnings.is_empty() => o,
                Ok(o) => {
                    refused.push(format!("{stem}: {:?}", o.warnings));
                    continue;
                }
                Err(e) => {
                    refused.push(format!("{stem}: {e}"));
                    continue;
                }
            };
            assert!(cycle_words(&out.program).is_empty(), "{stem} wrote a canned cycle: {:?}\n{}", cycle_words(&out.program), out.program);
            let zs = z_words(&out.program);
            assert!(holds_run(&zs, &want, 1.0), "{stem}, retract {retract}: the program does not make the chain {want:?}; its Z words: {zs:?}\n{}", out.program);
        }
        let names: Vec<&str> = refused.iter().map(|r| r.split(':').next().unwrap_or("")).collect();
        assert_eq!(names, REFUSE_THE_CHAIN, "posts that refuse the chain, with their words: {refused:#?}");
    }
}

/// The done-means of the issue: peck 0.3 mm, retract 0.2 mm on LinuxCNC, read back hop by hop.
#[test]
fn the_linuxcnc_program_backs_off_two_tenths_after_each_peck() {
    let out = engine::run(&read("assets/posts/linuxcnc.cps"), &mill("linuxcnc"), &stream(0.2, Some(0.2))).expect("posts");
    assert!(out.warnings.is_empty() && !out.program.contains("G73"), "{:?}\n{}", out.warnings, out.program);
    let zs = z_words(&out.program);
    let first = zs.iter().position(|z| (z - 0.7).abs() < 1e-6).expect("the first peck");
    let run = &zs[first..first + 18];
    for (i, pair) in run.chunks(2).enumerate() {
        assert!((pair[0] - (R - PECK * (i + 1) as f64)).abs() < 1e-6, "peck {i}: {pair:?}");
        assert!((pair[1] - pair[0] - 0.2).abs() < 1e-6, "hop {i}: {pair:?} is not 0.2 mm");
    }
    // The same hole in an inch program: four decimals of an inch.
    let inch = engine::run_with(&read("assets/posts/linuxcnc.cps"), &mill("linuxcnc"), &stream(0.2, Some(0.2)), &serde_json::json!({ "Units": "inch" })).expect("posts");
    assert!(inch.warnings.is_empty() && !inch.program.contains("G73") && inch.program.contains("G20"), "{}", inch.program);
    assert!(holds_run(&z_words(&inch.program), &chain_zs(0.2), 25.4), "{}", inch.program);
}

/// None stated: the cycle record stays, and each post that writes G73 writes it as before.
#[test]
fn a_hole_that_states_no_retract_keeps_its_canned_cycle() {
    let text = stream(1.0, None);
    assert!(text.contains("CYCLE") && !text.contains("DeepPeckChain"), "{text}");
    for stem in G73_POSTS {
        let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &mill(stem), &text).expect("posts");
        assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
        assert!(out.program.split_whitespace().any(|w| w == "G73"), "{stem} keeps its G73:\n{}", out.program);
    }
}
