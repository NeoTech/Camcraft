//! #9295: the general rule behind "no hole may be lost" - for a posted program of any shipped
//! mill post, each hole of the operation is in the program with its own bottom Z at its own
//! XY, in program order, and nothing else is cut. [`cuts`] reads a millimetre program back as
//! the points where its cuts end (a feed block, or the bottom of a canned cycle); then
//! [`each_hole_is_cut`] takes the holes off that list one by one. The depths of a deeper hole
//! on the same axis cannot stand in for a missing hole, because every cut belongs to one hole.
//! A hole that is posted as plain moves is also entered from a rapid over it: its first feed
//! starts at its own XY on its R plane, and every feed runs straight down. Where the tool
//! stands is not known at the program start, after a tool change and after a reference move,
//! so a feed out of such a place is an error too (the third pre-review of #9508).
//!
//! The application suite `chip_break_9295` reads its programs with this file too.
//!
//! Provenance: our own reader. The words are the public RS-274 / ISO 6983 vocabulary (G0, G1,
//! G73 to G89), the Siemens 810M `L81` to `L83` calls with R02 / R03, and the Klartext and DIN/ISO
//! cycle 200 of the HEIDENHAIN posts (Q201 from the surface Q203).

/// One hole as the path makes it: its axis, its R plane, and where each of its cuts ends (the
/// last one is the hole's bottom).
#[derive(Clone, Debug)]
pub struct Hole {
    pub xy: [f64; 2],
    pub r: f64,
    pub zs: Vec<f64>,
}

/// Half of the last posted decimal, and a little.
const TOL: f64 = 6e-4;

/// One cut: where it ends, and for a feed block where the tool stood before it, an axis that
/// the program has not stated since the last [`UNKNOWN_PLACE`] being NaN. A canned cycle has no
/// start: its own block states X, Y and R. After it the tool stands on R under G99, and else on
/// the initial level: the height that it had before the cycle, which may be unknown.
struct Cut {
    to: [f64; 3],
    from: Option<[f64; 3]>,
}

/// The words of a block in another frame (a machine-coordinate or reference move) and of a
/// tool change: the program frame does not know where the tool stands after it.
const UNKNOWN_PLACE: [&str; 9] = ["G28", "G30", "G53", "G75", "SUPA", "M91", "M140", "TOOL CALL", "BLK FORM"];

/// The code of a line without its comment.
fn code(line: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for c in line.split(';').next().unwrap_or("").chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    if out.contains('%') { String::new() } else { out }
}

/// The words of a block: `X-20.` is `("X", -20)`, `Q201=-3` is `("Q201", -3)`.
fn words(code: &str) -> Vec<(String, f64)> {
    let b = code.as_bytes();
    let number = |from: usize| -> Option<(f64, usize)> {
        let len = b[from..].iter().enumerate().take_while(|(i, c)| c.is_ascii_digit() || **c == b'.' || (*i == 0 && matches!(**c, b'-' | b'+'))).count();
        code[from..from + len].parse().ok().map(|v| (v, from + len))
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_uppercase() || (i > 0 && b[i - 1].is_ascii_alphabetic()) {
            i += 1;
            continue;
        }
        let digits = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        let named = b.get(i + 1 + digits) == Some(&b'=');
        let (name, from) = if named { (&code[i..i + 1 + digits], i + 2 + digits) } else { (&code[i..=i], i + 1) };
        match number(from) {
            Some((v, end)) => {
                out.push((name.to_owned(), v));
                i = end;
            }
            None => i += 1,
        }
    }
    out
}

/// Where each cut of the millimetre `program` ends, in program order.
pub fn cuts(program: &str) -> Vec<[f64; 3]> {
    read(program).iter().map(|c| c.to).collect()
}

fn read(program: &str) -> Vec<Cut> {
    let (mut at, mut out) = ([f64::NAN; 3], Vec::new());
    let (mut feeds, mut canned, mut to_r, mut r) = (false, false, false, f64::NAN);
    // The bottom of the modal canned cycle, of R03, or of a cycle 200 that waits for its call.
    let mut bottom = f64::NAN;
    let mut open = String::new();
    for line in program.lines() {
        let text = code(line);
        // A Klartext cycle definition runs over several lines.
        if let Some(part) = text.trim_end().strip_suffix('~') {
            open.push_str(part);
            continue;
        }
        let block = std::mem::take(&mut open) + &text;
        if UNKNOWN_PLACE.iter().any(|w| block.contains(w)) {
            at = [f64::NAN; 3];
            continue;
        }
        assert!(!block.contains("CYCLE") && !block.contains("MCALL"), "a cycle word that this reader does not know: {line}");
        let words = words(&block);
        let word = |name: &str| words.iter().rev().find(|(n, _)| n == name).map(|(_, v)| *v);
        if words.iter().any(|(n, v)| n == "M" && *v == 6.0) {
            at = [f64::NAN; 3];
        }
        if block.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').starts_with("L ") {
            (feeds, canned) = (!block.contains("FMAX"), false);
        }
        for (_, g) in words.iter().filter(|(n, _)| n == "G") {
            match (g * 10.0).round() as i64 {
                0 | 800 => (feeds, canned) = (false, false),
                10 => (feeds, canned) = (true, false),
                980 | 990 => to_r = *g == 99.0,
                730 | 740 | 760 | 810 | 820 | 830 | 840 | 850 | 860 | 870 | 880 | 890 => canned = true,
                _ => {}
            }
        }
        if let (Some(depth), Some(surface)) = (word("Q201"), word("Q203")) {
            bottom = surface + depth;
        }
        if let Some(z) = word("R03") {
            bottom = z;
        }
        let moved = ["X", "Y", "Z"].iter().any(|a| word(a).is_some());
        let from = at;
        for (slot, axis) in at.iter_mut().zip(["X", "Y", "Z"]) {
            if let Some(v) = word(axis).filter(|_| axis != "Z" || !canned) {
                *slot = v;
            }
        }
        if canned && moved {
            bottom = word("Z").unwrap_or(bottom);
            out.push(Cut { to: [at[0], at[1], bottom], from: None });
            r = word("R").unwrap_or(r);
            if to_r {
                at[2] = r;
            }
        } else if block.contains("CYCL CALL") || word("M") == Some(99.0) || word("L").is_some_and(|l| (81.0..=89.0).contains(&l)) {
            out.push(Cut { to: [at[0], at[1], bottom], from: None });
        } else if feeds && moved {
            out.push(Cut { to: at, from: Some(from) });
        }
    }
    out
}

/// Each hole of `holes` (in program order) is in `program`: with every depth of its own chain,
/// or, as a canned cycle, with its bottom; and the program makes no other cut. Each feed of a
/// hole starts at the hole's own XY, and the first one on its R plane.
pub fn each_hole_is_cut(program: &str, holes: &[Hole]) -> Result<(), String> {
    let all = read(program);
    let near = |a: f64, b: f64| (a - b).abs() < TOL;
    let mut rest = all.as_slice();
    for (i, h) in holes.iter().enumerate() {
        let over = |p: &[f64; 3]| near(p[0], h.xy[0]) && near(p[1], h.xy[1]);
        let on = |c: &Cut, z: f64| over(&c.to) && near(c.to[2], z);
        let bottom = *h.zs.last().ok_or("a hole with no cut")?;
        let chain = rest.len() >= h.zs.len() && rest.iter().zip(&h.zs).all(|(c, z)| on(c, *z));
        let len = if chain { h.zs.len() } else { usize::from(rest.first().is_some_and(|c| on(c, bottom))) };
        if len == 0 {
            return Err(format!("hole {} at X{} Y{} to Z{bottom} is not in the program; the next cut there is {:?}, all cuts: {:?}", i + 1, h.xy[0], h.xy[1], rest.first().map(|c| c.to), cuts(program)));
        }
        for (k, c) in rest[..len].iter().enumerate() {
            if let Some(from) = c.from.filter(|p| !over(p) || p[2].is_nan() || (k == 0 && !near(p[2], h.r))) {
                return Err(format!("hole {}: cut {} to {:?} starts at {from:?}, not over the hole{} (NaN: the program has not stated that axis)", i + 1, k + 1, c.to, if k == 0 { format!(" at R Z{}", h.r) } else { String::new() }));
            }
        }
        rest = &rest[len..];
    }
    if rest.is_empty() { Ok(()) } else { Err(format!("cuts that belong to no hole: {:?}", rest.iter().map(|c| c.to).collect::<Vec<_>>())) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_dialect_is_read_as_the_points_its_cuts_reach() {
        let iso = "%\nO0001 (Z1. X9.)\nG00 G43 H01 Z45.\nG00 X-20. Y0. Z22.\nG99 G81 X-20. Y0. Z17. R22. F620.\nX5. (THE SAME CYCLE)\nG80\nG00 X0. Y0. Z22.\nG01 X0. Y0. Z18. F620.\nG00 Z18.2\nG1Z14.\nG91 G28 Z0\n";
        assert_eq!(cuts(iso), [[-20.0, 0.0, 17.0], [5.0, 0.0, 17.0], [0.0, 0.0, 18.0], [0.0, 0.0, 14.0]]);
        let packed = "N50G00X-20.000Y0.000\nN60G00Z22.000\nN70G1Z17.000F620.0\nN80G00Z22.000\n";
        assert_eq!(cuts(packed), [[-20.0, 0.0, 17.0]]);
        let siemens = "G0 X-20 Y3 Z22\nR02=22 R03=17 R10=45 F620\nL81 P1\nG0 X-20 Y3 Z45\n";
        assert_eq!(cuts(siemens), [[-20.0, 3.0, 17.0]]);
        let din = "N150 G00 X-20 Y+0 Z+22*\nN160 G200 Q200=+2 Q201=-3 Q206=+620 Q202=+3 Q210=+0 Q203=+20 Q204=+2 Q211=+0*\nN170 G00 X-20 Y+0 Z+22 M99*\nN210 G01 X+0 Y+0 Z+18 F620*\n";
        assert_eq!(cuts(din), [[-20.0, 0.0, 17.0], [0.0, 0.0, 18.0]]);
        let klartext = "1 BLK FORM 0.1 Z X-60 Y-20 Z+0\n27 L X-20 Y+0 R0 FMAX\n30 CYCL DEF 200 DRILLING ~\n  Q200=+2 ~\n  Q201=-3 ~\n  Q203=+20 ~\n  Q211=+0\n31 CYCL CALL\n34 L X+0 Y+0 Z+18 R0 F620\n35 L Z+18.2 R0 FMAX\n";
        assert_eq!(cuts(klartext), [[-20.0, 0.0, 17.0], [0.0, 0.0, 18.0]]);
    }

    #[test]
    fn a_missing_hole_is_found_although_the_deeper_one_passes_its_depth() {
        let hole = |zs: &[f64]| Hole { xy: [0.0, 0.0], r: 22.0, zs: zs.to_vec() };
        let holes = [hole(&[16.0]), hole(&[20.0, 18.0, 16.0, 14.0])];
        let deep = "G0 X0 Y0 Z22\nG1 X0 Y0 Z20\nG0 Z20.2\nG1 Z18\nG0 Z18.2\nG1 Z16\nG0 Z16.2\nG1 Z14\nG0 Z22\n";
        let both = format!("G81 X0 Y0 Z16 R22\nG80\n{deep}");
        assert_eq!(each_hole_is_cut(&both, &holes), Ok(()));
        assert_eq!(each_hole_is_cut("G81 X0 Y0 Z16 R22\nG83 X0 Y0 Z14 R22 Q2\nG80\n", &holes), Ok(()), "both canned");
        assert!(each_hole_is_cut(deep, &holes).is_err_and(|w| w.starts_with("hole 1 ")), "the shallow hole is missing");
        assert!(each_hole_is_cut("G81 X0 Y0 Z16 R22\nG80\n", &holes).is_err_and(|w| w.starts_with("hole 2 ")), "the deeper hole is missing");
        assert!(each_hole_is_cut(&both.replace("X0 Y0 Z16", "X0 Y1 Z16"), &holes).is_err(), "not at its own XY");
        assert!(each_hole_is_cut(&both, &holes[1..]).is_err(), "a cut that belongs to no hole");
    }

    #[test]
    fn a_hole_is_entered_from_a_rapid_over_it_at_r() {
        let holes = [Hole { xy: [18.0, 5.0], r: 22.0, zs: vec![18.0, 14.0] }];
        let chain = "G1 X18 Y5 Z18\nG0 Z18.2\nG1 X18 Y5 Z14\nG0 Z22\n";
        for (before, right) in [
            ("G0 X18 Y5\nG0 Z22\n", true),
            ("G0 Z22\nG0 X18\nG0 Y5\n", true),
            ("M6\nG0 X18 Y5 Z22\n", true),
            ("", false),                                 // nothing stated before the feed
            ("G0 X0 Y0 Z22\n", false),                   // a slanted feed out of the last hole
            ("G0 X18 Y0 Z22\n", false),                  // a slanted feed along Y
            ("G0 X18 Y5\n", false),                      // the height is not known
            ("G0 X18 Y5 Z45\n", false),                  // a feed from over R
            ("G0 X18 Y5 Z22\nT2 M6\n", false),           // out of the tool change place
            ("G0 X18 Y5 Z22\nG91 G28 Z0\nG90\n", false), // out of the reference point
            ("G0 X18 Y5 Z22\nG53 G0 Z0\n", false),
            ("G0 X18 Y5 Z22\nTOOL CALL 2 Z S900\n", false),
        ] {
            let read = each_hole_is_cut(&format!("{before}{chain}"), &holes);
            assert_eq!(read.is_ok(), right, "{before}: {read:?}");
        }
        // The hop beside the hole: the second peck comes in slanted.
        let beside = format!("G0 X18 Y5 Z22\n{}", chain.replace("G0 Z18.2", "G0 X17 Z18.2"));
        assert!(each_hole_is_cut(&beside, &holes).is_err_and(|w| w.contains("cut 2 ")));
        // After a canned hole: on R under G99, on the initial level under G98, wherever that is.
        for (before, right) in [
            ("G0 X0 Y0 Z40\nG99 G81 X0 Y0 Z16 R22 F9\nG80\nG0 X18 Y5\n", true),
            ("G0 X0 Y0 Z22\nG98 G81 X0 Y0 Z16 R22 F9\nG80\nG0 X18 Y5\n", true),
            ("G0 X0 Y0 Z40\nG98 G81 X0 Y0 Z16 R22 F9\nG80\nG0 X18 Y5\n", false),
            ("M6\nG98 G81 X0 Y0 Z16 R22 F9\nG80\nG0 X18 Y5\n", false),
        ] {
            let read = each_hole_is_cut(&format!("{before}{chain}"), &[&[Hole { xy: [0.0, 0.0], r: 22.0, zs: vec![16.0] }], &holes[..]].concat());
            assert_eq!(read.is_ok(), right, "{before}: {read:?}");
        }
        // A canned block states its own X, Y and R.
        assert_eq!(each_hole_is_cut("M6\nG99 G73 X18 Y5 Z14 R22 Q4 F9\n", &holes), Ok(()));
    }
}
