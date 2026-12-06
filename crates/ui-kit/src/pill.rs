//! Fold pills (#5230, revD slice 4 of #4245): a folded side pane shows as
//! a small rounded button at its own top corner of the view, with the
//! pane's title, an optional subject (the open operation) and its state
//! line as text with a glyph. The kit sees no dock: the shell passes the
//! view rect, the side and the top edge in, and turns the click into the
//! unfold. The accessible name is the fold chip's (`chip_label`), so a
//! screen reader and the tests find the same button as before.
//! Provenance: our own code, specced from the egui 0.3x docs (`Painter`,
//! `Response::widget_info`); no HSMWorks material involved.

use egui::{FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::fold::{ChipState, ChipTone, FoldSide, chip_edge, chip_label, chip_title_ink};
use crate::theme::Tokens;

/// The height of a pill, in points.
pub const PILL_HEIGHT: f32 = 24.0;

/// The space between a pill and the edge of the view.
pub const PILL_INSET: f32 = 8.0;

/// The space between two pills on the same side.
pub const PILL_GAP: f32 = 6.0;

/// The space inside the pill, left and right, and between its parts.
const PAD: f32 = 10.0;
const PART_GAP: f32 = 8.0;

/// The largest share of the view width that one pill takes, so that the
/// two top corners never meet and the centre of the view stays free.
const MAX_SHARE: f32 = 0.4;

/// The rect of a pill `want` points wide at the `side` top corner of
/// `view`, with its top at `top`. The width is clamped to `MAX_SHARE` of
/// the view. `None` when the view is not laid out, or has no room for a
/// pill at that height: the caller then keeps the chip in the folded pane.
pub fn pill_rect(view: Rect, side: FoldSide, top: f32, want: f32) -> Option<Rect> {
    if !(view.is_finite() && top.is_finite() && want.is_finite()) {
        return None;
    }
    let width = want.min(view.width() * MAX_SHARE);
    if width < 2.0 * PILL_HEIGHT || top < view.top() || top + PILL_HEIGHT > view.bottom() - PILL_INSET {
        return None;
    }
    let left = match side {
        FoldSide::Left => view.left() + PILL_INSET,
        FoldSide::Right => view.right() - PILL_INSET - width,
    };
    Some(Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, PILL_HEIGHT)))
}

/// What one pill says: the pane's title, the subject the pane shows (for
/// example the open operation), and the pane's state.
#[derive(Clone, Copy, Debug)]
pub struct PillText<'a> {
    pub title: &'a str,
    pub subject: Option<&'a str>,
    pub state: Option<&'a ChipState>,
}

fn job(sections: &[(&str, egui::Color32)], size: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (text, color) in sections {
        job.append(text, 0.0, egui::TextFormat::simple(FontId::proportional(size), *color));
    }
    job
}

/// The hover text: the accessible name, the subject, and the full state
/// line with its detail (a blocked reason).
pub fn pill_tip(text: &PillText<'_>) -> String {
    let mut tip = chip_label(text.title);
    if let Some(subject) = text.subject {
        tip.push('\n');
        tip.push_str(subject);
    }
    if let Some(st) = text.state {
        tip.push('\n');
        tip.push_str(&st.line());
        if !st.detail.is_empty() {
            tip.push_str(" - ");
            tip.push_str(&st.detail);
        }
    }
    tip
}

/// The words a pill paints first (revD): the subject when the pane shows
/// one (the open operation), else the pane title. Never both.
pub fn pill_lead<'a>(text: &PillText<'a>) -> &'a str {
    text.subject.unwrap_or(text.title)
}

/// Draw one pill at the `side` top corner of `view`, its top at `top`.
/// Each part is its own text: the subject (or, without one, the title),
/// and the state line (glyph, space, text) as one run. A part that does not fit is clipped at
/// the pill's edge; the tooltip keeps all of it. `None` when `pill_rect`
/// finds no room. The response is clicked when the user asks to unfold.
pub fn fold_pill(
    ui: &mut Ui,
    view: Rect,
    side: FoldSide,
    top: f32,
    id: egui::Id,
    text: &PillText<'_>,
    pal: &Tokens,
) -> Option<Response> {
    let size = pal.font_row;
    let hovered_before = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let title_ink = chip_title_ink(pal, hovered_before);
    // revD: a pill that has a subject shows the subject alone; the pane
    // title is then only in the tooltip and the accessible name.
    let lead_ink = if text.subject.is_some() { pal.text } else { title_ink };
    let mut parts = vec![ui.painter().layout_job(job(&[(pill_lead(text), lead_ink)], size))];
    if let Some(st) = text.state {
        let glyph_ink = match st.tone {
            ChipTone::Ok => pal.text_dim,
            ChipTone::Attention => pal.warn_ink,
        };
        let sections = [(st.glyph(), glyph_ink), (" ", pal.text), (st.text.as_str(), pal.text)];
        parts.push(ui.painter().layout_job(job(&sections, size)));
    }
    let content: f32 = parts.iter().map(|g| g.size().x).sum::<f32>() + PART_GAP * (parts.len().saturating_sub(1)) as f32;
    let rect = pill_rect(view, side, top, content + 2.0 * PAD)?;
    // click_and_drag, not click: the view under the pill senses both, so a
    // press or a drag that starts on the pill must be the pill's alone and
    // never a pick or an orbit in the view under it.
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let label = chip_label(text.title);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let painter = ui.painter_at(rect);
    let radius = PILL_HEIGHT / 2.0;
    painter.rect_filled(rect, radius, pal.ink_alt);
    let (edge_w, edge) = chip_edge(pal, resp.hovered());
    painter.rect_stroke(rect, radius, Stroke::new(edge_w, edge), StrokeKind::Inside);
    let mut x = rect.left() + PAD;
    for galley in parts {
        let w = galley.size().x;
        let pos = Pos2::new(x, rect.center().y - galley.size().y / 2.0);
        painter.galley(pos, galley, pal.text);
        x += w + PART_GAP;
        if x >= rect.right() - PAD {
            break;
        }
    }
    Some(resp.on_hover_text(pill_tip(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> Rect {
        Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(1000.0, 600.0))
    }

    #[test]
    fn a_left_pill_sits_at_the_left_top_corner() {
        let Some(r) = pill_rect(view(), FoldSide::Left, 60.0, 200.0) else { panic!("room for a pill") };
        assert_eq!(r.left(), 100.0 + PILL_INSET);
        assert_eq!(r.top(), 60.0);
        assert_eq!(r.width(), 200.0);
        assert_eq!(r.height(), PILL_HEIGHT);
    }

    #[test]
    fn a_right_pill_sits_at_the_right_top_corner() {
        let Some(r) = pill_rect(view(), FoldSide::Right, 60.0, 200.0) else { panic!("room for a pill") };
        assert_eq!(r.right(), 1100.0 - PILL_INSET);
        assert_eq!(r.width(), 200.0);
    }

    #[test]
    fn a_long_pill_is_clamped_so_the_corners_never_meet() {
        let Some(l) = pill_rect(view(), FoldSide::Left, 60.0, 5000.0) else { panic!("room") };
        let Some(r) = pill_rect(view(), FoldSide::Right, 60.0, 5000.0) else { panic!("room") };
        assert!(l.right() < r.left(), "{l:?} and {r:?} overlap");
        assert!((l.width() - 1000.0 * MAX_SHARE).abs() < 1e-3);
    }

    #[test]
    fn no_room_gives_no_pill() {
        let narrow = Rect::from_min_size(Pos2::ZERO, Vec2::new(60.0, 600.0));
        assert!(pill_rect(narrow, FoldSide::Left, 8.0, 200.0).is_none(), "too narrow");
        assert!(pill_rect(view(), FoldSide::Left, 640.0, 200.0).is_none(), "below the view");
        assert!(pill_rect(view(), FoldSide::Left, 10.0, 200.0).is_none(), "above the view");
        assert!(pill_rect(view(), FoldSide::Left, f32::NAN, 200.0).is_none(), "not laid out");
        assert!(pill_rect(Rect::NOTHING, FoldSide::Left, 60.0, 200.0).is_none(), "no view");
    }

    #[test]
    fn a_pill_with_a_subject_leads_with_the_subject_not_the_title() {
        let st = ChipState { tone: ChipTone::Ok, text: "Up to date".into(), detail: String::new() };
        let with = PillText { title: "Properties", subject: Some("Contour1"), state: Some(&st) };
        let without = PillText { title: "Browser", subject: None, state: Some(&st) };
        assert_eq!(pill_lead(&with), "Contour1");
        assert_eq!(pill_lead(&without), "Browser");
        assert!(pill_tip(&with).starts_with("Unfold Properties"), "the title stays in the name");
    }

    #[test]
    fn the_tip_keeps_the_name_the_subject_and_the_state() {
        let st = ChipState { tone: ChipTone::Attention, text: "Blocked".into(), detail: "no tool".into() };
        let tip = pill_tip(&PillText { title: "Properties", subject: Some("Contour1"), state: Some(&st) });
        assert_eq!(tip, "Unfold Properties\nContour1\n\u{26A0} Blocked - no tool");
    }
}
