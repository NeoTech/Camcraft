//! #6878: the spindle hold rides the `ChangeTool` edit command. A tool
//! edit that states a speed above the mounted machine's spindle maximum
//! lands at that maximum, and the note says so - so the GUI and the MCP
//! `edit_tool` store the same speed for the same input on the same
//! machine, and a held speed is never silent. #7569: the cap runs before
//! the command is judged, so the gates, the rows in force and the digest
//! all read the speed that lands; and an edit that pushes an operation's
//! chip load over the material's stated upper limit is refused by name.
//! The feed goes down with a held speed, as for a tool that is added (#6537): its
//! operations follow the tool, and the old feed at a lower speed is more for each
//! tooth than anybody stated. A speed and a feed that the machine runs land as they are
//! stated; where the user gives the speed alone, his door is
//! [`ChangeTool::speed_alone`].
//! Provenance: our own rule; a machine states its spindle maximum in its
//! machine file, and the chip-load limits are the cutting table's - the
//! same table our own suggestion reads (machine-tool handbooks).

use flecs_ecs::prelude::World;

use super::clamp::{held_feed, whole_down};
use super::{ChangeTool, CommandError};
use crate::operation::numbers;
use crate::model;
use crate::schema::ToolDef;
use crate::tools::Tool;
use crate::units::{self, Unit};

impl ChangeTool {
    /// #6878: hold the stated speed to the mounted machine's spindle
    /// maximum. `ChangeTool::new` calls this before it judges, so every
    /// user edit path stores the held speed, and the whole command - its
    /// gates, its rows and its digest - reads the speed that lands. The
    /// speed stays as stated when no machine or maximum is mounted, the
    /// value is inside the maximum, or the maximum holds no usable
    /// speed; the machine check still holds such a post. Returns the tool
    /// as it lands and, when the cap fired, the hold's note.
    ///
    /// #8143: an operation runs the row of its setup's material, so each
    /// row in force - on the active setup, and on the setup of every
    /// operation of this tool - is held to that setup's machine too. A row
    /// that is in force nowhere stays as stated.
    ///
    /// #7569: before the cap lands, every operation whose speed the hold
    /// moves is checked: a chip load over the material's stated upper
    /// limit refuses the edit, and the tool stays as it was - the post
    /// stays refused by the machine check.
    pub(super) fn cap(world: &World, name: &str, next: Tool) -> Result<(Tool, Option<String>), CommandError> {
        let mut notes = Vec::new();
        let u = units::of(world);
        let prev = crate::model::find_by_name(world, name).and_then(|e| crate::model::tool_of(world, &e));
        // A lathe tool feeds for each turn, a tap at its pitch.
        let turns = crate::operation::chip_limit::of_a_lathe(next.kind);
        let taps = next.kind == crate::tools::ToolKind::Tap;
        // What the edit states: the stored `Unknown` row follows the running numbers first
        // (#2015, the judge's own step), so a row that is held counts from the numbers of
        // this edit, and does not read as an edit of the table.
        let mut stated = next.clone();
        if let Some(prev) = &prev {
            crate::cutting_rows::follow_running(prev, &mut stated, crate::cutting::material_of(world));
        }
        let mut held = stated.clone();
        let mut hold = |pair: (f64, f64), (rpm, feed): (&mut f64, &mut f64), machine: Option<&crate::machine::Machine>, what: &str, was: Option<(f64, f64)>| -> Result<(), CommandError> {
            let Some(top) = held_speed(machine, *rpm) else { return Ok(()) };
            let slower = if turns { pair.1 } else { feed_at(name, was, pair, top, u, taps)? };
            notes.push(format!("spindle speed {:.0} rpm {what}held to the machine's maximum {top:.0}{}", pair.0, feed_words(was.map_or(pair.1, |was| was.1), slower, u)));
            (*rpm, *feed) = (top, slower);
            Ok(())
        };
        let running = (stated.rpm, stated.feed);
        let ran = prev.as_ref().map(|t| (t.rpm, t.feed));
        hold(running, (&mut held.rpm, &mut held.feed), crate::machine::of(world).1.as_ref(), "", ran)?;
        for setup in setups_of(world, name) {
            let machine = crate::machine::of_setup(world, setup.as_deref()).1;
            let material = crate::stock_material::in_force(world, setup.as_deref());
            let key = crate::cutting_rows::row_in(&stated, material).and_then(|r| r.material);
            let Some(i) = stated.cutting.iter().position(|r| r.material == key && !r.is_recipe()) else {
                // A derived `Unknown` row is not stored: the tool's own numbers run.
                hold(running, (&mut held.rpm, &mut held.feed), machine.as_ref(), "", ran)?;
                continue;
            };
            // In one step from what the edit states, not from the hold of another setup.
            let row = &mut held.cutting[i];
            let was = prev.as_ref().and_then(|t| crate::cutting_rows::row_in(t, key)).filter(|r| r.material == key).map(|r| (r.rpm, r.feed));
            let what = format!("of the {} row ", camcraft_tools::cutting_rows::material_label(key));
            hold((stated.cutting[i].rpm, stated.cutting[i].feed), (&mut row.rpm, &mut row.feed), machine.as_ref(), &what, was)?;
        }
        if notes.is_empty() {
            return Ok((next, None));
        }
        if let Some(why) = Self::chip_load_refusal(world, name, prev.as_ref(), &next, &held) {
            return Err(why);
        }
        Ok((held, Some(notes.join("; "))))
    }

    /// The edit `next`, in which the user gave a speed and no feed: the feed of the tool goes
    /// with its speed, up and down (`rows`: that of a row too), then the machine holds both,
    /// and a feed is rounded down one time.
    pub fn speed_alone(world: &World, name: &str, next: Tool, rows: bool) -> Result<Self, CommandError> {
        let Some(prev) = crate::tool_change::tool_named(world, name) else { return Err(CommandError::NotFound(name.to_owned())) };
        let exact = crate::cutting_rows::speed_alone(&prev, next, rows).map_err(|why| CommandError::Invalid(format!("tool '{name}': {why}")))?;
        let (mut held, hold) = Self::cap(world, name, exact)?;
        for row in held.cutting.iter_mut().filter(|r| !prev.cutting.contains(r)) {
            row.feed = whole_down(row.feed);
        }
        if held.rpm != prev.rpm {
            held.feed = whole_down(held.feed);
        }
        let mut cmd = Self::judged(world, name, held, true)?;
        cmd.hold = hold;
        Ok(cmd)
    }

    /// #7569: the first operation whose chip load at the held speed passes
    /// the material's stated upper limit - the fz10 window maximum times
    /// the diameter's chip scale, the table's own reading. An operation
    /// with its own spindle speed states its own pair and is skipped, and
    /// so is one whose row the hold did not move (#8143). A
    /// speed the table cannot judge (no stated material, tool material or
    /// flutes, or no readable feed) is skipped: the refusal is for the
    /// pair the edit lands, not for data the tool does not state.
    fn chip_load_refusal(world: &World, name: &str, prev: Option<&Tool>, tool: &Tool, held: &Tool) -> Option<CommandError> {
        let tool_material = tool.tool_material?;
        let flutes = tool.flutes?;
        if flutes == 0 {
            return None;
        }
        let named = crate::model::named_entities(world);
        for (op_name, e) in &named {
            let Some(op) = crate::model::operation_of(world, e) else { continue };
            if op.tool != name || op.spindle_rpm.is_some() {
                continue;
            }
            // #8143: each operation is judged at the speed of its own row, on the material in force on its setup.
            let top = crate::cutting_rows::rpm_in(world, op.setup.as_deref(), held);
            if top >= crate::cutting_rows::rpm_in(world, op.setup.as_deref(), tool) {
                continue;
            }
            let Some(material) = crate::stock_material::in_force(world, op.setup.as_deref()) else { continue };
            // #3068's reading: a V-bit on a router material cuts near its tip.
            let d = if material.router() && tool.kind == crate::tools::ToolKind::Taper {
                0.5 * tool.diameter
            } else {
                tool.diameter
            };
            if !(d.is_finite() && d > 0.0) {
                continue;
            }
            let upper = material.window(tool_material).fz10.1 * material.chip_scale(d);
            // The feed that lands goes with the held tool, typed or not.
            let of = |tool| numbers::Cut::of(world, op.setup.as_deref(), name, tool);
            let stands = prev.unwrap_or(tool);
            let Some(feed) = crate::cutting::feed_of(&numbers::follow(&op, &op, &of(stands), &of(held), true, &[]).params) else { continue };
            if !(feed.is_finite() && feed > 0.0) {
                continue;
            }
            let fz = feed / (top * f64::from(flutes));
            if fz > upper + 1e-9 {
                return Some(CommandError::Invalid(format!(
                    "tool '{name}': {op_name} runs {feed:.0} at the held {top:.0} rpm. \
                     The chip load is {fz:.4} mm/tooth, over the material's stated {upper:.4}. \
                     State a lower speed, or lower the feed."
                )));
            }
        }
        None
    }

    // #221: the number is the tool table's, not the geometry's - a
    // ChangeTool (either way) keeps whatever number the tool has now.
    pub(super) fn put(&self, world: &World, tool: &Tool) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            let number = model::tool_number_of(world, &entity);
            entity.entity_view(world).set(ToolDef { tool: tool.clone(), number });
        }
    }

    /// #7569: the final edit lands on the tool as it is. The execution arms
    /// compare before the history entry: a held edit that changes nothing
    /// shows its note without an undo step and clears no redo.
    #[must_use]
    pub fn unchanged(&self) -> bool {
        self.prev == self.next
    }

    /// #6878: the hold line of this edit, for the status line and the MCP
    /// reply, when the speed was held.
    #[must_use]
    pub fn hold_note(&self) -> Option<String> {
        self.hold.clone()
    }
}

/// The speed that `rpm` is held to: the whole speed at or under the stated
/// maximum of `machine`. `None` where there is nothing to hold: no machine or
/// maximum, a speed inside it, or a maximum below 1 rpm (no usable speed).
fn held_speed(machine: Option<&crate::machine::Machine>, rpm: f64) -> Option<f64> {
    let hi = machine?.spindle_max.filter(|hi| hi.is_finite() && *hi > 0.0)?;
    (rpm.is_finite() && rpm > hi).then(|| hi.floor()).filter(|top| *top > 0.0)
}

/// The feed of a pair (rpm, mm/min) that an edit states, at the lower speed `top`: its
/// feed per tooth stays. A feed that the edit does not change from `was`, the pair of before,
/// stands, and never at more for each tooth than the tool had. None is made up: a program
/// states no feed under 1 mm/min.
fn feed_at(name: &str, was: Option<(f64, f64)>, stated: (f64, f64), top: f64, u: Unit, taps: bool) -> Result<f64, CommandError> {
    let feed = match was.filter(|was| was.0 > 0.0 && was.1 == stated.1) {
        Some(was) => was.1.min(held_feed(was, top)),
        None => held_feed(stated, top),
    };
    if stated.1 > 0.0 && feed < 1.0 && !taps {
        let (f, unit) = (|v: f64| units::len(v, u, 2), u.feed_suffix());
        return Err(CommandError::Invalid(format!(
            "tool '{name}': a feed of {} {unit} at {:.0} rpm is {} {unit} at the machine's {top:.0} rpm, and a program states no feed under 1 mm/min. State a higher feed.",
            units::feed(stated.1, u),
            stated.0,
            f(feed),
        )));
    }
    Ok(feed)
}

/// "; feed 1800 -> 642 mm/min (chip load kept)", or nothing where it does not go down.
fn feed_words(was: f64, now: f64, u: Unit) -> String {
    if now >= was {
        return String::new();
    }
    let shown = |f: f64| if u == Unit::Inches { units::feed(f, u) } else { format!("{f:.0}") };
    format!("; feed {} -> {} {} (chip load kept)", shown(was), shown(now), u.feed_suffix())
}

/// The setups whose rows an edit of the tool `name` can post on: the active
/// one, and the setup of each operation that names the tool.
fn setups_of(world: &World, name: &str) -> Vec<Option<String>> {
    let mut out = vec![crate::setup::active(world)];
    for (_, e) in crate::model::named_entities(world) {
        if let Some(op) = crate::model::operation_of(world, &e)
            && op.tool == name
            && !out.contains(&op.setup)
        {
            out.push(op.setup);
        }
    }
    out
}
