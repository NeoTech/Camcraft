//! 2-axis lathe block decoder and milling-only word refusals.
//! Provenance: clean-room decoder over `crate::lexer::ParsedLine` enforcing RS-274/ISO 6983 and 2-axis lathe word rules (Fanuc 0i-F B-64602EN/01, LinuxCNC lathe reference).

use crate::dialect::LatheDialect;
use crate::lexer::{CodeNum, ParsedLine, Word};
use crate::types::GcodeError;

/// Decoded words on a single 2-axis lathe block.
#[derive(Clone, Debug)]
pub(super) struct LatheBlock {
    pub(super) line: usize,
    pub(super) is_percent: bool,
    pub(super) program_number: Option<u32>,
    pub(super) g_codes: Vec<CodeNum>,
    pub(super) m_codes: Vec<CodeNum>,
    pub(super) x: Option<f64>,
    pub(super) z: Option<f64>,
    pub(super) u: Option<f64>,
    pub(super) w: Option<f64>,
    pub(super) i: Option<f64>,
    pub(super) j: Option<f64>,
    pub(super) k: Option<f64>,
    pub(super) r: Option<f64>,
    pub(super) p: Option<(f64, String)>,
    pub(super) q: Option<(f64, String)>,
    pub(super) f: Option<f64>,
    pub(super) s: Option<f64>,
    pub(super) d: Option<f64>,
    pub(super) h: Option<f64>,
    pub(super) t: Option<(f64, String)>,
}

impl LatheBlock {
    pub(super) fn has_executable_words(&self) -> bool {
        !self.g_codes.is_empty()
            || !self.m_codes.is_empty()
            || self.x.is_some()
            || self.z.is_some()
            || self.u.is_some()
            || self.w.is_some()
            || self.i.is_some()
            || self.j.is_some()
            || self.k.is_some()
            || self.r.is_some()
            || self.p.is_some()
            || self.q.is_some()
            || self.f.is_some()
            || self.s.is_some()
            || self.d.is_some()
            || self.h.is_some()
            || self.t.is_some()
    }

    pub(super) fn has_axis_words(&self) -> bool {
        self.x.is_some() || self.z.is_some() || self.u.is_some() || self.w.is_some()
    }

    pub(super) fn has_g(&self, major: u32, minor: Option<u32>) -> bool {
        self.g_codes.iter().any(|c| c.major == major && c.minor == minor)
    }
}

fn set_once<T>(line: usize, letter: char, slot: &mut Option<T>, val: T) -> Result<(), GcodeError> {
    if slot.is_some() {
        return Err(GcodeError::Syntax {
            line,
            message: format!("duplicate '{letter}' word on block"),
        });
    }
    *slot = Some(val);
    Ok(())
}

/// Decode one tokenized line for a 2-axis lathe dialect, refusing milling-only words.
pub(super) fn decode_lathe_block(
    parsed: &ParsedLine,
    dialect: LatheDialect,
) -> Result<LatheBlock, GcodeError> {
    let line = parsed.line;
    let mut b = LatheBlock {
        line,
        is_percent: parsed.is_percent,
        program_number: parsed.program_number,
        g_codes: Vec::new(),
        m_codes: Vec::new(),
        x: None,
        z: None,
        u: None,
        w: None,
        i: None,
        j: None,
        k: None,
        r: None,
        p: None,
        q: None,
        f: None,
        s: None,
        d: None,
        h: None,
        t: None,
    };

    for w in &parsed.words {
        decode_word(line, w, &mut b)?;
    }

    // J and H are only valid on Tormach G76; D only on Tormach G96 clamp.
    let is_tormach_g76 = dialect == LatheDialect::Tormach && b.has_g(76, None);
    let is_tormach_g96 = dialect == LatheDialect::Tormach && b.has_g(96, None);
    if b.j.is_some() && !is_tormach_g76 {
        return Err(GcodeError::UnsupportedCode {
            line,
            code: "J".to_string(),
            reason: "J word is milling-only outside Tormach G76 in 2-axis lathe mode".to_string(),
        });
    }
    if b.h.is_some() && !is_tormach_g76 {
        return Err(GcodeError::UnsupportedCode {
            line,
            code: "H".to_string(),
            reason: "H tool-length register is milling-only in 2-axis lathe mode; use TttOO".to_string(),
        });
    }
    if b.d.is_some() && !is_tormach_g96 {
        return Err(GcodeError::UnsupportedCode {
            line,
            code: "D".to_string(),
            reason: "D register is milling-only outside Tormach G96 clamp in 2-axis lathe mode".to_string(),
        });
    }
    Ok(b)
}

fn decode_word(line: usize, w: &Word, b: &mut LatheBlock) -> Result<(), GcodeError> {
    match w.letter {
        'G' => {
            let code = w.code.clone().ok_or_else(|| GcodeError::Syntax {
                line,
                message: format!("invalid G-code '{}'", w.raw),
            })?;
            b.g_codes.push(code);
        }
        'M' => {
            let code = w.code.clone().ok_or_else(|| GcodeError::Syntax {
                line,
                message: format!("invalid M-code '{}'", w.raw),
            })?;
            b.m_codes.push(code);
        }
        'X' => set_once(line, 'X', &mut b.x, w.value)?,
        'Z' => set_once(line, 'Z', &mut b.z, w.value)?,
        'U' => set_once(line, 'U', &mut b.u, w.value)?,
        'W' => set_once(line, 'W', &mut b.w, w.value)?,
        'I' => set_once(line, 'I', &mut b.i, w.value)?,
        'J' => set_once(line, 'J', &mut b.j, w.value)?,
        'K' => set_once(line, 'K', &mut b.k, w.value)?,
        'R' => set_once(line, 'R', &mut b.r, w.value)?,
        'P' => set_once(line, 'P', &mut b.p, (w.value, w.raw.clone()))?,
        'Q' => set_once(line, 'Q', &mut b.q, (w.value, w.raw.clone()))?,
        'F' => set_once(line, 'F', &mut b.f, w.value)?,
        'S' => set_once(line, 'S', &mut b.s, w.value)?,
        'D' => set_once(line, 'D', &mut b.d, w.value)?,
        'H' => set_once(line, 'H', &mut b.h, w.value)?,
        'T' => set_once(line, 'T', &mut b.t, (w.value, w.raw.clone()))?,
        'Y' => {
            return Err(GcodeError::UnsupportedCode {
                line,
                code: "Y".to_string(),
                reason: "Y axis word is milling-only in 2-axis lathe mode".to_string(),
            });
        }
        'A' | 'B' | 'C' => {
            return Err(GcodeError::UnsupportedCode {
                line,
                code: w.letter.to_string(),
                reason: format!("rotary word '{}' is not supported in 2-axis lathe mode", w.letter),
            });
        }
        other => {
            return Err(GcodeError::UnknownWord {
                line,
                word: other.to_string(),
            });
        }
    }
    Ok(())
}
