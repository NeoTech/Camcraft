//! Playback-only viewport controls. Provenance: CamCraft's display menu,
//! our own tool classes and the live stock field. No vendor UI or assets.

use super::{choice, switch};
use crate::play_inspect::{Paths, Tool, spindle};
use crate::state::State;
use solidcraft_ui_kit::Item;

#[path = "motion_panel.rs"]
mod motion;
#[path = "spindle_panel.rs"]
mod panel;

pub(crate) const MENU: &str = "Playback view";
pub(crate) const OPTIONS: &str = "Playback options";
pub(crate) const REVERSE: &str = "Reverse direction";
pub(crate) const REPEAT: &str = "Repeat playback";
pub(crate) const COMPLETE: &str = "Complete tool";
pub(crate) const CLEAR_HOLDER: &str = "Transparent holder";
pub(crate) const CUTTING: &str = "Cutting edges only";
pub(crate) const HIDDEN: &str = "Hide tool";
pub(crate) const POINT: &str = "Programmed point";
pub(crate) const MODEL: &str = "Design bodies";
pub(crate) const FIXTURES: &str = "Fixtures";
pub(crate) const SECTION: &str = "Spindle section";
pub(crate) const MAP: &str = "Toolpath map";
pub(crate) const FRAME_STOCK: &str = "Frame turning stock";
pub(crate) const RESET: &str = "Reset playback options";
pub(crate) const NORMAL_PATH: &str = "Usual toolpaths";
pub(crate) const CURRENT_PATH: &str = "Current operation only";
pub(crate) const MOVE_PATH: &str = "Active move only";
pub(crate) const HIDE_PATH: &str = "Hide toolpaths";

pub(super) fn items(state: &State) -> Item {
    let v = &state.inspect;
    let mut rows = vec![
        choice(COMPLETE, COMPLETE, v.tool == Tool::Complete, "Show all available parts of the tool and holder."),
        choice(
            CLEAR_HOLDER,
            CLEAR_HOLDER,
            v.tool == Tool::ClearHolder,
            "See through the holder and shank in shaded views. Known cutting faces stay solid.",
        ),
        choice(
            CUTTING,
            CUTTING,
            v.tool == Tool::Cutting,
            "Show only known insert and flute faces. Unclassified tools have no faces in this view.",
        ),
        choice(HIDDEN, HIDDEN, v.tool == Tool::Hidden, "Hide the tool body. Its programmed point has a separate switch."),
        Item::sep(),
        switch(POINT, POINT, !v.hide_point, "Show the programmed point, axis and available cutting edge guides."),
        switch(
            FIXTURES,
            FIXTURES,
            !v.hide_fixtures,
            "Include visible workholding in the view. This does not change how contact is checked.",
        ),
    ];
    // An NC program may have no confident design registration. Let the
    // existing setup and deviation controls own that visibility decision.
    if state.nc.play.is_none() {
        rows.push(switch(
            MODEL,
            MODEL,
            !v.hide_model,
            "Include visible design bodies. Turn off to see the cut stock alone with its fixtures.",
        ));
    }
    if spindle(state) {
        rows.insert(
            4,
            Item {
                tip: Some("Look along the spindle from the free end and keep the outside diameter in view.".into()),
                ..Item::action(FRAME_STOCK, FRAME_STOCK, "")
            },
        );
        rows.insert(
            5,
            switch(
                SECTION,
                SECTION,
                v.section,
                "Cut a view through the current stock. Uses CPU stock playback and may recalculate once.",
            ),
        );
    }
    Item::submenu("simulation-visibility", MENU, "", rows)
}

pub(super) fn options(state: &State) -> Item {
    let v = &state.inspect;
    let shown = if state.nc.play.as_ref().is_some_and(|p| !p.scene.visible) { Paths::Hidden } else { v.paths };
    let mut rows = vec![Item::heading("Toolpaths")];
    rows.push(choice(
        NORMAL_PATH,
        NORMAL_PATH,
        shown == Paths::Normal,
        "Show the usual operation paths, or all paths for an NC program.",
    ));
    rows.push(choice(
        CURRENT_PATH,
        CURRENT_PATH,
        shown == Paths::Current,
        "Show the active operation while its path is visible.",
    ));
    if spindle(state) {
        rows.push(choice(
            MOVE_PATH,
            MOVE_PATH,
            shown == Paths::Move,
            "Isolate one programmed move in 3D. Shows feed or rapid, without path warning marks. Review Issues separately.",
        ));
    }
    rows.push(choice(
        HIDE_PATH,
        HIDE_PATH,
        shown == Paths::Hidden,
        "Hide toolpath lines and arrows. The active NC block still has its cursor.",
    ));
    if spindle(state) {
        rows.push(switch(
            MAP,
            MAP,
            v.map.open,
            "Plot this tool section. Click a move start to pause there. Independent of 3D path visibility.",
        ));
    }
    rows.push(Item::sep());
    rows.push(switch(REVERSE, REVERSE, v.reverse, "Run toward the beginning. Move and operation jumps keep their direction."));
    rows.push(switch(REPEAT, REPEAT, v.repeat, "Wrap at the end of the program in either direction."));
    rows.push(Item {
        tip: Some("Restore the initial playback displays and path filters. Close the section and play forward once.".into()),
        ..Item::action(RESET, RESET, "")
    });
    Item::submenu("simulation-options", OPTIONS, "", rows)
}

pub(crate) fn pick(state: &mut State, id: &str) -> Option<bool> {
    if id == MOVE_PATH && !spindle(state) {
        return None;
    }
    if id == FRAME_STOCK && spindle(state) {
        if !crate::view_frame::frame_stock(state) {
            state.say_once("No finite stock available to frame");
        }
        return Some(true);
    }
    let section_allowed = id == SECTION && spindle(state);
    let map_allowed = id == MAP && spindle(state);
    // The NC window exposes the same switches. An explicit choice
    // here must take effect even if the NC program started with paths off.
    if let Some(play) = &mut state.nc.play {
        match id {
            NORMAL_PATH | CURRENT_PATH | MOVE_PATH => play.scene.visible = true,
            HIDE_PATH => play.scene.visible = false,
            RESET => play.scene.visible = !play.turning,
            _ => {}
        }
        if matches!(id, COMPLETE | CLEAR_HOLDER | CUTTING | RESET)
            && let Some(on) = &mut play.scene.insert_bodies
        {
            *on = true;
        }
    }
    let v = &mut state.inspect;
    match id {
        COMPLETE => v.tool = Tool::Complete,
        CLEAR_HOLDER => v.tool = Tool::ClearHolder,
        CUTTING => v.tool = Tool::Cutting,
        HIDDEN => v.tool = Tool::Hidden,
        POINT => v.hide_point = !v.hide_point,
        NORMAL_PATH => v.paths = Paths::Normal,
        CURRENT_PATH => v.paths = Paths::Current,
        MOVE_PATH => v.paths = Paths::Move,
        HIDE_PATH => v.paths = Paths::Hidden,
        REVERSE => v.reverse = !v.reverse,
        REPEAT => v.repeat = !v.repeat,
        MODEL if state.nc.play.is_none() => v.hide_model = !v.hide_model,
        FIXTURES => v.hide_fixtures = !v.hide_fixtures,
        SECTION | MAP if section_allowed || map_allowed => {
            v.map.open = map_allowed && !v.map.open;
            v.section = section_allowed && !v.section;
            v.map.cache = Default::default();
            v.slice = Default::default();
            v.outline = Default::default();
            v.fit = Default::default();
            return Some(true);
        }
        RESET => {
            let clock = std::mem::take(&mut v.clock);
            *v = crate::play_inspect::View { clock, ..Default::default() };
            return Some(true);
        }
        _ => return None,
    }
    Some(false)
}

pub(super) fn draw(ui: &egui::Ui, state: &mut State, pane: egui::Rect) {
    if state.inspect.map.open && spindle(state) {
        motion::draw(ui, state, pane);
    } else if state.inspect.section && spindle(state) {
        panel::draw(ui, state, pane);
    }
}
