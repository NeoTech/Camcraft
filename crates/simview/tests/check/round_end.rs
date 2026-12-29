//! #9649: a rapid that takes a ball, a bull nose or a drill out of its own cut along the tool
//! axis reads the round end of the tool, so it is no finding. Each other rapid reads the full
//! disc at the tip, and a tool that stands in material under its end is still found.
//!
//! Gate map: covers camcraft-simview src/check/cutter.rs, src/check/posed.rs and src/check/stock.rs.
//!
//! Provenance: our own programs and jobs; the sphere of a ball end, the corner circle of a bull
//! nose and the point cone of a twist drill, `r / tan(angle / 2)` long, are handbook geometry.

use super::job::{job, nc, run, tool, Job};
use super::{check, program, text, STOCK};

/// The stock of the tool change programs: 20 mm thick, so that a 16 mm tool fits on its -Y face.
const THICK: &str = "-40,-20,-20,40,20,0";
/// The arguments of a program with an A index.
const INDEXED: [&str; 4] = ["--indexed-a", "+X", "--wcs", "G54=0,0,50"];
const HOLDER: &str = r#""stickout_mm":20,"holder":{"segments":[{"height_mm":50,"dia_lower_mm":40,"dia_upper_mm":40}]}"#;
const ROUND: [&str; 3] = ["ball", "corner=2", "point=118"];
const EVERY: [&str; 4] = ["ball", "corner=2", "point=118", "flat"];

/// The T map words of a tool of diameter `d` with the end `end`.
fn t(n: u32, d: f64, end: &str) -> String {
    format!("T{n}={d}:flute=20:holder=40x50:center-cut:{end}")
}

fn judged(body: &str, stock: &str, tools: &str, more: &[&str]) -> String {
    let file = nc(body);
    let mut args = vec![file.as_str(), "--dialect", "fanuc", "--stock", stock, "--tools", tools, "--start", "0,0,100"];
    args.extend_from_slice(more);
    text(&check(&args))
}

/// The NC lines of the stock findings. With none, the stock check must say PASS.
fn found(out: &str) -> Vec<usize> {
    let lines: Vec<usize> = out.lines().filter_map(|l| l.strip_prefix("FAIL        stock: line ")?.split(':').next()?.parse().ok()).collect();
    assert_eq!(out.contains("PASS        stock: "), lines.is_empty(), "{out}");
    assert!(!out.contains("NOT JUDGED  stock"), "{out}");
    lines
}

fn clean(out: &str, what: &str) {
    assert!(found(out).is_empty() && !out.contains("FAIL"), "{what}: {out}");
    assert!(out.contains("PASS        holder law: "), "{what}: {out}");
}

/// T1 cuts a slot `depth` deep along Y0 from X-30 to X30 (lines 5-8); `after` starts at line 9.
fn slot(depth: f64, after: &str) -> String {
    format!("G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-{depth:.1} F300.\nG1 X30. F600.\n{after}M30\n")
}

#[test]
fn a_rapid_straight_up_out_of_a_slot_is_clear_for_each_end_at_each_cell() {
    for end in ["ball", "corner=2", "corner=1", "point=118", "flat"] {
        for cell in [&[][..], &["--cell", "0.3"], &["--cell", "0.2"]] {
            // 2 mm is under the radius of the ball, 7 mm is over it.
            for body in [program(""), slot(7.0, "G0 Z10.\n")] {
                clean(&judged(&body, STOCK, &t(1, 10.0, end), cell), &format!("{end} {cell:?}\n{body}"));
            }
        }
    }
}

#[test]
fn a_ball_nose_and_a_bull_nose_of_a_sim_job_leave_their_slot_clear() {
    for (corner, kind) in [(5.0, "ball_nose"), (2.0, "bull_nose")] {
        let t1 = tool("1", 10.0, corner, &format!(r#","kind":"{kind}",{HOLDER}"#));
        let dir = Job { tools: vec![t1], ..job() }.write();
        for cell in [&[][..], &["--cell", "0.2"]] {
            let (_, out) = run(&dir, &program(""), cell);
            clean(&out, &format!("{kind} {cell:?}"));
        }
    }
}

#[test]
fn a_rapid_into_uncut_stock_and_the_rapid_up_out_of_it_are_found() {
    for end in ROUND {
        // 6 mm down beside the slot, and to 2 mm under the stock bottom.
        for z in ["-6.", "-12."] {
            let body = slot(2.0, &format!("G0 Z10.\nG0 X0. Y12.\nG0 Z{z}\nG0 Z10.\n"));
            let out = judged(&body, STOCK, &t(1, 10.0, end), &[]);
            assert_eq!(found(&out), [11, 12], "{end} {z}: {out}");
        }
        // A rapid up that stays under the stock bottom: the body over the tip is in material.
        let body = slot(2.0, "G0 Z10.\nG0 X0. Y12.\nG0 Z-12.\nG0 Z-11.\nG0 Z10.\n");
        let out = judged(&body, STOCK, &t(1, 10.0, end), &[]);
        assert_eq!(found(&out), [11, 12, 13], "{end}: {out}");
        // Along X at the depth of the cut, out of the end of the slot.
        let out = judged(&slot(2.0, "G0 X38.\nG0 Z10.\n"), STOCK, &t(1, 10.0, end), &[]);
        assert_eq!(found(&out), [9, 10], "{end}: {out}");
    }
}

#[test]
fn a_rapid_that_does_not_back_out_along_the_tool_axis_reads_the_full_disc() {
    for end in ROUND {
        // Back along the slot: real steel fits, but the full disc is read (an over-report).
        // The rapid up out of the slot after it is clear.
        let out = judged(&slot(2.0, "G0 X0.\nG0 Z10.\n"), STOCK, &t(1, 10.0, end), &["--cell", "0.2"]);
        assert_eq!(found(&out), [9], "{end}: {out}");
        // Up and sideways at the same time.
        let out = judged(&slot(2.0, "G0 X20. Z10.\n"), STOCK, &t(1, 10.0, end), &["--cell", "0.2"]);
        assert_eq!(found(&out), [9], "{end}: {out}");
    }
}

/// With no `--start` the first rapid comes from a place that is not known, so it is no way out.
/// The tool axis is 3.2 mm outside of the edge X-40, and the edge is over 1 mm in the end.
#[test]
fn the_first_rapid_with_no_start_reads_the_full_disc() {
    let no_start = |body: &str, end: &str| {
        let (file, t1) = (nc(body), t(1, 10.0, end));
        text(&check(&[&file, "--dialect", "fanuc", "--stock", STOCK, "--tools", &t1]))
    };
    for (end, z) in [("ball", "-3."), ("corner=2", "-1.1"), ("point=118", "-3.")] {
        let out = no_start(&format!("G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 X-43.2 Y0. Z{z}\nG0 Z10.\nM30\n"), end);
        assert_eq!(found(&out), [5], "{end}: {out}");
        assert!(out.contains("NOT JUDGED  first move sweep"), "{end}: {out}");
    }
    // A program that starts with a canned cycle: only the first move of the line has no known
    // start, and the way out of the hole is clear.
    let out = no_start("G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG99 G81 X0. Y0. Z-6. R2. F100.\nG80\nM30\n", "point=118");
    assert!(found(&out).is_empty(), "{out}");
}

/// At A90, T1 cuts a 2 mm slot along X in the face that the index turns up (lines 5-10).
/// `after` starts at line 11.
fn turned(after: &str) -> String {
    format!("G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 Z50.\nG0 A90.\nG0 X-30. Y-5. Z30.\nG0 Z22.\nG1 Z18. F300.\nG1 X30. F600.\n{after}M30\n")
}

#[test]
fn a_rapid_back_out_along_a_turned_axis_is_clear_and_so_is_one_at_a0_after_it() {
    // The retract at A90 (line 11); then at A0 a slot at Y12, and the rapid up out of it.
    let after = "G0 Z50.\nG0 A0.\nG0 X-30. Y12.\nG0 Z2.\nG1 Z-2. F300.\nG1 X30. F600.\nG0 Z10.\n";
    for end in EVERY {
        for cell in [&[][..], &["--cell", "0.2"]] {
            let more = [&INDEXED[..], cell].concat();
            clean(&judged(&turned(after), STOCK, &t(1, 10.0, end), &more), &format!("{end} {cell:?}"));
        }
    }
}

#[test]
fn a_rapid_through_the_turned_stock_is_found_at_a90() {
    let into = "G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 Z50.\nG0 A90.\nG0 X0. Y-5. Z30.\nG0 Z14.\nG0 Z30.\nM30\n";
    let more = [&INDEXED[..], &["--cell", "0.2"]].concat();
    for end in ROUND {
        // 6 mm into the turned face and back out.
        let out = judged(into, STOCK, &t(1, 10.0, end), &INDEXED);
        assert_eq!(found(&out), [8, 9], "{end}: {out}");
        // Sideways at depth: out of the end of the slot, and back along it.
        let out = judged(&turned("G0 X38.\nG0 Z50.\n"), STOCK, &t(1, 10.0, end), &INDEXED);
        assert_eq!(found(&out), [11, 12], "{end}: {out}");
        let out = judged(&turned("G0 X0.\nG0 Z50.\n"), STOCK, &t(1, 10.0, end), &more);
        assert_eq!(found(&out), [11], "{end}: {out}");
    }
}

/// The 16 mm T2 goes down in rapid into a narrower slot that the flat T1 cut 8 mm deep, and
/// up again. Its tip is in air over the slot floor; only the walls can reach under its end.
/// Each row: the end of T2, the width of the slot, a depth of T2 at which its end stays over
/// the stock top beyond the walls (`rise(width / 2)` is larger), and a depth at which the
/// walls stand at least 0.75 mm, three cells, into the end. The cell is 0.25 mm: at a finer one
/// the column read of a 16 mm tool passes its work limit.
const UNDER: [(&str, f64, f64, f64); 3] = [("ball", 13.0, 2.5, 6.5), ("corner=4", 14.0, 0.6, 5.0), ("point=118", 13.0, 3.0, 6.0)];

/// The lines 5-12 that turn to A90, cut 2 mm into the -Y face, and turn back.
const EXCURSION: &str = "G0 Z50.\nG0 A90.\nG0 X-30. Y-10. Z30.\nG0 Z22.\nG1 Z18. F300.\nG1 X30. F600.\nG0 Z50.\nG0 A0.\n";

#[test]
fn a_tool_that_stands_in_material_under_its_round_end_is_found_on_the_way_up() {
    for (end, width, clear, deep) in UNDER {
        let tools = format!("{},{}", t(1, width, "flat"), t(2, 16.0, end));
        // Upright on a stock cut upright only, and upright after a cut at A90 (the column read).
        for (before, more, down) in [("", &[][..], 13), (EXCURSION, &INDEXED[..], 21)] {
            let more = [more, &["--cell", "0.25"]].concat();
            for (depth, want) in [(deep, vec![down, down + 1]), (clear, vec![down])] {
                let body = format!(
                    "G21 G90 G17\nG54\nT1 M6\nS8000 M3\n{before}G0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-8. F300.\nG1 X30. F600.\nG0 Z10.\n\
                     T2 M6\nS8000 M3\nG0 X0. Y0.\nG0 Z-{depth:.1}\nG0 Z10.\nM30\n"
                );
                let out = judged(&body, THICK, &tools, &more);
                assert_eq!(found(&out), want, "{end} {depth} {more:?}: {out}");
            }
        }
    }
}

#[test]
fn a_tool_under_its_round_end_in_material_is_found_on_the_way_out_at_a90() {
    for (end, width, clear, deep) in UNDER {
        let tools = format!("{},{}", t(1, width, "flat"), t(2, 16.0, end));
        let more = [&INDEXED[..], &["--cell", "0.25"]].concat();
        // The face that A90 turns up is at Z20: the slot goes to Z12, and T2 to 20 - depth.
        for (depth, want) in [(deep, vec![15, 16]), (clear, vec![15])] {
            let body = format!(
                "G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 Z50.\nG0 A90.\nG0 X-30. Y-10. Z30.\nG0 Z22.\nG1 Z12. F300.\nG1 X30. F600.\nG0 Z50.\n\
                 T2 M6\nS8000 M3\nG0 X0. Y-10. Z30.\nG0 Z{:.1}\nG0 Z30.\nM30\n",
                20.0 - depth
            );
            let out = judged(&body, THICK, &tools, &more);
            assert_eq!(found(&out), want, "{end} {depth}: {out}");
        }
    }
}
