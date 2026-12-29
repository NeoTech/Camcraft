//! #9426: a post that writes an mm feed keeps its fraction. A positive
//! feed is posted as its own value - three decimals in mm - or it is
//! refused by name. A feed under 0.5 mm/min is never posted as F0.
//!
//! The families differ in what their F word carries:
//! - the mill posts write F in mm/min through `ff()`; the mm branch
//!   keeps three decimals (#9426);
//! - the lathe posts write their F word through `feedWord()` (feed per
//!   revolution at G99, per minute at G98), never through `ff()`, which
//!   feeds the spindle words; a feed under the control's least
//!   increment is refused by name;
//! - the plasma post writes the F word of each lit cut through `ff()`.
//!
//! Provenance: our own tests over our own posts; the F word is RS-274 /
//! ISO 6983.
//!
//! Gate map: covers camcraft_post::post (engine), assets/posts (the #9426
//! feed words of the thirteen mill posts, the four lathes and the plasma
//! post), app::posting (registry, machine library).

use camcraft_app::post::{engine, PostError};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn machine(rel: &str) -> Value {
    serde_json::from_str(&read(rel)).expect("machine json")
}

/// The mill posts whose mm feed keeps its fraction (#9426): the mm
/// branch of `ff()` writes three decimals, so the F word reads back as
/// the feed of the move.
const KEEP_FRACTION_MILLS: &[&str] = &[
    "carvera",
    "doosan-dnm",
    "fluidnc",
    "fanuc",
    "grbl",
    "grblhal",
    "linuxcnc",
    "mach3",
    "mazak",
    "sinumerik",
    "sinumerik-810m",
    "tinyg",
    "tormach",
];

/// The lathe posts. Their F word comes from `feedWord()`, which keeps
/// the fraction (G98) or the per-revolution value (G99) and refuses a
/// feed under the program's least increment by name. Their `ff()` feeds
/// the spindle words, not the F word.
const LATHE_POSTS: &[&str] = &["doosan-puma-lathe", "fanuc-lathe", "haas-lathe", "tormach-lathe"];

/// One mm program per feed family: three feed moves, the two low feeds
/// of the issue (0.419 and 0.727 mm/min) and one whole feed that must
/// keep posting as it did (600 mm/min).
const MILL_STREAM: &str = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 10
TOOL 2 6MM END MILL
SECTION
Rapid 0 0 5000
Feed 10000 0 -1000 F419
Feed 0 10000 -1000 F727
Feed 10000 0 -1000 F600000
ENDSECTION
";

/// The words of a line, comments dropped (`( )`, and `;` to the end).
fn words(line: &str) -> Vec<String> {
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in line.chars() {
        match ch {
            ';' if depth == 0 => break,
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().map(str::to_owned).collect()
}

fn number(word: &str) -> Option<(char, f64)> {
    let mut cs = word.chars();
    let letter = cs.next()?;
    let v: f64 = cs.as_str().parse().ok()?;
    letter.is_ascii_uppercase().then_some((letter, v))
}

/// Every F word of the program, in file order, as its value.
fn f_words(program: &str) -> Vec<f64> {
    program
        .lines()
        .flat_map(words)
        .filter_map(|w| number(&w))
        .filter(|(c, _)| *c == 'F')
        .map(|(_, v)| v)
        .collect()
}

/// #9426: the two low feeds of the issue post as their own values, and
/// the whole feed keeps its whole program. Red on main: the integer
/// rounding wrote F0 for 0.419 and 0.727 mm/min.
#[test]
fn a_low_mm_feed_posts_as_its_own_value_in_every_keep_fraction_post() {
    for stem in KEEP_FRACTION_MILLS {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = engine::run(&cps, &machine("assets/machines/3axis-vmc.mch"), MILL_STREAM)
            .unwrap_or_else(|e| panic!("{stem}: post failed: {e}"));
        let fs = f_words(&out.program);
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert_eq!(fs.len(), 3, "one F word per feed move\n{}", ctx());
        assert!((fs[0] - 0.419).abs() < 1e-9, "0.419 mm/min must not post as F0\n{}", ctx());
        assert!((fs[1] - 0.727).abs() < 1e-9, "0.727 mm/min must not post as F0\n{}", ctx());
        assert!((fs[2] - 600.0).abs() < 1e-9, "the whole feed keeps its value\n{}", ctx());
    }
}

/// #9426: the plasma table's cut feed keeps its fraction. The stream is
/// the golden `plasma_auto_tabs_plate.cl` shape: v5 plasma records
/// behind `; `, one lit cut with two feed moves.
#[test]
fn the_plasma_post_keeps_the_feed_fraction() {
    let cps = read("assets/posts/tormach-plasma.cps");
    let stream = "START 0 0 15000
; PLASMA KERF1500 PIERCE3800 DELAY500
Rapid 0 0 6000
; TORCH ON C0 INNER PARENT2 SMALL650
Feed 10000 0 6000 F419
Feed 10000 10000 6000 F727
; TORCH OFF C0
Rapid 10000 10000 15000
";
    let out = engine::run(&cps, &machine("assets/machines/tormach-1300pl.mch"), stream)
        .expect("post runs");
    let fs = f_words(&out.program);
    let ctx = || format!("tormach-plasma: {:?}\n{}", out.warnings, out.program);
    assert_eq!(fs.len(), 2, "one F word per lit cut move\n{}", ctx());
    assert!((fs[0] - 0.419).abs() < 1e-9, "0.419 mm/min must not post as F0\n{}", ctx());
    assert!((fs[1] - 0.727).abs() < 1e-9, "0.727 mm/min must not post as F0\n{}", ctx());
}

/// doosan-puma-lathe reads its machine statements from the post
/// options, as `conformance_lathe_opts` does (#6331): without them the
/// post refuses by name before it reads any feed.
fn lathe_opts(stem: &str) -> Value {
    if stem == "doosan-puma-lathe" {
        json!({
            "gcodeSystem": "A",
            "machineUnits": "mm",
            "dpiMode": "0",
            "leastInputIncrement": "0.001mm",
            "tWordDigits": "4",
            "spindlePWord": "none",
            "extendedOffsets": "0",
            "rigidTapOption": "disabled",
            "g76Format": "two-block"
        })
    } else {
        Value::Null
    }
}

fn post_lathe(stem: &str, stream: &str) -> Result<engine::PostOutput, PostError> {
    let cps = read(&format!("assets/posts/{stem}.cps"));
    engine::run_with(&cps, &machine("assets/machines/lathe.mch"), stream, &lathe_opts(stem))
}

fn lathe_stream(feed: &str) -> String {
    // The stock box (#1604) so the post orders its G30 approach: a round
    // bar of 4 mm radius about the axis, its face at Z0, the section's
    // ClearancePlane at 10 mm. The other three lathes store the PARAMs.
    format!(
        "PARAM SpindleSpeed 800
PARAM ClearancePlane 10
PARAM StockXYLeft -4
PARAM StockXYRight 4
PARAM StockXYFront -4
PARAM StockXYBack 4
PARAM StockZTop 0
TOOL 1 10MM DRILL
START 0 0 6000
Rapid 0 0 2000
Feed 5000 0 -1000 F{feed}
Rapid 0 0 2000
"
    )
}

/// #9426: a lathe never posts a positive feed as F0. At 0.419 mm/min
/// and 800 rpm every F word is positive - the per-revolution value at
/// G99, the kept fraction at G98.
#[test]
fn a_lathe_posts_the_low_feed_as_a_positive_f_word() {
    for stem in LATHE_POSTS {
        let out = post_lathe(stem, &lathe_stream("419"))
            .unwrap_or_else(|e| panic!("{stem}: post failed: {e}"));
        let fs = f_words(&out.program);
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert!(!fs.is_empty(), "the feed must post\n{}", ctx());
        assert!(fs.iter().all(|v| *v > 0.0), "no F0 word\n{}", ctx());
    }
}

/// #9426: 0.001 mm/min at 800 rpm is under the least increment of the
/// per-revolution path. The lathe either keeps it where it can write
/// it (G98, three decimals) or refuses it by name - it never posts F0.
/// Red on main: tormach-lathe wrote F0.
#[test]
fn a_lathe_never_posts_a_zero_f_word() {
    for stem in LATHE_POSTS {
        let out = post_lathe(stem, &lathe_stream("1"))
            .unwrap_or_else(|e| panic!("{stem}: post failed: {e}"));
        let fs = f_words(&out.program);
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert!(
            fs.iter().all(|v| *v > 0.0),
            "a positive feed never posts as F0\n{}",
            ctx()
        );
        if fs.is_empty() {
            assert!(
                out.warnings.iter().any(|w| w.contains("(F0)")),
                "a refused feed is refused by name\n{}",
                ctx()
            );
        }
    }
}

/// The inch-capable mill posts in #9426 (excludes mm-only `carvera` and
/// `sinumerik-810m`).
const INCH_KEEP_FRACTION_MILLS: &[&str] = &[
    "doosan-dnm",
    "fluidnc",
    "fanuc",
    "grbl",
    "grblhal",
    "linuxcnc",
    "mach3",
    "mazak",
    "sinumerik",
    "tinyg",
    "tormach",
];

/// #9660: in inch mode (two decimals, step 0.01 in/min), 0.1 mm/min
/// (0.00394 in/min, F100 in the CL stream) rounds to 0 and must be
/// refused by name with post, feed value, and step - never posted as F0.
#[test]
fn an_inch_feed_below_the_step_is_refused_by_name() {
    let stream = MILL_STREAM.replace("F419", "F100");
    let opts = json!({ "Units": "inch" });
    for stem in INCH_KEEP_FRACTION_MILLS {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = engine::run_with(&cps, &machine("assets/machines/3axis-vmc.mch"), &stream, &opts)
            .unwrap_or_else(|e| panic!("{stem}: post failed: {e}"));
        let fs = f_words(&out.program);
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert!(fs.iter().all(|v| *v > 0.0), "no F0 word in inch mode\n{}", ctx());
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains(stem) && w.contains("0.1") && w.contains("0.01 in/min")),
            "refusal must name post, feed, and step\n{}",
            ctx()
        );
    }
    let plasma = read("assets/posts/tormach-plasma.cps");
    let plasma_stream = "START 0 0 15000\n; PLASMA KERF1500 PIERCE3800 DELAY500\nRapid 0 0 6000\n; TORCH ON C0 INNER PARENT2 SMALL650\nFeed 10000 0 6000 F100\n; TORCH OFF C0\nRapid 10000 0 15000\n";
    let out = engine::run_with(&plasma, &machine("assets/machines/tormach-1300pl.mch"), plasma_stream, &opts)
        .expect("plasma post runs");
    let fs = f_words(&out.program);
    let ctx = || format!("tormach-plasma: {:?}\n{}", out.warnings, out.program);
    assert!(fs.iter().all(|v| *v > 0.0), "no F0 word in inch plasma\n{}", ctx());
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("tormach-plasma") && w.contains("0.1") && w.contains("0.01 in/min")),
        "refusal must name post, feed, and step\n{}",
        ctx()
    );
}

/// #9660: in mm mode (three decimals, step 0.001 mm/min), 0.0004 mm/min
/// rounds to 0 and must be refused by name with post, feed value, and
/// step - never returned as F0.
#[test]
fn an_mm_feed_below_the_step_is_refused_by_name() {
    let opts = json!({ "Units": "mm" });
    for stem in KEEP_FRACTION_MILLS {
        let cps = format!(
            "{}\nvar _open9660 = onOpen; onOpen = function() {{ _open9660(); var w = fw(0.0004); if (w !== null) message(\"unexpected:\" + w); }};",
            read(&format!("assets/posts/{stem}.cps"))
        );
        let out = engine::run_with(&cps, &machine("assets/machines/3axis-vmc.mch"), MILL_STREAM, &opts)
            .unwrap_or_else(|e| panic!("{stem}: post failed: {e}"));
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert!(
            !out.warnings.iter().any(|w| w.starts_with("unexpected:")),
            "fw(0.0004) must return null\n{}",
            ctx()
        );
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains(stem) && w.contains("0.0004") && w.contains("0.001 mm/min")),
            "refusal must name post, feed, and step\n{}",
            ctx()
        );
    }
    let plasma = format!(
        "{}\nvar _open9660 = onOpen; onOpen = function() {{ _open9660(); var w = feedWord({{ FeedRate: 0.0004 }}); if (w !== null) message(\"unexpected:\" + w); }};",
        read("assets/posts/tormach-plasma.cps")
    );
    let plasma_stream = "START 0 0 15000\n; PLASMA KERF1500 PIERCE3800 DELAY500\nRapid 0 0 6000\n; TORCH ON C0 INNER PARENT2 SMALL650\nFeed 10000 0 6000 F419\n; TORCH OFF C0\nRapid 10000 0 15000\n";
    let out = engine::run_with(&plasma, &machine("assets/machines/tormach-1300pl.mch"), plasma_stream, &opts)
        .expect("plasma post runs");
    let ctx = || format!("tormach-plasma: {:?}\n{}", out.warnings, out.program);
    assert!(!out.warnings.iter().any(|w| w.starts_with("unexpected:")), "{}", ctx());
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("tormach-plasma") && w.contains("0.0004") && w.contains("0.001 mm/min")),
        "refusal must name post, feed, and step\n{}",
        ctx()
    );
}

/// Count G1/G01 blocks in a posted program (ignoring comments).
fn g1_lines(program: &str) -> Vec<String> {
    program
        .lines()
        .filter(|line| {
            words(line)
                .iter()
                .any(|w| w == "G1" || w == "G01")
        })
        .map(str::to_owned)
        .collect()
}

/// #9660: a refused inch below-step move after a valid modal feed must NOT
/// emit a bare G1 block that inherits the previous F word (standalone `post`
/// CLI only rejects unknown arc starts / swallowed records).
#[test]
fn a_refused_inch_feed_never_emits_a_bare_g1_at_the_modal_feed() {
    let stream = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 10
TOOL 2 6MM END MILL
SECTION
Rapid 0 0 5000
Feed 10000 0 -1000 F500000
Feed 20000 0 -1000 F100
ENDSECTION
";
    let opts = json!({ "Units": "inch" });
    for stem in INCH_KEEP_FRACTION_MILLS {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = engine::run_with(&cps, &machine("assets/machines/3axis-vmc.mch"), stream, &opts)
            .unwrap_or_else(|e| panic!("{stem}: post failed: {e}"));
        let fs = f_words(&out.program);
        let g1s = g1_lines(&out.program);
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert!(fs.iter().all(|v| *v > 0.0), "no F0 word\n{}", ctx());
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains(stem) && w.contains("0.1") && w.contains("0.01 in/min")),
            "refusal must name post, feed, and step\n{}",
            ctx()
        );
        assert_eq!(
            g1s.len(),
            1,
            "refused second feed move must not be emitted at modal F\n{}",
            ctx()
        );
    }
    let plasma = read("assets/posts/tormach-plasma.cps");
    let plasma_stream = "START 0 0 15000\n; PLASMA KERF1500 PIERCE3800 DELAY500\nRapid 0 0 6000\n; TORCH ON C0 INNER PARENT2 SMALL650\nFeed 10000 0 6000 F500000\nFeed 20000 0 6000 F100\n; TORCH OFF C0\nRapid 20000 0 15000\n";
    let out = engine::run_with(&plasma, &machine("assets/machines/tormach-1300pl.mch"), plasma_stream, &opts)
        .expect("plasma post runs");
    let ctx = || format!("tormach-plasma: {:?}\n{}", out.warnings, out.program);
    assert_eq!(g1_lines(&out.program).len(), 1, "refused plasma move leaked\n{}", ctx());
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("tormach-plasma") && w.contains("0.1") && w.contains("0.01 in/min")),
        "refusal must name post, feed, and step\n{}",
        ctx()
    );
}

/// #9660: mm feeds below 0.0005 mm/min quantize to F 0 in `cnc.rs`. Through
/// the real CL stream path, every post must refuse F 0 by name and omit the
/// move rather than posting F0 or inheriting the prior modal feed.
#[test]
fn a_quantized_mm_f0_stream_is_refused_without_emitting_the_move() {
    let stream = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 10
TOOL 2 6MM END MILL
SECTION
Rapid 0 0 5000
Feed 10000 0 -1000 F500000
Feed 20000 0 -1000 F 0
ENDSECTION
";
    let opts = json!({ "Units": "mm" });
    for stem in KEEP_FRACTION_MILLS {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = engine::run_with(&cps, &machine("assets/machines/3axis-vmc.mch"), stream, &opts)
            .unwrap_or_else(|e| panic!("{stem}: post failed: {e}"));
        let fs = f_words(&out.program);
        let g1s = g1_lines(&out.program);
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert!(fs.iter().all(|v| *v > 0.0), "no F0 word in mm mode\n{}", ctx());
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains(stem) && w.contains("0.001 mm/min")),
            "refusal must name post and step for quantized F 0\n{}",
            ctx()
        );
        assert_eq!(
            g1s.len(),
            1,
            "refused F 0 move must not be emitted at modal F\n{}",
            ctx()
        );
    }
    let plasma = read("assets/posts/tormach-plasma.cps");
    let plasma_stream = "START 0 0 15000\n; PLASMA KERF1500 PIERCE3800 DELAY500\nRapid 0 0 6000\n; TORCH ON C0 INNER PARENT2 SMALL650\nFeed 10000 0 6000 F500000\nFeed 20000 0 6000 F 0\n; TORCH OFF C0\nRapid 20000 0 15000\n";
    let out = engine::run_with(&plasma, &machine("assets/machines/tormach-1300pl.mch"), plasma_stream, &opts)
        .expect("plasma post runs");
    let ctx = || format!("tormach-plasma: {:?}\n{}", out.warnings, out.program);
    assert!(f_words(&out.program).iter().all(|v| *v > 0.0), "{}", ctx());
    assert_eq!(g1_lines(&out.program).len(), 1, "refused plasma F 0 move leaked\n{}", ctx());
    assert!(
        out.warnings.iter().any(|w| w.contains("feed") && w.contains("refused")),
        "plasma F 0 must be refused by name\n{}",
        ctx()
    );
}

/// #9660: native SINUMERIK `CYCLE81` with a refused feed after a normal move
/// must not emit `CYCLE81(...)` at the prior modal feed.
#[test]
fn sinumerik_native_cycle81_refused_feed_emits_no_cycle() {
    let stream = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 15
PARAM RetractPlane 5
TOOL 2 6MM DRILL
SECTION
Rapid 0 0 5000
Feed 10000 0 5000 F500000
CYCLE DRILL X 20000 Y 10000 Z -5000 R 2000 P 0 F 100 AT 1
Rapid 20000 10000 2000
Plunge 20000 10000 -5000 F 100
Rapid 20000 10000 2000
ENDSECTION
";
    let opts = json!({ "Units": "inch", "language": "siemens" });
    let cps = read("assets/posts/sinumerik.cps");
    let out = engine::run_with(&cps, &machine("assets/machines/3axis-vmc.mch"), stream, &opts)
        .expect("sinumerik runs");
    let ctx = || format!("{:?}\n{}", out.warnings, out.program);
    assert!(!out.program.contains("CYCLE81("), "CYCLE81 leaked at modal feed\n{}", ctx());
    assert!(
        out.warnings.iter().any(|w| w.contains("sinumerik") && w.contains("0.01 in/min")),
        "refusal must fire\n{}",
        ctx()
    );
}

/// #9660: SINUMERIK 810M `L85` (`REAM`) with a refused feed must check feed
/// before positioning rapids and swallow the hole's expanded moves.
#[test]
fn sinumerik_810m_l85_refused_feed_swallows_expanded_hole_moves() {
    let stream = "PARAM SpindleSpeed 1200
PARAM ClearancePlane 15
PARAM RetractPlane 5
TOOL 4 10MM REAMER
SECTION
Rapid 0 0 15000
CYCLE REAM X 20000 Y 10000 Z -5000 R 2000 P 0 F 0 AT 1
Rapid 20000 10000 2000
Feed 20000 10000 -5000 F 0
Rapid 20000 10000 2000
ENDSECTION
";
    let opts = json!({ "Units": "mm" });
    let cps = read("assets/posts/sinumerik-810m.cps");
    let out = engine::run_with(&cps, &machine("assets/machines/3axis-vmc.mch"), stream, &opts)
        .expect("sinumerik-810m runs");
    let ctx = || format!("{:?}\n{}", out.warnings, out.program);
    assert!(
        !out.program.lines().any(|l| words(l).iter().any(|w| w == "L85")),
        "L85 emitted with refused feed\n{}",
        ctx()
    );
    assert!(
        !out.program.contains("X20") && g1_lines(&out.program).is_empty(),
        "orphan G0 or leaked expanded G1 appeared\n{}",
        ctx()
    );
    assert!(
        out.warnings.iter().any(|w| w.contains("L85") && w.contains("refused")),
        "refusal must fire\n{}",
        ctx()
    );
}

/// #9660 / #1357: `belowStepFeedRefused` must not collide with `feedRefused`
/// in `linuxcnc.cps` and `tormach.cps`.
#[test]
fn linuxcnc_and_tormach_keep_both_feed_refusal_messages() {
    let stream = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 15
PARAM RetractPlane 5
TOOL 2 6MM DRILL
SECTION
Rapid 0 0 5000
Feed 10000 0 5000 F 100
CYCLE DRILL X 20000 Y 10000 Z -5000 R 2000 P 0 AT 1
ENDSECTION
";
    let opts = json!({ "Units": "inch" });
    for stem in ["linuxcnc", "tormach"] {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = engine::run_with(&cps, &machine("assets/machines/3axis-vmc.mch"), stream, &opts)
            .unwrap_or_else(|e| panic!("{stem}: failed: {e}"));
        let ctx = || format!("{stem}: {:?}\n{}", out.warnings, out.program);
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains(stem) && w.contains("0.01 in/min")),
            "#9660 refusal missing\n{}",
            ctx()
        );
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains("has no feed rate")),
            "#1357 cycle-feed refusal swallowed by global collision\n{}",
            ctx()
        );
    }
}
