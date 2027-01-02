//! A posted program in the words that the judge of #10170 reads (`posted_moves`). Each post writes
//! RS-274 but the two for Heidenhain. Those state the centre of an arc as a place, and the drilling
//! cycle goes back to a height of its own.
//! Provenance: the words that our own two posts write, as their own comments state them.

/// What a line of a Heidenhain program stands on.
#[derive(Default)]
struct Stand {
    xy: [f64; 2],
    z: f64,
    centre: [f64; 2],
    /// The entry of the hole, and the height over it that the cycle goes back to.
    hole: [f64; 2],
}

/// The number after this letter, in a block with a space between its words.
fn word(block: &str, letter: &str) -> Option<f64> {
    block.split(' ').find_map(|w| w.strip_prefix(letter)?.parse().ok())
}

impl Stand {
    fn go(&mut self, block: &str) {
        self.xy = [word(block, "X").unwrap_or(self.xy[0]), word(block, "Y").unwrap_or(self.xy[1])];
        self.z = word(block, "Z").unwrap_or(self.z);
    }

    /// The centre from the place where the arc starts.
    fn to_centre(&self, [x, y]: [f64; 2]) -> String {
        format!("I{:.6} J{:.6}", x - self.xy[0], y - self.xy[1])
    }

    fn klartext(&mut self, line: &str) -> String {
        let block = line.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').trim_end_matches(['~', ' ']);
        for (k, q) in ["Q203=", "Q204="].into_iter().enumerate() {
            self.hole[k] = word(block, q).unwrap_or(self.hole[k]);
        }
        let axes = block.split(' ').filter(|w| w.starts_with(['X', 'Y', 'Z'])).collect::<Vec<_>>().join(" ");
        let way = if block.contains("DR-") { "G2" } else { "G3" };
        let first = block.split(' ').next().unwrap_or_default();
        match first {
            _ if block.starts_with("L M140 MB MAX") => "G53 G0 Z0".to_owned(),
            _ if block.starts_with("CYCL CALL") => format!("G0 Z{}", self.hole[0] + self.hole[1]),
            _ if block.starts_with("TOOL CALL") => format!("T{} M6", block.split(' ').nth(2).unwrap_or_default()),
            "L" => {
                self.go(block);
                format!("{} {axes}", if block.contains("FMAX") { "G0" } else { "G1" })
            }
            "CC" => {
                self.centre = [word(block, "X").unwrap_or(self.centre[0]), word(block, "Y").unwrap_or(self.centre[1])];
                String::new()
            }
            "C" => {
                let centre = self.to_centre(self.centre);
                self.go(block);
                format!("{way} {axes} {centre}")
            }
            "CP" => {
                // A helix by its angle and its way along Z, one turn at most in each block.
                let (angle, down) = (word(block, "IPA").expect("the angle"), word(block, "IZ").unwrap_or(0.0));
                assert!(angle.abs() <= 360.0, "the judge reads one turn: {line}");
                let (sin, cos) = angle.to_radians().sin_cos();
                let (centre, [cx, cy]) = (self.to_centre(self.centre), self.centre);
                let [x, y] = [self.xy[0] - cx, self.xy[1] - cy];
                self.xy = [cx + x * cos - y * sin, cy + x * sin + y * cos];
                self.z += down;
                format!("{way} X{:.6} Y{:.6} Z{:.6} {centre}", self.xy[0], self.xy[1], self.z)
            }
            _ => String::new(),
        }
    }

    fn din(&mut self, line: &str) -> String {
        let block = line.trim_end_matches('*');
        // G30 and G31 state the blank there.
        if block.split(' ').any(|w| ["G30", "G31"].contains(&w)) || block.contains(';') {
            return String::new();
        }
        let centre = word(block, "I").zip(word(block, "J")).map(|(x, y)| self.to_centre([x, y]));
        self.go(block);
        let words = block.split(' ').filter(|w| !w.starts_with(['I', 'J'])).collect::<Vec<_>>().join(" ");
        let change = if word(block, "T").is_some() { "M6" } else { "" };
        format!("{words} {} {change}", centre.unwrap_or_default())
    }
}

/// The program in the words that the judge reads. A post with no tool change word names the tool of each
/// section in a comment.
pub(super) fn in_iso(name: &str, program: &str) -> String {
    let mut at = Stand::default();
    let changes = |l: &str| l.split(['(', ';']).next().is_some_and(|l| l.contains("M6") || l.contains("M06"));
    let lines: Vec<String> = match name {
        "Heidenhain Klartext" => program.lines().map(|l| at.klartext(l)).collect(),
        _ if name.contains("Heidenhain") => program.lines().map(|l| at.din(l)).collect(),
        _ if program.lines().any(changes) => return program.to_owned(),
        _ => {
            let tool = |l: &str| l.strip_prefix("(T").and_then(|l| l.split(' ').next()).and_then(|n| n.parse::<u32>().ok());
            program.lines().map(|l| tool(l).map_or_else(|| l.to_owned(), |n| format!("T{n} M6"))).collect()
        }
    };
    lines.join("\n")
}
