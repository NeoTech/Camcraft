//! Pane folds (#4483, #5230) on the panel engine (#5229). The fold arrow
//! is the kit's own collapse button on each card; the fact "this card is
//! folded" is the engine's `collapsed` flag, so a saved setup keeps it.
//! The kit draws a collapsed card as its header strip and has no rail, so
//! a folded side card becomes a pill on the view (`fold_pill`, revD): the
//! fold law takes the card out of the engine (its tabs closed, each place
//! remembered by the engine) and keeps here what the engine has no field
//! for - the card's tabs, its active tab and its open width. A click on
//! the pill puts the card back, open, at that width. Only a view with no
//! room for a pill keeps the kit's collapsed strip.
//! - The viewport never folds: it is no panel (the permanence law).
//! - Only a docked side card alone in its column becomes a pill; a card
//!   stacked with another, a floating or a bottom card keeps the kit's own
//!   collapse (its header strip).
//!
//! Folds are view state: immediate-mode, never a command, never in the
//! project file.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_ui_kit::fold::FoldSide;
use solidcraft_panel_layout::{Layout, Mutation, Zone};

use super::engine::{self, Engine};
use super::places;
use crate::egui_app::shell::Tab;

/// One folded side card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaneFold {
    /// The card's active tab when it folded: the pill's title.
    pub(crate) key: Tab,
    /// The card's tabs, in their order.
    pub(crate) tabs: Vec<Tab>,
    /// The card's open width, put back on unfold.
    pub(crate) width: f32,
    pub(crate) side: FoldSide,
    /// Whether the card is out of the engine and shows as a pill.
    pub(crate) pilled: bool,
}

fn side_of(zone: Zone) -> Option<FoldSide> {
    match zone {
        Zone::Left => Some(FoldSide::Left),
        Zone::Right => Some(FoldSide::Right),
        _ => None,
    }
}

/// Whether the side card `s` is the only card of its column. A card
/// stacked over or under another keeps the kit's own collapse (its header
/// strip in the column), as a stacked pane always folded to its tab bar.
fn alone_in_column(layout: &Layout, s: &solidcraft_panel_layout::Section) -> bool {
    s.column.as_ref().is_some_and(|c| layout.sections.iter().filter(|o| o.column.as_ref() == Some(c)).count() == 1)
}

/// The tabs of a section, as panes.
fn tabs_of(ids: &[solidcraft_panel_layout::InstanceId]) -> Vec<Tab> {
    ids.iter().filter_map(|i| engine::tab_of(&i.0)).collect()
}

/// Fold the docked card that holds `tab`, the way its collapse button
/// does. The viewport (and a closed or floating pane) refuses. Returns
/// whether the card is folded now; the fold law turns it into a pill on
/// the next settle.
pub(super) fn fold(engine: &mut Engine, folds: &[PaneFold], tab: &Tab) -> Result<bool, String> {
    if folds.iter().any(|f| f.tabs.contains(tab)) {
        return Ok(true);
    }
    let Some(s) = places::section_of(engine.layout(), tab) else { return Ok(false) };
    if !s.location.zone().docked() {
        return Ok(false);
    }
    if s.collapsed {
        return Ok(true);
    }
    let section = s.id.clone();
    engine.apply(vec![Mutation::Collapse { section, collapsed: true }])?;
    Ok(true)
}

/// Whether the card that holds `tab` is folded.
pub(super) fn is_folded(layout: &Layout, folds: &[PaneFold], tab: &Tab) -> bool {
    folds.iter().any(|f| f.tabs.contains(tab)) || places::section_of(layout, tab).is_some_and(|s| s.collapsed)
}

/// Put the card back into the engine: each tab reopens at the place the
/// engine remembered for it (the engine restores the collapsed flag).
fn bring_back(engine: &mut Engine, fold: &PaneFold) -> Result<(), String> {
    for tab in &fold.tabs {
        if places::is_open(engine.layout(), tab) {
            continue;
        }
        let (Some(kind), Some(instance)) = (engine::kind_of(tab), engine::instance_of(tab)) else { continue };
        engine.apply(vec![Mutation::Open { kind, instance, destination: None }])?;
    }
    Ok(())
}

/// Unfold the card of `fold`: back in the engine, open, its active tab
/// active, at its open width.
fn open_again(engine: &mut Engine, fold: &PaneFold) -> Result<(), String> {
    bring_back(engine, fold)?;
    let layout = engine.layout();
    let Some(s) = places::section_of(layout, &fold.key) else { return Ok(()) };
    let mut steps = vec![Mutation::Collapse { section: s.id.clone(), collapsed: false }];
    if let Some(instance) = engine::instance_of(&fold.key) {
        steps.push(Mutation::Activate { instance });
    }
    engine.apply(steps)?;
    // The width is best effort: a window too narrow for the stored width
    // keeps the engine's own.
    if let Some(s) = places::section_of(engine.layout(), &fold.key)
        && let Some(column) = s.column.clone()
        && engine.apply(vec![Mutation::SetColumnWidth { column, width: fold.width }]).is_err()
    {
        diag_info!("pane fold: the open width {} does not fit; the engine keeps its own", fold.width);
    }
    Ok(())
}

/// Unfold the card that holds `tab` and give it its open width back.
pub(super) fn unfold(engine: &mut Engine, folds: &mut Vec<PaneFold>, tab: &Tab) -> Result<(), String> {
    if let Some(at) = folds.iter().position(|f| f.tabs.contains(tab)) {
        let fold = folds.remove(at);
        return open_again(engine, &fold);
    }
    let Some(s) = places::section_of(engine.layout(), tab).filter(|s| s.collapsed) else { return Ok(()) };
    let section = s.id.clone();
    engine.apply(vec![Mutation::Collapse { section, collapsed: false }])
}

/// Drop `tab` from the folds (the View door closed it while folded).
/// Returns whether a fold held it.
pub(super) fn forget(folds: &mut Vec<PaneFold>, tab: &Tab) -> bool {
    let Some(at) = folds.iter().position(|f| f.tabs.contains(tab)) else { return false };
    let fold = &mut folds[at];
    fold.tabs.retain(|t| t != tab);
    if fold.tabs.is_empty() {
        folds.remove(at);
    } else if fold.key == *tab {
        fold.key = fold.tabs[0].clone();
    }
    true
}

/// The fold law, once a frame before the cards lay out. Each collapsed
/// docked side card is recorded with its open width; while the pills fit
/// it leaves the engine (no strip, the view takes the room), and while
/// they do not it comes back as the kit's collapsed strip. A card that the
/// kit's own button unfolded gets its width back. Returns whether anything
/// moved, so the shell asks for one more frame.
pub(super) fn settle(engine: &mut Engine, folds: &mut Vec<PaneFold>, pills_fit: bool) -> Result<bool, String> {
    let mut moved = false;
    // Record each newly collapsed side card.
    let collapsed: Vec<PaneFold> = engine
        .layout()
        .sections
        .iter()
        .filter(|s| s.collapsed)
        .filter(|s| alone_in_column(engine.layout(), s))
        .filter_map(|s| {
            let side = side_of(s.location.zone())?;
            let key = engine::tab_of(&s.active.0)?;
            let width = places::column_width(engine.layout(), s).unwrap_or(s.size.width);
            Some(PaneFold { key, tabs: tabs_of(&s.tabs), width, side, pilled: false })
        })
        .collect();
    for fold in collapsed {
        if !folds.iter().any(|f| f.key == fold.key) {
            folds.push(fold);
            moved = true;
        }
    }
    let mut keep = Vec::with_capacity(folds.len());
    for mut fold in std::mem::take(folds) {
        let in_engine = places::is_open(engine.layout(), &fold.key);
        if !fold.pilled && !in_engine {
            // Closed by its own close while folded: a closed pane forgets
            // its fold, and a reopened one starts open.
            moved = true;
            continue;
        }
        if !fold.pilled && places::section_of(engine.layout(), &fold.key).is_some_and(|s| !s.collapsed) {
            // Unfolded by the kit's own button: the open width comes back.
            open_again(engine, &fold)?;
            moved = true;
            continue;
        }
        if pills_fit && !fold.pilled {
            // Refresh the tab list: the card may have changed while it
            // was a strip.
            if let Some(s) = places::section_of(engine.layout(), &fold.key) {
                fold.tabs = tabs_of(&s.tabs);
            }
            let closes = fold
                .tabs
                .iter()
                .filter_map(engine::instance_of)
                .map(|instance| Mutation::Close { instance })
                .collect();
            engine.apply(closes)?;
            fold.pilled = true;
            moved = true;
        } else if !pills_fit && fold.pilled {
            bring_back(engine, &fold)?;
            fold.pilled = false;
            moved = true;
        }
        keep.push(fold);
    }
    *folds = keep;
    Ok(moved)
}

/// A copy of `layout` for a saved setup: each folded card back in the
/// engine, collapsed, at its open width - so a load unfolds it to the
/// width it had (#4483).
pub(super) fn saved_copy(layout: &Layout, folds: &[PaneFold]) -> Result<Layout, String> {
    if folds.is_empty() {
        return Ok(layout.clone());
    }
    let mut copy = Engine::new(layout.clone())?;
    for fold in folds {
        bring_back(&mut copy, fold)?;
        if let Some(s) = places::section_of(copy.layout(), &fold.key)
            && let Some(column) = s.column.clone()
            && copy.apply(vec![Mutation::SetColumnWidth { column, width: fold.width }]).is_err()
        {
            diag_info!("pane fold: the open width {} does not fit the saved column", fold.width);
        }
    }
    Ok(copy.layout().clone())
}
