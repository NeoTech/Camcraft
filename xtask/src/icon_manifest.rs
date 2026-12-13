//! Generated inventory for mono-only and colour icon slots.
//! Provenance: CamCraft's semantic icon pipeline (#6646).

use std::fmt::Write as _;
use std::path::Path;

use crate::icons::inventory;

pub(crate) fn build(root: &Path) -> Result<String, String> {
    let mut out = String::from(
        "variant\tstem\ttexture_key\tpaint\tvariant_size\tmaster\tmono\tdark\tlight\troles\n",
    );
    for slot in inventory(root)? {
        let stem = slot.stem.as_str();
        let name = format!("{stem}.png");
        if !slot.colour {
            let master = root.join("assets/ui/svg").join(format!("{stem}.svg"));
            let master = if master.is_file() {
                format!("assets/ui/svg/{stem}.svg")
            } else {
                "-".to_owned()
            };
            writeln!(
                out,
                "{}\t{}\t{}\tmono-only\tbase\t{}\tassets/ui/{}\t-\t-\t-",
                slot.variant, slot.stem, slot.key, master, name
            )
            .map_err(|e| e.to_string())?;
            continue;
        }
        writeln!(
            out,
            "{}\t{}\t{}\tcolour\tbase\tassets/ui/svg/{stem}.svg\tassets/ui/{name}\tassets/ui/icon-variants/dark/{name}\tassets/ui/icon-variants/light/{name}\tassets/ui/icon-variants/roles/{name}",
            slot.variant, slot.stem, slot.key
        )
        .map_err(|e| e.to_string())?;
        if slot.small {
            writeln!(
                out,
                "{}\t{}\t{}\tcolour\tsmall\tassets/ui/svg/small/{stem}.svg\tassets/ui/icon-variants/small/mono/{name}\tassets/ui/icon-variants/small/dark/{name}\tassets/ui/icon-variants/small/light/{name}\tassets/ui/icon-variants/small/roles/{name}",
                slot.variant, slot.stem, slot.key
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}
