//! The setup page of the window (#2587): the program, the machine, the
//! stock, the tools and the offsets, typed by hand or taken from a CamCraft
//! project.
//! Provenance: our own layout over egui's grid and text fields.

use camcraft_gcode::DReading;
use egui::{ComboBox, Grid, RichText, ScrollArea, TextEdit, Ui};

use super::shell::{Pick, Picker};
use super::{ink, weak};
use crate::check::inputs::DIALECTS;
use crate::check::report::Kind;
use crate::setup::{ProjectRead, Rotary, Setup, ToolRow, XYZ};

/// The width of a field for one length.
const NUMBER: f32 = 72.0;
/// The least width of a column that holds words.
const WORD: f32 = 36.0;

type Project = Option<(String, String, ProjectRead)>;

pub(super) fn show(ui: &mut Ui, setup: &mut Setup, problems: &[String], project: &mut Project, picker: &mut Picker) {
    if !problems.is_empty() {
        // The title and up to six lines; more scroll.
        let row = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
        let height = row * (problems.len().min(6) as f32 + 1.0) + 12.0;
        egui::Panel::bottom("sim-problems").exact_size(height).show(ui, |ui| {
            let colour = ink(ui.visuals(), Kind::Fail);
            ui.label(RichText::new("The check did not start").strong().color(colour));
            ScrollArea::vertical().id_salt("sim-problems").auto_shrink([false, false]).show(ui, |ui| {
                for p in problems {
                    ui.label(p);
                }
            });
        });
    }
    egui::CentralPanel::default().show(ui, |ui| {
        ScrollArea::both().id_salt("sim-setup").auto_shrink([false, false]).show(ui, |ui| {
            hint(ui, "All lengths are in mm, also for a program in inches.");
            title(ui, "Program");
            file(ui, "G-code file", &mut setup.program, Pick::Program, picker);
            title(ui, "Machine");
            machine(ui, setup, picker);
            title(ui, "Stock, tools and fixtures");
            ui.horizontal(|ui| {
                ui.radio_value(&mut setup.from_project, false, "Set up here");
                ui.radio_value(&mut setup.from_project, true, "From a CamCraft project");
            });
            if setup.from_project {
                from_project(ui, setup, project, picker);
            } else {
                stock(ui, setup);
                tools(ui, setup);
                fixtures(ui, setup);
            }
            title(ui, "Work offsets");
            offsets(ui, setup);
            title(ui, "More");
            more(ui, setup);
            ui.add_space(12.0);
        });
    });
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.heading(text);
}

fn hint(ui: &mut Ui, text: &str) {
    ui.colored_label(weak(ui.visuals()), text);
}

/// A field for one length, named for a screen reader by `name`.
fn number(ui: &mut Ui, name: &str, value: &mut String) {
    let response = ui.add(TextEdit::singleline(value).desired_width(NUMBER).min_size(egui::vec2(NUMBER, 0.0)));
    let text = value.clone();
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(true, "", text.as_str(), "");
        info.label = Some(name.to_owned());
        info
    });
}

fn file(ui: &mut Ui, name: &str, value: &mut String, pick: Pick, picker: &mut Picker) {
    ui.horizontal(|ui| {
        let label = ui.label(name);
        ui.add(TextEdit::singleline(value).desired_width(460.0)).labelled_by(label.id);
        if ui.button("Choose...").clicked()
            && let Some(path) = picker(pick)
        {
            *value = path.to_string_lossy().into_owned();
        }
    });
}

fn machine(ui: &mut Ui, setup: &mut Setup, picker: &mut Picker) {
    ui.horizontal(|ui| {
        ui.label("Control");
        let shown = if setup.dialect.is_empty() { "from the post" } else { setup.dialect.as_str() }.to_owned();
        ComboBox::from_id_salt("sim-dialect").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut setup.dialect, String::new(), "from the post");
            for name in DIALECTS {
                ui.selectable_value(&mut setup.dialect, (*name).to_owned(), *name);
            }
        });
    });
    file(ui, "Machine file", &mut setup.machine, Pick::Machine, picker);
    hint(ui, "Without a machine file, the travel and the machine model are not judged.");
    file(ui, "Post", &mut setup.post, Pick::Post, picker);
    hint(ui, "For a program from other software, leave the post empty and choose the control.");
}

fn from_project(ui: &mut Ui, setup: &mut Setup, project: &mut Project, picker: &mut Picker) {
    file(ui, "Project", &mut setup.project, Pick::Project, picker);
    ui.horizontal(|ui| {
        let label = ui.label("Setup name");
        ui.add(TextEdit::singleline(&mut setup.project_setup).desired_width(160.0)).labelled_by(label.id);
        hint(ui, "needed when the project has several");
    });
    // What was read for another path or setup is not shown as this one's.
    if project.as_ref().is_some_and(|(path, name, _)| (path, name) != (&setup.project, &setup.project_setup)) {
        *project = None;
    }
    let reading = project.as_mut().is_some_and(|(_, _, read)| read.poll().is_none());
    ui.horizontal(|ui| {
        let ready = !reading && !setup.project.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new("Show what it gives")).clicked() {
            *project = Some((setup.project.clone(), setup.project_setup.clone(), setup.read_project()));
        }
        if reading {
            ui.spinner();
            ui.label("Reading the project");
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    });
    match project.as_mut().and_then(|(_, _, read)| read.poll()) {
        Some(Ok(lines)) => lines.iter().for_each(|l| {
            ui.label(l);
        }),
        Some(Err(why)) => {
            ui.colored_label(ink(ui.visuals(), Kind::Fail), why);
        }
        None => hint(ui, "The stock, the tools, the fixtures and the work offset come from the project, each time you press Check."),
    }
}

fn corners(ui: &mut Ui, id: impl egui::AsIdSalt, what: &str, values: &mut [String; 6]) {
    Grid::new(id).min_col_width(WORD).show(ui, |ui| {
        ui.label("");
        for axis in XYZ {
            ui.label(axis);
        }
        ui.end_row();
        let (from, to) = values.split_at_mut(3);
        for (word, row) in [("from", from), ("to", to)] {
            ui.label(word);
            for (axis, value) in XYZ.iter().zip(row) {
                number(ui, &format!("{what} {axis} {word}"), value);
            }
            ui.end_row();
        }
    });
}

fn stock(ui: &mut Ui, setup: &mut Setup) {
    ui.add_space(6.0);
    ui.strong("Stock");
    hint(ui, "The box of the stock, measured from the first work offset of the program.");
    corners(ui, "sim-stock", "Stock", &mut setup.stock);
}

fn fixtures(ui: &mut Ui, setup: &mut Setup) {
    ui.add_space(6.0);
    ui.strong("Fixtures");
    let mut gone = None;
    for (i, f) in setup.fixtures.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            corners(ui, ("sim-fixture", i), &format!("Fixture {}", i + 1), f);
            if ui.button("Remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        setup.fixtures.remove(i);
    }
    if ui.button("Add a fixture box").clicked() {
        setup.fixtures.push(Default::default());
    }
}

fn tools(ui: &mut Ui, setup: &mut Setup) {
    ui.add_space(6.0);
    ui.strong("Tools");
    let mut gone = None;
    if !setup.tools.is_empty() {
        Grid::new("sim-tools").striped(true).show(ui, |ui| {
            for head in ["T", "Diameter", "Ball", "Probe", "Flute length", "Shank dia.", "length", "Holder dia.", "length", "Cuts at centre", ""] {
                ui.label(head);
            }
            ui.end_row();
            for (i, tool) in setup.tools.iter_mut().enumerate() {
                if tool_row(ui, i, tool) {
                    gone = Some(i);
                }
                ui.end_row();
            }
        });
        hint(ui, "Only the T number and the diameter are needed. What is empty is named as not judged. A drill and a corner radius cannot be stated here.");
    }
    if let Some(i) = gone {
        setup.tools.remove(i);
    }
    ui.horizontal(|ui| {
        if ui.button("Add a tool").clicked() {
            setup.tools.push(ToolRow::default());
        }
        let told = egui::Id::unique("sim-tools-told");
        if ui.add_enabled(!setup.program.trim().is_empty(), egui::Button::new("Add the tools of the program")).clicked() {
            let says = match setup.add_program_tools() {
                Ok(new) if new.is_empty() => "The program names no other tool.".to_owned(),
                Ok(new) => format!("Added {}: state their sizes.", new.iter().map(|n| format!("T{n}")).collect::<Vec<_>>().join(", ")),
                Err(why) => why,
            };
            ui.data_mut(|d| d.insert_temp(told, says));
        }
        if let Some(says) = ui.data(|d| d.get_temp::<String>(told)) {
            hint(ui, &says);
        }
    });
}

/// One row of the tools; whether it is to be removed.
fn tool_row(ui: &mut Ui, i: usize, tool: &mut ToolRow) -> bool {
    let name = format!("Tool row {}", i + 1);
    ui.add(TextEdit::singleline(&mut tool.number).desired_width(36.0));
    number(ui, &format!("{name} diameter"), &mut tool.diameter);
    ui.checkbox(&mut tool.ball, "");
    ui.checkbox(&mut tool.probe, "");
    number(ui, &format!("{name} flute length"), &mut tool.flute);
    for (what, band) in [("shank", &mut tool.shank), ("holder", &mut tool.holder)] {
        for (part, value) in ["diameter", "length"].iter().zip(band) {
            number(ui, &format!("{name} {what} {part}"), value);
        }
    }
    let words = |c: Option<bool>| match c {
        None => "not stated",
        Some(true) => "yes",
        Some(false) => "no",
    };
    ComboBox::from_id_salt(("sim-centre", i)).width(80.0).selected_text(words(tool.center_cut)).show_ui(ui, |ui| {
        for c in [None, Some(true), Some(false)] {
            ui.selectable_value(&mut tool.center_cut, c, words(c));
        }
    });
    ui.button("Remove").clicked()
}

fn offsets(ui: &mut Ui, setup: &mut Setup) {
    hint(ui, "The machine position of each offset the program uses. An empty one is not known: G28 and G53 moves in it, and the travel, are not judged.");
    Grid::new("sim-wcs").min_col_width(WORD).show(ui, |ui| {
        ui.label("");
        for axis in XYZ {
            ui.label(axis);
        }
        ui.end_row();
        for (i, at) in setup.wcs.iter_mut().enumerate() {
            let word = format!("G{}", 54 + i);
            ui.label(&word);
            for (axis, value) in XYZ.iter().zip(at) {
                number(ui, &format!("{word} {axis}"), value);
            }
            ui.end_row();
        }
    });
}

fn more(ui: &mut Ui, setup: &mut Setup) {
    ui.horizontal(|ui| {
        ui.label("Start position of the tool tip");
        for (axis, value) in XYZ.iter().zip(&mut setup.start) {
            ui.label(*axis);
            number(ui, &format!("Start {axis}"), value);
        }
        hint(ui, "in the first work offset; without it the first move is not judged");
    });
    if !setup.from_project {
        ui.horizontal(|ui| {
            ui.label("4th axis (A)");
            for (kind, word) in [(Rotary::None, "none"), (Rotary::Indexed, "indexed"), (Rotary::Continuous, "also turns while it cuts")] {
                ui.radio_value(&mut setup.rotary, kind, word);
            }
            ui.add_enabled(setup.rotary != Rotary::None, egui::Checkbox::new(&mut setup.reversed, "turns the other way"));
        });
    }
    ui.horizontal(|ui| {
        ui.label("Cutter compensation (G41, G42)");
        for (reading, word) in [(None, "not stated"), (Some(DReading::Radius), "D is the tool radius"), (Some(DReading::Wear), "D is wear")] {
            ui.radio_value(&mut setup.comp, reading, word);
        }
    });
    ui.horizontal(|ui| {
        let label = ui.label("M codes that move nothing");
        ui.add(TextEdit::singleline(&mut setup.passive_m).desired_width(160.0)).labelled_by(label.id);
        hint(ui, "such as 10,11");
    });
    ui.horizontal(|ui| {
        ui.label("Stock grid cell");
        number(ui, "Stock grid cell", &mut setup.cell);
        hint(ui, "empty: from the smallest tool");
    });
}
