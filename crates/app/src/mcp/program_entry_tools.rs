//! MCP tools for Pause / Optional stop / Go home entries between operations (#155, #5802).
//! Runs `AddProgramEntry` and `EditProgramEntry` through session `History` so each call
//! is one undo step.
//! Provenance: our own tool surface over `commands::program_entry`.

use serde_json::{json, Map, Value};

use super::setup_tools::{cmd_err, obj};
use super::tools::{opt_str, req_str, Tool};
use crate::commands::{AddProgramEntry, EditProgramEntry};
use crate::operation::AfterOperation;
use crate::program_entry;
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "add_program_entry",
        description: "Insert a Pause (M0, \"program-stop\"), Optional stop (M1, \"optional-stop\") or Go home (\"go-home\") entry after an operation/entry or at the end of the active setup's list. One undo step.",
        schema: s_add_program_entry,
        run: add_program_entry,
    },
    Tool {
        name: "edit_program_entry",
        description: "Change a program entry's action (\"optional-stop\", \"program-stop\", \"go-home\") or whether it is suppressed. One undo step.",
        schema: s_edit_program_entry,
        run: edit_program_entry,
    },
];

pub(super) fn parse_after(word: &str) -> Result<AfterOperation, String> {
    match word {
        "none" => Ok(AfterOperation::None),
        "optional-stop" => Ok(AfterOperation::OptionalStop),
        "program-stop" => Ok(AfterOperation::ProgramStop),
        "go-home" => Ok(AfterOperation::GoHome),
        other => Err(format!(
            "\"after\" / \"action\" must be \"none\", \"optional-stop\", \"program-stop\" or \"go-home\", got {other:?}"
        )),
    }
}

fn s_add_program_entry() -> Value {
    obj(
        json!({
            "action": {
                "type": "string",
                "enum": ["optional-stop", "program-stop", "go-home"],
                "description": "\"program-stop\" (Pause M0), \"optional-stop\" (M1), or \"go-home\"."
            },
            "after": {
                "type": "string",
                "description": "Operation or entry key to insert right after; omitted appends to the active setup's list."
            }
        }),
        &["action"],
    )
}

fn s_edit_program_entry() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "Entry key (from add_program_entry or get_job.program_entries)." },
            "action": {
                "type": "string",
                "enum": ["optional-stop", "program-stop", "go-home"],
                "description": "New entry action."
            },
            "suppressed": { "type": "boolean", "description": "true leaves the entry out of the posted program." }
        }),
        &["name"],
    )
}

fn entry_json(env: &Env, key: &str) -> Value {
    let w = &env.world;
    let e = crate::model::find_by_name(w, key);
    let entry = e.as_ref().and_then(|ent| program_entry::entry_of(w, ent));
    let order = e.as_ref().and_then(|ent| crate::model::operation_meta_of(w, ent).order);
    json!({
        "entry": key,
        "action": entry.as_ref().map(|x| x.action),
        "setup": entry.as_ref().and_then(|x| x.setup.clone()),
        "suppressed": entry.as_ref().is_some_and(|x| x.suppressed),
        "order": order,
    })
}

fn add_program_entry(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let action = parse_after(req_str(a, "action")?)?;
    let after = opt_str(a, "after")?;
    let cmd = AddProgramEntry::new(&env.world, action, after).map_err(cmd_err)?;
    let key = cmd.name().to_owned();
    env.history.execute(&env.world, cmd);
    Ok(entry_json(env, &key))
}

fn edit_program_entry(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = req_str(a, "name")?;
    let action = opt_str(a, "action")?.map(parse_after).transpose()?;
    let suppressed = match a.get("suppressed") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(other) => return Err(format!("\"suppressed\" must be true or false, got {other}")),
    };
    if action.is_none() && suppressed.is_none() {
        return Err("give \"action\" and/or \"suppressed\"".into());
    }
    if let Some(act) = action {
        let cmd = EditProgramEntry::with_action(&env.world, key, act).map_err(cmd_err)?;
        env.history.execute(&env.world, cmd);
    }
    if let Some(sup) = suppressed {
        let cmd = EditProgramEntry::with_suppressed(&env.world, key, sup).map_err(cmd_err)?;
        env.history.execute(&env.world, cmd);
    }
    Ok(entry_json(env, key))
}
