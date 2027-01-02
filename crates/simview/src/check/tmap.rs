//! The T map of `camcraft-sim check` (`--tools`): each tool that the caller states, with
//! each word read and refused by name before any file is judged. It was a part of `args`
//! (#2586), and it has this module since #9520.
//! Provenance: our own command line (split from `args` for #9520 and #9577); the ends of a
//! cutter are handbook terms.

use std::collections::BTreeMap;

use super::args::number;

/// A tool that follows a hole that another tool made (#9520). It cuts the wall of the hole
/// and has no edge at its centre, so the plunge law reads its centre only (#7967), and its
/// cutting length does not limit the depth of the hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleTool {
    Tap,
    Reamer,
    Bore,
    Counterbore,
    ThreadMill,
}

impl HoleTool {
    const ALL: [Self; 5] = [Self::Tap, Self::Reamer, Self::Bore, Self::Counterbore, Self::ThreadMill];
    /// The words of the T map, as a message lists them.
    const WORDS: &'static str = "tap, reamer, bore, counterbore, thread-mill";

    /// The word of the T map.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Tap => "tap",
            Self::Reamer => "reamer",
            Self::Bore => "bore",
            Self::Counterbore => "counterbore",
            Self::ThreadMill => "thread-mill",
        }
    }

    /// The tool as a sentence names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Tap => "a tap",
            Self::Reamer => "a reamer",
            Self::Bore => "a boring bar",
            Self::Counterbore => "a counterbore",
            Self::ThreadMill => "a thread mill",
        }
    }

    fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }
}

/// One tool of the T map, in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolSpec {
    pub diameter: f64,
    pub ball: bool,
    /// A touch probe: it measures and removes no stock, so a stopped spindle is not a finding (#7966).
    pub probe: bool,
    pub flute: Option<f64>,
    /// (diameter, length)
    pub shank: Option<(f64, f64)>,
    /// (diameter, length)
    pub holder: Option<(f64, f64)>,
    /// The tool has an edge at its centre (#7967); `None`: not stated.
    pub center_cut: Option<bool>,
    /// The T map states a flat end (`flat`, #9519): the end that a tool with no end word is cut with.
    pub flat: bool,
    /// The corner radius of a bull nose (`corner=`).
    pub corner: Option<f64>,
    /// The point angle of a drill, in degrees (`point=`); [`Self::cone`] is what cuts.
    pub point: Option<f64>,
    /// The tool is no cylinder with one of the ends above (`form`, #9577): `diameter` is its
    /// largest one, and the stock check leaves all the material that the tool cuts.
    pub form: bool,
    /// The tool follows a hole (`tap`, `reamer`, `bore`, `counterbore`, `thread-mill`, #9520).
    pub hole: Option<HoleTool>,
}

impl ToolSpec {
    /// The cotangent of the half point angle of a drill: the cone that the stock engine cuts.
    #[must_use]
    pub fn cone(&self) -> Option<f64> {
        self.point.map(super::cutter::cotangent)
    }

    /// Whether the end of the cutter is stated; a tool that states none is cut as a flat end.
    #[must_use]
    pub fn end_stated(&self) -> bool {
        self.ball || self.flat || self.corner.is_some() || self.point.is_some() || self.form
    }
}

/// A positive length, by the name of its word.
fn length(word: &str, s: &str) -> Result<f64, String> {
    number(word, s).filter(|v| *v > 0.0).ok_or_else(|| format!("--tools: {word} must be a positive length, not {s:?}"))
}

/// `<diameter>x<length>`, each positive.
fn band(word: &str, s: &str) -> Result<(f64, f64), String> {
    let (d, l) = s.split_once(['x', 'X']).ok_or_else(|| format!("--tools: {word} needs <diameter>x<length>, not {s:?}"))?;
    Ok((length(word, d)?, length(word, l)?))
}

/// The corner radius of the bull nose T`n`: under half the diameter `d`.
fn corner(n: u32, d: f64, s: &str) -> Result<f64, String> {
    let r = length("corner", s)?;
    if r >= 0.5 * d {
        return Err(format!("--tools: T{n}: the corner radius {s} is not under half the diameter (a ball end has the word ball)"));
    }
    Ok(r)
}

/// The point angle of the drill T`n` of diameter `d`, in degrees: one that draws a cone, as for a tool of a sim job.
fn point(n: u32, d: f64, s: &str) -> Result<f64, String> {
    let angle = number("point", s)
        .filter(|a| *a > 0.0 && *a < 180.0)
        .ok_or_else(|| format!("--tools: T{n}: point must be an angle over 0 and under 180 degrees (a twist drill has 118), not {s:?}"))?;
    if super::cutter::draws_cone(d, angle) { Ok(angle) } else { Err(format!("--tools: T{n} states a point angle of {s} degrees, which draws no cone")) }
}

/// `T1=6,T2=10:ball,...` into `out`. A tool stated two times refuses.
pub(super) fn tool_map(s: &str, out: &mut BTreeMap<u32, ToolSpec>) -> Result<(), String> {
    if s.to_ascii_lowercase().ends_with(".camtools") {
        return Err(format!(
            "--tools {s:?}: a .camtools library is not read yet (#4465: its reader is in camcraft-app, \
             and it states no T numbers); give a T map such as T1=6,T2=10:ball"
        ));
    }
    for item in s.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let (t, rest) = item.split_once('=').ok_or_else(|| format!("--tools: {item:?} needs T<n>=<diameter>"))?;
        let n = t
            .trim()
            .strip_prefix(['T', 't'])
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or_else(|| format!("--tools: {t:?} is not a tool number such as T1"))?;
        let mut words = rest.split(':');
        let d = length(&format!("T{n} diameter"), words.next().unwrap_or_default())?;
        let mut spec = ToolSpec {
            diameter: d, ball: false, probe: false, flute: None, shank: None, holder: None, center_cut: None, flat: false, corner: None, point: None, hole: None, form: false,
        };
        for w in words {
            match w.split_once('=') {
                None if w == "ball" => spec.ball = true,
                None if w == "flat" => spec.flat = true,
                None if w == "form" => spec.form = true,
                None if w == "probe" => spec.probe = true,
                None if w == "center-cut" || w == "no-center-cut" => {
                    if spec.center_cut.replace(w == "center-cut").is_some() {
                        return Err(format!("--tools: T{n} states center-cut or no-center-cut two times"));
                    }
                }
                Some(("flute", v)) => spec.flute = Some(length("flute", v)?),
                Some(("shank", v)) => spec.shank = Some(band("shank", v)?),
                Some(("holder", v)) => spec.holder = Some(band("holder", v)?),
                Some(("corner", v)) => spec.corner = Some(corner(n, d, v)?),
                Some(("point", v)) => spec.point = Some(point(n, d, v)?),
                _ => {
                    let Some(kind) = HoleTool::of(w) else {
                        return Err(format!(
                            "--tools: T{n}: unknown word {w:?} (flat, ball, corner=, point=, form, probe, flute=, shank=, holder=, center-cut, no-center-cut, {})",
                            HoleTool::WORDS
                        ));
                    };
                    if spec.hole.replace(kind).is_some() {
                        return Err(format!("--tools: T{n} states a kind two times ({}): a tool is of one kind", HoleTool::WORDS));
                    }
                }
            }
        }
        if [spec.flat, spec.ball, spec.corner.is_some(), spec.point.is_some(), spec.form].iter().filter(|stated| **stated).count() > 1 {
            return Err(format!("--tools: T{n} states more than one end (flat, ball, corner=, point=, form): a cutter has one"));
        }
        // A ball end and a drill point have an edge at the centre. A tool that follows a hole has none.
        let centre = spec.ball || spec.point.is_some();
        if let Some(kind) = spec.hole {
            if spec.probe {
                return Err(format!("--tools: T{n} states probe and {}: a touch probe is not a tool that follows a hole", kind.word()));
            }
            if spec.form {
                return Err(format!(
                    "--tools: T{n} states form and {}: the check has no rule for a form tool that follows a hole. \
                     State form for a tool that is no cylinder, or the kind for one that is",
                    kind.word()
                ));
            }
            if centre || spec.center_cut == Some(true) {
                return Err(format!(
                    "--tools: T{n} states {} and an edge at its centre (center-cut, ball or point=): a tool that follows a hole has none. \
                     State a tool that cuts at its centre as a mill or a drill",
                    kind.word()
                ));
            }
            spec.center_cut = Some(false);
        } else if centre {
            spec.center_cut.get_or_insert(true);
        }
        if out.insert(n, spec).is_some() {
            return Err(format!("--tools states T{n} two times"));
        }
    }
    if out.is_empty() {
        return Err("--tools states no tool".into());
    }
    Ok(())
}
