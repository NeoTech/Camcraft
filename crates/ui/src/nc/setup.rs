//! The read-only NC setup and temporary tool map (#2221).
//! Provenance: CamCraft's tool_numbers, .camtools and #2218 map contracts.
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use super::Stamp;
use crate::egui_app::layout::SearchItem;
use crate::state::State;
use camcraft_app::nc_sim::{
    self, NcSimOptions, NcToolMap,
    playback::{self, Inputs, ParsedProgram},
};
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::{fixture, machine, model, posting, setup, setup_align, tool_library, tool_numbers, tools};

pub(crate) struct Choice {
    pub label: String,
    name: String,
    row: Option<LibraryTool>,
}

pub(crate) struct Station {
    pub number: u32,
    pub label: String,
    pub active: Option<usize>,
}

pub(crate) struct Setup {
    pub path: PathBuf,
    pub text: String,
    pub stamp: Stamp,
    pub facts: Vec<(&'static str, String)>,
    pub has_stock: bool,
    pub inputs: Inputs,
    pub confirmed: bool,
    pub choices: Vec<Choice>,
    pub selected: BTreeMap<u32, usize>,
    // Never fall back to a document T after the operator's assigned
    // cutter disappeared with a replaced library.
    reassign: BTreeSet<u32>,
    pub mapped: NcToolMap,
    pub stations: Vec<Station>,
    pub menu: Vec<SearchItem>,
    pub controls: Vec<(&'static str, &'static str)>,
    pub control_names: Vec<&'static str>,
    pub problem: Option<String>,
    pub program: Option<Arc<ParsedProgram>>,
    pub opts: NcSimOptions,
    parsed: Option<Inputs>,
    library: std::ops::Range<usize>,
    #[cfg(test)]
    pub reads: (usize, usize),
}

impl Setup {
    pub(super) fn new(state: &State, path: PathBuf, text: String) -> Self {
        let world = &state.world;
        let stamp = Stamp::of(state);
        let active = stamp.setup.as_deref();
        let stock = setup::stock_entity(world, active);
        let shape = stock.and_then(|e| model::stock_def_of(world, &e));
        let stock_text = match shape {
            Some(camcraft_app::stock::StockShape::Cylinder { diameter, height }) => {
                format!("Ø{diameter} × {height} mm")
            }
            Some(camcraft_app::stock::StockShape::Box { dx, dy, dz }) => {
                format!("{dx} × {dy} × {dz} mm")
            }
            _ if stock.is_some() => setup::stock_entity_name(world, active),
            _ => "No stock".into(),
        };
        let (_, [x, y, z]) = posting::wcs_context(world, active);
        let offset = setup::wcs_name(world, active);
        let fixtures = fixture::list(world, active);
        let machine = machine::of_setup(world, active).1.map_or_else(|| "Not mounted".into(), |m| m.model);
        let target =
            if setup_align::parts_facets_in(world, active).is_empty() { "No target · unjudged" } else { "Setup model" };
        let facts = vec![
            ("Setup", active.unwrap_or("Active setup").to_owned()),
            ("Machine", machine),
            ("Stock", stock_text),
            ("Target", target.into()),
            ("Fixtures", if fixtures.is_empty() { "None".into() } else { fixtures.join(", ") }),
            ("Work offset", format!("{offset} · {x:.3}, {y:.3}, {z:.3} mm")),
        ];
        let mut choices: Vec<_> = tool_numbers::numbers(world)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, _)| Choice { label: format!("Document · {name}"), name, row: None })
            .collect();
        let library = choices.len()..choices.len();
        choices.extend(tools::catalog().into_iter().map(|(name, tool)| Choice {
            label: format!("Catalog · {name}"),
            name: name.into(),
            row: Some(LibraryTool::bare(name, tool)),
        }));
        let dialect = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("i")) {
            "klartext"
        } else {
            playback::suggested(world).unwrap_or_default()
        };
        let controls: Vec<_> = playback::controls().collect();
        let control_names = controls.iter().map(|(_, label)| *label).collect();
        let menu = choices.iter().map(|c| SearchItem::new(c.label.as_str(), false)).collect();
        let mut this = Self {
            path,
            text,
            facts,
            has_stock: stock.is_some(),
            inputs: Inputs { dialect: dialect.into(), initial_mm: Some([0.0; 3]), ..Default::default() },
            confirmed: false,
            selected: BTreeMap::new(),
            reassign: BTreeSet::new(),
            library,
            choices,
            controls,
            control_names,
            menu,
            mapped: NcToolMap::default(),
            stations: Vec::new(),
            problem: None,
            program: None,
            parsed: None,
            #[cfg(test)]
            reads: (0, 0),
            opts: NcSimOptions { setup: stamp.setup.clone(), ..Default::default() },
            stamp,
        };
        this.refresh(state);
        this
    }

    /// Parser inputs and the source are fixed between changes. Neither
    /// the reader nor tool/fixture resolution runs on a still frame.
    pub fn refresh(&mut self, state: &State) {
        if self.parsed.as_ref() == Some(&self.inputs) {
            return;
        }
        if self.parsed.as_ref().is_some_and(|last| last.dialect != self.inputs.dialect) {
            self.opts.bore_edges.clear();
        }
        self.parsed = Some(self.inputs.clone());
        #[cfg(test)]
        {
            self.reads.0 += 1;
        }
        self.confirmed = false;
        self.program = None;
        self.stations.clear();
        self.mapped = NcToolMap::default();
        if self.inputs.dialect.is_empty() {
            self.problem = Some("Choose the control that reads this file".into());
            return;
        }
        match playback::parse(&state.world, &self.text, &self.inputs) {
            Ok(program) => {
                self.program = Some(Arc::new(program));
                self.remap(state);
            }
            Err(why) => self.problem = Some(why),
        }
    }

    pub fn remap(&mut self, state: &State) {
        let Some(program) = &self.program else { return };
        #[cfg(test)]
        {
            self.reads.1 += 1;
        }
        self.opts.library.clear();
        self.opts.tool_map.clear();
        self.reassign.retain(|n| !self.selected.contains_key(n));
        // The resolver checks library names before document names. Give
        // only the selected library rows distinct, private names, so two
        // sources can both offer e.g. "Shop mill" without exchanging tools.
        for (&number, &choice) in &self.selected {
            let Some(entry) = self.choices.get(choice) else {
                continue;
            };
            let mut name = entry.name.clone();
            if let Some(mut row) = entry.row.clone() {
                name = format!("T{number} · {}", entry.label);
                while self.choices.iter().any(|c| c.row.is_none() && c.name == name) {
                    name.push('·');
                }
                row.name.clone_from(&name);
                row.number = None;
                self.opts.library.push(row);
            }
            self.opts.tool_map.push((number, name));
        }
        match nc_sim::unmapped_tools(&state.world, program, &self.opts) {
            Ok(map) => {
                let numbers = map.tools.iter().map(|t| t.number).chain(map.unmapped.iter().copied());
                self.stations = numbers
                    .map(|number| {
                        let active = self.selected.get(&number).copied().or_else(|| {
                            if self.reassign.contains(&number) {
                                return None;
                            }
                            let tool = map.get(number)?;
                            self.choices.iter().position(|c| c.row.is_none() && c.name == tool.name)
                        });
                        Station { number, label: format!("T{number}"), active }
                    })
                    .collect();
                self.stations.sort_by_key(|s| s.number);
                self.problem = if self.stations.is_empty() {
                    Some("No moves with a tool".into())
                } else {
                    self.stations
                        .iter()
                        .find(|s| self.reassign.contains(&s.number))
                        .map(|s| format!("Assign {} again. Its library was replaced.", s.label))
                };
                self.mapped = map;
            }
            Err(why) => self.problem = Some(why.to_string()),
        }
    }

    pub fn edge_problem(&self) -> Option<String> {
        self.opts.bore_edges.iter().find_map(|(&n, edge)| {
            let Some(t) = self.mapped.get(n) else {
                return Some(format!("Assign T{n} before setting its edge."));
            };
            edge.profile(&t.tool).err().map(|why| format!("T{n} · {why}"))
        })
    }

    pub fn ready(&self) -> bool {
        self.confirmed
            && self.has_stock
            && self.problem.is_none()
            && self.edge_problem().is_none()
            && self.program.is_some()
            && !self.stations.is_empty()
            && self.mapped.unmapped.is_empty()
    }
}

pub(crate) fn load_library(state: &mut State, text: &str) -> Result<(), String> {
    let rows = tool_library::parse_tool_library(text)?;
    let mut setup = state.nc.setup.take().ok_or("open an NC program before loading tools")?;
    let old = setup.library.clone();
    let new = old.start..old.start + rows.len();
    // Keep catalog bindings on the same tool if the library changes size.
    // A stale assignment to the replaced library must be confirmed again.
    setup.selected.retain(|n, i| {
        if old.contains(i) {
            setup.opts.bore_edges.remove(n);
            setup.reassign.insert(*n);
            return false;
        }
        if *i >= old.end {
            *i = *i - old.end + new.end;
        }
        true
    });
    setup.library = new;
    setup.choices.splice(
        old,
        rows.into_iter()
            .map(|row| Choice { label: format!("Library · {}", row.name), name: row.name.clone(), row: Some(row) }),
    );
    setup.menu = setup.choices.iter().map(|c| SearchItem::new(c.label.as_str(), false)).collect();
    setup.remap(state);
    state.nc.setup = Some(setup);
    Ok(())
}
