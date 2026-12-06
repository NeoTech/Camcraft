//! `camcraft-cli plugin`: the WebAssembly importer plugins from the command line - check a package folder,
//! install it (or review it with `--dry-run`), approve its exact hash, list, remove, and import a file with
//! a plugin into a new document that can be saved as a project. The same `plugin` functions as the MCP
//! tools; the answer is JSON on stdout, a refusal one line on stderr.
//! Provenance: our own CLI lane over `crate::plugin` (docs/decisions/4831-plugins-3-app.md), in the shape of
//! the other `cli.rs` lanes.

use std::path::{Path, PathBuf};

use camcraft_plugin::LimitGrant;
use serde_json::{Value, json};

use crate::plugin::{self, PluginImport};
use crate::script::Env;

pub const PLUGIN_USAGE: &str = "\
camcraft-cli plugin <check|list|install|approve|remove|import> ...

    WebAssembly importer plugins in the user plugins folder (CAMCRAFT_PLUGINS,
    else the per-user data folder camcraft/plugins). A new plugin is off until
    it is approved for its exact hash. Plugins run in the desktop app only.

    plugin check <dir>                 review a package folder; installs nothing
    plugin list                        each plugin: version, approved, hash ok or stale
    plugin install <dir> [--dry-run]   copy the package in (folder only in v1)
    plugin approve <id> --hash <hex> [--limits <json>] [--input-folder]
    plugin remove <id>                 remove the package and its approval
    plugin import <id>.<entry> <file> [--options <json>] [--name <model>] [--save <project.camproj>]

ARGUMENTS:
    <dir>                 a package folder: plugin.json and its .wasm component
    <id>                  the id of an installed plugin
    <file>                the file that the importer reads

OPTIONS:
    --dry-run             install: review only, give the approval hash, write nothing
    --hash <hex>          approve: the approval hash from the review
    --limits <json>       approve: narrower limits, for example {\"fuel\":1000000}
    --input-folder        approve: let the plugin read the files next to the file
    --options <json>      import: the options object of the entry (default {})
    --name <model>        import: the name of the new model (default the file's stem)
    --save <project>      import: save the document as this new .camproj project (an existing file is refused)
    -h, --help            print this usage and exit 0

The answer is JSON on stdout; a refusal is one line on stderr.
Exit: 0 stood, 1 refused, 2 usage.
";

/// The lane: `args` is everything after `plugin`.
pub fn run(args: &[String]) -> i32 {
    let (verb, rest) = match args.split_first() {
        Some((verb, rest)) => (verb.as_str(), rest),
        None => return usage("plugin needs a command: check, list, install, approve, remove or import"),
    };
    let parsed = match Flags::parse(rest) {
        Ok(f) => f,
        Err(why) => return usage(&why),
    };
    let answer = match (verb, parsed.words.as_slice()) {
        ("check", [dir]) => parsed.only(&[]).map(|()| plugin::check(Path::new(dir))),
        ("list", []) => parsed.only(&[]).map(|()| folder().and_then(|r| plugin::list(&r))),
        ("install", [dir]) => parsed
            .only(&["--dry-run"])
            .map(|()| folder().and_then(|r| plugin::install(&r, Path::new(dir), parsed.has("--dry-run")))),
        ("approve", [id]) => parsed.only(&["--hash", "--limits", "--input-folder"]).and_then(|()| approve(id, &parsed)),
        ("remove", [id]) => parsed.only(&[]).map(|()| folder().and_then(|r| plugin::remove(&r, id))),
        ("import", [target, file]) => parsed.only(&["--options", "--name", "--save"]).and_then(|()| import(target, file, &parsed)),
        _ => Err(format!("plugin {verb}: wrong arguments (try camcraft-cli plugin --help)")),
    };
    match answer {
        Err(why) => usage(&why),
        Ok(Err(why)) => {
            eprintln!("camcraft-cli: plugin {verb}: {why}");
            1
        }
        Ok(Ok(out)) => {
            println!("{}", serde_json::to_string_pretty(&out).unwrap_or_else(|_| out.to_string()));
            0
        }
    }
}

fn usage(why: &str) -> i32 {
    eprintln!("camcraft-cli: {why}");
    2
}

fn folder() -> Result<PathBuf, String> {
    plugin::desktop_only()?;
    plugin::user_dir_or_refuse()
}

/// The approve verb: a usage error is `Err`, a refusal is `Ok(Err)`.
fn approve(id: &str, flags: &Flags) -> Result<Result<Value, String>, String> {
    let hash = flags.value("--hash").ok_or("plugin approve needs --hash <hex>")?;
    let limits: LimitGrant = match flags.value("--limits") {
        None => LimitGrant::default(),
        Some(text) => serde_json::from_str(text).map_err(|e| format!("--limits: {e}"))?,
    };
    Ok(folder().and_then(|r| plugin::approve(&r, id, hash, limits, flags.has("--input-folder"))))
}

/// The import verb, into a new document; with `--save` the document is saved as a project.
fn import(target: &str, file: &str, flags: &Flags) -> Result<Result<Value, String>, String> {
    let (id, entry) = target.split_once('.').ok_or("plugin import takes <id>.<entry>, for example off-importer.off")?;
    let options = flags.value("--options").unwrap_or("{}");
    let save = flags.value("--save").map(PathBuf::from);
    if let Some(path) = &save
        && path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("camproj"))
    {
        return Err(format!("--save takes a .camproj project, not {}", path.display()));
    }
    // `--save` names a new project: a file there already is never replaced. The save publishes the
    // project only while the name is free (`project::save_new`), so a file that another process
    // creates during the run is kept too. The name is also checked before the plugin runs, so a
    // taken name is refused before a run that can take minutes.
    let taken = |path: &Path| format!("{} exists already; --save writes a new project, so give another name", path.display());
    let new_file = |path: &Path| -> Result<(), String> {
        match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Ok(_) => Err(taken(path)),
            Err(e) => Err(format!("cannot check {}: {e}", path.display())),
        }
    };
    let run = || -> Result<Value, String> {
        save.as_deref().map_or(Ok(()), new_file)?;
        let root = folder()?;
        let mut env = Env::fresh();
        let req = PluginImport { plugin: id, entry, path: Path::new(file), options, name: flags.value("--name") };
        let mut out = plugin::import_with_plugin(&mut env, &root, &req)?;
        if let Some(path) = &save {
            crate::project::save_new(&env.world, path).map_err(|e| match e {
                crate::project::ProjectError::Io(io) if io.kind() == std::io::ErrorKind::AlreadyExists => taken(path),
                e => format!("the project was not saved: {e}"),
            })?;
            out["saved"] = json!(path.display().to_string());
        }
        Ok(out)
    };
    Ok(run())
}

/// The words and the flags after the verb. A flag that takes a value takes the next argument.
struct Flags {
    words: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

const VALUE_FLAGS: [&str; 5] = ["--hash", "--limits", "--options", "--name", "--save"];
const BARE_FLAGS: [&str; 2] = ["--dry-run", "--input-folder"];

impl Flags {
    fn parse(args: &[String]) -> Result<Flags, String> {
        let mut out = Flags { words: Vec::new(), flags: Vec::new() };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if VALUE_FLAGS.contains(&a.as_str()) {
                let value = it.next().ok_or_else(|| format!("{a} needs a value"))?;
                out.flags.push((a.clone(), Some(value.clone())));
            } else if BARE_FLAGS.contains(&a.as_str()) {
                out.flags.push((a.clone(), None));
            } else if a.starts_with('-') {
                return Err(format!("unknown option {a:?} (try camcraft-cli plugin --help)"));
            } else {
                out.words.push(a.clone());
            }
        }
        Ok(out)
    }

    /// Refuses a flag that this verb does not take, and a flag given two times.
    fn only(&self, allowed: &[&str]) -> Result<(), String> {
        for (i, (flag, _)) in self.flags.iter().enumerate() {
            if !allowed.contains(&flag.as_str()) {
                return Err(format!("{flag} does not apply here (try camcraft-cli plugin --help)"));
            }
            if self.flags.iter().skip(i + 1).any(|(f, _)| f == flag) {
                return Err(format!("{flag} is given two times"));
            }
        }
        Ok(())
    }

    fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|(f, _)| f == flag)
    }

    fn value(&self, flag: &str) -> Option<&str> {
        self.flags.iter().find(|(f, _)| f == flag).and_then(|(_, v)| v.as_deref())
    }
}
