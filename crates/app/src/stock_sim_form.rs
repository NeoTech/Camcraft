//! A form mill in the stock simulation's plan (#3371): the outline that
//! the column engine cuts, and the side of the truth its climbing moves
//! err to.
//!
//! - The gouge verdict reads the OUTER bound: it hides no cut.
//! - Stock that a later setup takes over reads the INNER bound
//!   ([`left_standing`]): it counts no standing stock as gone.
//! - A reader that credits or carries stock and knows no outline reads the
//!   plan's own atom, the cone inside the bit: less removal, the safe side
//!   for it. It is the wrong side for a gouge: each reader that judges one
//!   cuts the outline (the wall refinement too, `stock_sim_refine`).
//!
//! Provenance: our own design over `camcraft_sim::stock_sim::FormOutline`
//! (`docs/decisions/3371-column-form-mill.md`).

use std::sync::Arc;

use super::Planned;
use crate::stock_sim::FormOutline;
use crate::tools::{Tool, ToolKind};
use camcraft_tools::meridian::Bound;

#[derive(Clone, Debug)]
pub(crate) struct FormPlan {
    pub outline: Arc<FormOutline>,
    pub bound: Bound,
}

/// The outline of a form mill, for the verdict; `None` for every other
/// kind. A tool whose form is not sound is refused by name.
pub(crate) fn plan(tool: &Tool) -> Result<Option<FormPlan>, String> {
    if tool.kind != ToolKind::FormMill {
        return Ok(None);
    }
    let meridian = tool.meridian().map_err(|e| e.to_string())?;
    Ok(Some(FormPlan { outline: Arc::new(FormOutline::of(&meridian)?), bound: Bound::Outer }))
}

/// Read `planned` as stock that a later operation finds: the inner bound.
pub(crate) fn left_standing(planned: &mut [Planned]) {
    planned.iter_mut().filter_map(|p| p.form.as_mut()).for_each(|f| f.bound = Bound::Inner);
}

/// The program's plan as a later setup takes it over: without what a pattern
/// folder cuts at its other copies only (#9101), and in the inner bound.
pub(super) fn left_of(world: &flecs_ecs::prelude::World, mut planned: Vec<Planned>) -> Vec<Planned> {
    let off = crate::pattern_folder::off_their_place(world, None);
    planned.retain(|p| !off.contains(&p.name));
    left_standing(&mut planned);
    planned
}

impl Planned {
    /// The radius the cell of a column grid must resolve (`auto_cell`):
    /// the tool's, or the smallest that a form mill's outline shows.
    pub(crate) fn cell_radius(&self) -> f64 {
        self.form.as_ref().map_or(self.radius, |f| f.outline.feature())
    }
}

#[cfg(test)]
#[path = "stock_sim_form_tests.rs"]
pub(crate) mod tests;
