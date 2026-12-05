## #1511 - Stock soft-jaw presets, slice 1: data file, command, MCP and script

Slice 1 of the three-part split of #1511 (the comment of 2026-11-15). This
slice has no UI picker, no bolt holes in the mesh and no nest.

**What was decided**

1. **The presets are a bundled JSON file,
   `assets/workholding/soft_jaws.json`** (format `camcraft-soft-jaws`,
   version 1), embedded with `include_str!` and read one time
   (`accessory::jaw::presets`). It holds the nine rows of the issue table.
   The file names its unit (`in` or `mm`). A row has an id, a vise size,
   length, height, thickness, and optional `bolt_centres` and `screw`. A
   size that is not published has no key (the reader gives `None`).
2. **A malformed file is refused as a whole, by name**
   (`accessory::jaw::parse`): not JSON, a different format or version, an
   unknown unit, an empty list, a blank or repeated id, a blank vise size,
   an unknown row key (a typo such as `bolt_centers`), or a row that breaks
   the soft-jaw law. The reader never gives a partial list.
3. **`Accessory::SoftJaw` gets one flattened field, `spec: JawSpec`**
   (`bolt_centres: Option<f64>`, `screw: Option<String>`, `material:
   JawMaterial`). Each key has a serde default and is not written when it
   is the default. Thus a project of an earlier release loads unchanged,
   and a plain jaw saves the same four keys as before. No project version
   rung is added.
4. **The default material is aluminum.** The words are `aluminum` and
   `steel` (the reader also accepts `aluminium`).
5. **The soft-jaw law grows** (`JawSpec::check`, called from
   `Accessory::check`): bolt centres are finite, more than zero and less
   than the jaw width; the screw is plain text, not blank, at most 40
   characters. The existing commands `InsertAccessory` and `SetAccessory`
   call this law at creation. No new command is added.
6. **MCP and script**: `add_accessory` takes `preset` (an id; a soft jaw
   only), and `add_accessory` and `set_accessory` take `bolt_centres`,
   `screw` and `material`. `null` clears the bolt centres or the screw.
   The schema of `preset` lists the ids with their inch sizes. An unknown
   id, a `preset` on a different kind and an unknown material are refused
   by name. A script uses the same tool through `cam.call`.
7. **Units**: each stored and each MCP number is millimetres (the internal
   law of `app::units`). The preset file is in inches and is converted at
   load with `units::from_display` (the micron lattice). The document unit
   changes only what the UI shows; the picker slice applies it.
8. **The screw is text** (`1/2 in or M12`), not a thread type.

**Why**

- The issue asks for a data file in `assets/` and for presets that are a
  convenience list. A flattened struct keeps `accessory.rs` under the
  400-line law and keeps the saved shape of old projects.
- One law in `Accessory::check` covers the command, MCP, the script, the
  project load and the preset file with the same refusal texts.
- Aluminum is the usual soft-jaw material. In this slice the material is
  a record only: no check, simulation or feed reads it.
- A strict row reader stops a silent loss of a mistyped key.

**Considered and dropped**

- *A user folder for more preset files.* The loader has `parse` for any
  text, but this slice reads the bundled file only. A user file read at
  each MCP call makes the tool schema depend on the machine. It goes with
  the picker slice, with the folder rule of the other libraries.
- *A new `add_soft_jaw` tool.* It doubles `add_accessory` and needs new
  rows in the process-owned agent documents.
- *Three separate fields on the variant.* They grow `accessory.rs` past
  400 lines.
- *Reuse of `WorkMaterial` (`camcraft-tools`)* for the jaw material. It
  has 13 cutting materials; the issue asks for two.
- *MCP numbers in the document unit.* Each other tool takes millimetres.
- *The preset id stored on the jaw.* It is false after a resize.

**Not done in this slice**

- The grouped picker and the Custom dialog in the UI, with their
  structural UI test.
- Bolt holes, counterbores and screw solids in the jaw mesh (part 2). The
  mesh is the same plain block as before.
- The nest from the part and the jaw-as-stock setup (part 3).
- Packaging: the file is embedded, so no installer list changes.

**Cost of a later change**

A new row key (for example the hole height of part 2) needs file version 2
or an optional key in the row reader. A move of the three keys out of the
flattened struct needs a project migration, because the keys are in saved
files from this slice on.
