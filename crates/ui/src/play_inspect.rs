//! Transient playback visibility and longitudinal stock inspection.
//! Provenance: CamCraft's tool classes, stock publications and native setups.
//! There is no path from these display choices back to the simulation.

use crate::state::State;
use crate::{
    turn_section::{self, Meridian, Section},
    turn_setup,
};
use camcraft_app::{machine, stock_view::FieldView};
use std::sync::{Arc, Weak};
pub(crate) mod active;
pub(crate) mod map;

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Paths {
    #[default]
    Normal,
    Current,
    Move,
    Hidden,
}

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Tool {
    #[default]
    Complete,
    ClearHolder,
    Cutting,
    Hidden,
}

#[derive(Default)]
pub(crate) struct View {
    pub(crate) active: active::Cache,
    pub(crate) map: map::Options,
    pub(crate) paths: Paths,
    pub(crate) reverse: bool,
    pub(crate) repeat: bool,
    pub(crate) tool: Tool,
    pub(crate) hide_point: bool,
    pub(crate) hide_fixtures: bool,
    pub(crate) hide_model: bool,
    pub(crate) section: bool,
    pub(crate) plane: Option<Meridian>,
    pub(crate) fit: turn_setup::Cache,
    pub(crate) slice: Samples,
    pub(crate) outline: turn_section::outline::Cache,
    pub(crate) clock: Clock,
}

/// Show the actual field while the worker catches up. A position overlay
/// must never imply the stock is at the requested time when it is behind.
#[derive(Default)]
pub(crate) struct Clock {
    target: Option<(u64, usize, u64)>,
    shown: Option<(usize, u64)>,
}

impl Clock {
    pub(crate) fn request(&mut self, t: f64, k: usize, f: f64) {
        self.target = Some((t.to_bits(), k, f.to_bits()));
    }

    pub(crate) fn published(&mut self, k: usize, f: f64) {
        self.shown = Some((k, f.to_bits()));
    }

    pub(crate) fn current(&self, t: f64) -> bool {
        self.target.is_some_and(|(at, k, f)| at == t.to_bits() && self.shown == Some((k, f)))
    }
}

pub(crate) fn spindle(state: &State) -> bool {
    state.sim.is_some()
        && state.nc.play.as_ref().map_or_else(
            || matches!(machine::kind_of(&state.world), machine::Kind::Lathe | machine::Kind::MillTurn),
            |p| p.turning,
        )
}

impl View {
    pub(crate) fn hidden(&self, world: &flecs_ecs::prelude::World, name: &str) -> bool {
        use camcraft_app::model;
        (self.hide_model || self.hide_fixtures)
            && model::find_by_name(world, name).is_some_and(|e| {
                if model::is_fixture(world, &e) {
                    self.hide_fixtures
                } else {
                    self.hide_model && model::is_model(world, &e) && !model::is_stock(world, &e)
                }
            })
    }
}

#[derive(Default)]
pub(crate) struct Samples {
    last: Option<Sample>,
    #[cfg(test)]
    pub(crate) builds: usize,
}

struct Sample {
    input: Weak<FieldView>,
    plane: Meridian,
    center: Option<[f64; 2]>,
    output: Option<Arc<Section>>,
}

impl Samples {
    pub(crate) fn get(
        &mut self,
        field: &Arc<FieldView>,
        center: impl Into<Option<[f64; 2]>>,
        plane: Meridian,
    ) -> Option<Arc<Section>> {
        let center = center.into();
        let input = Arc::downgrade(field);
        if let Some(prev) = &self.last
            && prev.input.ptr_eq(&input)
            && prev.center == center
            && prev.plane == plane
        {
            return prev.output.clone();
        }
        #[cfg(test)]
        {
            self.builds += 1;
        }
        let output = turn_section::sample(field, center, plane).map(Arc::new);
        self.last = Some(Sample { input, center, plane, output: output.clone() });
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_point_on_a_field_before_publish_or_after_seek() {
        let mut clock = Clock::default();
        assert!(!clock.current(0.));
        clock.request(4., 5, 0.1);
        assert!(!clock.current(4.));
        clock.published(5, 0.09);
        assert!(!clock.current(4.));
        clock.published(5, 0.1);
        assert!(clock.current(4.));
        assert!(!clock.current(4.2));
        clock.request(0., 0, 0.);
        assert!(!clock.current(0.));
        clock.published(0, 0.);
        assert!(clock.current(0.));
    }
}
