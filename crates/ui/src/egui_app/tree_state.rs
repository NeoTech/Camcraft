//! The state column of a Browser row (#5498): a word and a glyph at the right
//! edge of the row, drawn whole. The name takes the cut when the row is
//! narrow. The word comes from `OperationState` (#5488) in `browser_tree`.
//! Provenance: our own layout; the glyphs are the bundled status badges.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Vec2};

use super::icons::{Icon, IconSet};
use crate::state::State;
use super::theme::Tokens;

/// Which ink the state word wears. The word and the glyph carry the meaning,
/// so the ink is never the only cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Warn,
    /// The error ink (#5887): a failed generation, which a click on the word
    /// opens in the Issues card. The ink comes with it, from the refusal ink
    /// of the live palette (`colorvision`), as the card's own "failed".
    Error(Color32),
}

/// The state column of one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowState {
    pub word: &'static str,
    pub glyph: Icon,
    pub tone: Tone,
    /// Hover text of the whole row (the kind, or the reason of a refusal).
    pub hover: String,
}

/// Gap between the word and its glyph, and glyph edge as a share of the row glyph.
const GAP: f32 = 4.0;
const GLYPH_SHARE: f32 = 0.75;

impl RowState {
    /// The ink of the word and the glyph. A selected row sits on
    /// `selection_bg`, where the dim and warn inks fall under the body tier
    /// (the warn ink reads 1.46:1 on the light theme): it takes the row's
    /// body ink, as the name and the suffix do (`painted::row_inks`). The
    /// word and the glyph stay the cue of the state.
    pub(super) fn ink(&self, pal: &Tokens, selected: bool) -> Color32 {
        if selected {
            return super::painted::row_inks(pal, false, true).0;
        }
        match self.tone {
            Tone::Quiet => pal.text_dim,
            Tone::Warn => pal.warn_ink,
            Tone::Error(ink) => ink,
        }
    }

    /// The ink of the glyph. On a selected row the word keeps the body ink
    /// (the error ink on the selection band is under 4.5:1 in the dark
    /// theme), but a failed row's glyph keeps the error ink: a mark needs
    /// 3:1, and the band gives it (3.10 dark, 5.44 light).
    pub(super) fn glyph_ink(&self, pal: &Tokens, selected: bool) -> Color32 {
        match self.tone {
            Tone::Error(ink) => ink,
            _ => self.ink(pal, selected),
        }
    }

    /// Whether a click on the word opens the Issues card at this row.
    pub(super) fn opens_issues(&self) -> bool {
        matches!(self.tone, Tone::Error(_))
    }

    /// The word and glyph column: its rectangle, with its right edge at
    /// `right`, the row's top and bottom.
    pub(super) fn column(&self, painter: &Painter, ink: Color32, row: Rect, right: f32, font: f32, glyph_px: f32) -> Rect {
        let w = self.width(painter, ink, font, glyph_px);
        Rect::from_min_max(Pos2::new(right - w, row.top()), Pos2::new(right, row.bottom()))
    }

    /// Width of the column: word, gap, glyph. Never zero for a real state.
    pub(super) fn width(&self, painter: &Painter, ink: Color32, font: f32, glyph_px: f32) -> f32 {
        let word = painter.layout_no_wrap(self.word.to_owned(), FontId::proportional(font), ink);
        word.size().x + GAP + glyph_px * GLYPH_SHARE
    }

    /// Paint the column with its right edge at `right`, centred on `y`.
    pub(super) fn paint(&self, painter: &Painter, inks: (Color32, Color32), icons: Option<&IconSet>, at: Pos2, font: f32, glyph_px: f32) {
        // The word ink and the glyph ink (a failed row keeps its glyph red on the selection band).
        let (ink, glyph_ink) = inks;
        // `at`: the right edge and the vertical centre of the column.
        let (right, y) = (at.x, at.y);
        let g = glyph_px * GLYPH_SHARE;
        if let Some(tex) = icons.and_then(|s| s.texture(self.glyph)) {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(tex.id(), Rect::from_center_size(Pos2::new(right - g * 0.5, y), Vec2::splat(g)), uv, glyph_ink);
        }
        painter.text(Pos2::new(right - g - GAP, y), Align2::RIGHT_CENTER, self.word, FontId::proportional(font), ink);
    }
}

/// The state word of the Browser row, read from the one `OperationState`
/// word (#5488): no second rule for what a row says. A blocked row shows its
/// own reason on the hover text.
pub(crate) fn row_tag(word: crate::operation_state::Word) -> &'static str {
    use crate::operation_state::Word;
    match word {
        Word::Never => "never",
        Word::Stale => "stale",
        Word::PostRefused => "refused",
        Word::Failed => "failed",
        Word::Review => "review",
        Word::UpToDate => "current",
        Word::Blocked => "blocked",
    }
}

/// The glyph beside the state word, from the same `OperationState` word.
pub(crate) fn row_state_glyph(word: crate::operation_state::Word) -> Icon {
    use crate::operation_state::Word;
    match word {
        Word::Never => Icon::BadgeNever,
        Word::Stale => Icon::BadgeStale,
        Word::UpToDate => Icon::BadgeOk,
        Word::PostRefused | Word::Failed | Word::Review | Word::Blocked => Icon::BadgeWarning,
    }
}

/// The state column of an operation row (#5498). Only a state that exists is
/// drawn. The kind and the reason of a refusal ride the hover text.
pub(crate) fn row_state(word: crate::operation_state::Word, kind: &str, why: Option<&str>) -> RowState {
    use crate::operation_state::Word;
    let tone = if matches!(word, Word::Never | Word::UpToDate) { Tone::Quiet } else { Tone::Warn };
    let hover = match why {
        Some(why) => format!("{kind}: blocked - {why}"),
        None => kind.to_owned(),
    };
    RowState { word: row_tag(word), glyph: row_state_glyph(word), tone, hover }
}

/// The setup hint at the foot of the Browser (revD, #5498): shown while the
/// program has no operation yet.
pub(crate) const SETUP_HINT: &str = "Setup first: machine, stock and work zero, then the operations in program order.";

/// True while the hint stands: no operation in the program.
pub(crate) fn setup_hint_shown(state: &State) -> bool {
    camcraft_app::program_entry::sequence(&state.world).is_empty()
}
