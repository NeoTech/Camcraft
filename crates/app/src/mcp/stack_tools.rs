//! The MCP tools of the two answers about fixtures: the gap between two of them (#8329), and
//! those of other setups that stand where a setup cuts (#10170). They run the same undoable
//! `ConfirmFixtureGap` and `ConfirmFixturesOff` as the Issues card.
//!
//! Provenance: our own tool surface over our own command.

use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, req_str};
use crate::commands::{ConfirmFixtureGap, ConfirmFixturesOff};
use crate::fixture_elsewhere;
use crate::script::{Env, fnum};

use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "confirm_fixture_gap",
    description: "Confirm that the gap under a fixture is right. Verify holds the post (gate kind fixture_stack) when a fixture under the part, or one that such a fixture stands on, is modelled over another fixture with a gap: on the machine it stands on the lower one, which is then higher than the checks read. Correct the heights when the model is wrong. Use this tool only when a person states that the gap is there on the machine. It stands for this setup and each lower fixture and distance that the finding names: another gap holds the post again. One undoable step; refused by name when the fixture has no gap that waits.",
    schema: s_confirm,
    run: confirm_fixture_gap,
}, Tool {
    name: "confirm_fixtures_off",
    description: "Answer the question of a setup about the fixtures of other setups. Verify holds the post (gate kind fixture_elsewhere) when a fixture of another setup stands in the stock of the setup, or nearer than its tools reach: no check of the setup reads that fixture. There is no proof that a near one is clear, so it always asks, for each machine, post and option, also when no cut meets it. A fixture that stands further out than the tools reach asks nothing, but for a setup with no stock and a program with a mirrored work offset, where each fixture of another setup asks. The finding names each one. off true: a person states that all of them are off the machine while the setup runs. off false: they are not, so a stored yes goes and the post stays held; move the fixture or the cut. There is no default, and an agent does not answer by itself. The yes covers exactly these fixtures, each with its shape and place, while the setup itself stands where it does. Another cut, feed, tool, order, stock or machine keeps it, and asks again only when it brings a fixture within reach that the yes does not cover. A fixture that cannot be read asks again after each change. One undoable step; refused by name when the setup has no question that waits.",
    schema: s_off,
    run: confirm_fixtures_off,
}];

fn s_confirm() -> Value {
    obj(json!({ "name": { "type": "string", "description": "The upper fixture, which the finding names first." } }), &["name"])
}

fn confirm_fixture_gap(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "name")?;
    let cmd = ConfirmFixtureGap::new(env.session.world(), name).map_err(cmd_err)?;
    let word = cmd.word().clone();
    let also: Vec<Value> = word.also.iter().map(|(over, gap)| json!({ "over": over, "gap": fnum(*gap) })).collect();
    env.session.execute(cmd);
    Ok(json!({ "fixture": name, "setup": word.setup, "over": word.over, "gap": word.gap.map(fnum), "also": also, "not_read": word.unread }))
}

fn s_off() -> Value {
    obj(
        json!({
            "setup": { "type": "string", "description": "The setup that cuts, which the finding names." },
            "off": { "type": "boolean", "description": "true: a person states that each fixture in the finding is off the machine while the setup runs. false: they are not." }
        }),
        &["setup", "off"],
    )
}

fn confirm_fixtures_off(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let setup = req_str(a, "setup")?;
    let off = a.get("off").and_then(Value::as_bool).ok_or("\"off\" is required: true or false")?;
    let world = env.session.world();
    if crate::setup::def_of(world, setup).is_none() {
        return Err(format!("no setup '{setup}'"));
    }
    let list = |f: &[fixture_elsewhere::Stands]| f.iter().map(|s| json!({ "fixture": s.fixture, "setup": s.setup })).collect::<Vec<_>>();
    let asked = fixture_elsewhere::questions(world).into_iter().find(|q| q.setup.as_deref() == Some(setup));
    if let Some(q) = asked.as_ref().filter(|q| q.answered == off) {
        // The answer is stored already, or there is no yes that a no takes back.
        if off || crate::setup::def_of(world, setup).is_some_and(|d| d.fixtures_off.is_none()) {
            return Ok(json!({ "setup": setup, "off": off, "fixtures": list(&q.fixtures), "changed": false }));
        }
    }
    let cmd = if off { ConfirmFixturesOff::yes(world, setup) } else { ConfirmFixturesOff::no(world, setup) }.map_err(cmd_err)?;
    let fixtures = if off { list(cmd.fixtures()) } else { asked.map(|q| list(&q.fixtures)).unwrap_or_default() };
    env.session.execute(cmd);
    Ok(json!({ "setup": setup, "off": off, "fixtures": fixtures, "changed": true }))
}
