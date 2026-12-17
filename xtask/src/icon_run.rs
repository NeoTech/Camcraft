//! Command-line selection for `cargo xtask icons`.
//! Provenance: CamCraft's icon build workflow.

use std::path::Path;

use crate::icon_review;
use crate::icons::{BATCHES, artwork, build, check};

fn batch_index(value: &str) -> Result<usize, String> {
    BATCHES
        .iter()
        .position(|(slug, _)| *slug == value)
        .ok_or_else(|| format!("unknown icon batch '{value}'"))
}

pub(crate) fn run(root: &Path, args: &[String]) -> Result<i32, String> {
    match args {
        [] => {
            println!("icons: wrote {} PNGs", build(root, None)?);
            Ok(0)
        }
        [flag] if flag == "--check" => {
            let bad = check(root)?;
            for breach in &bad {
                println!("{breach}");
            }
            println!("icons: {} breach(es)", bad.len());
            Ok(i32::from(!bad.is_empty()))
        }
        [flag, batch] if flag == "--batch" => {
            println!(
                "icons: wrote {} PNGs for {batch}",
                build(root, Some(batch_index(batch)?))?
            );
            Ok(0)
        }
        [flag, out, options @ ..] if flag == "--sheet" => {
            let mut batch = None;
            let mut px = None;
            let mut zoom = 2;
            for pair in options.chunks(2) {
                match pair {
                    [flag, value] if flag == "--batch" => {
                        batch = Some(batch_index(value)?)
                    }
                    [flag, value] if flag == "--px" || flag == "--zoom" => {
                        let n = value
                            .parse::<u32>()
                            .map_err(|_| format!("{flag} needs a positive number"))?;
                        if flag == "--px" && (9..=96).contains(&n) {
                            px = Some(n);
                        } else if flag == "--zoom" && (1..=4).contains(&n) {
                            zoom = n;
                        } else {
                            return Err(format!(
                                "{flag} is out of range (px: 9..96, zoom: 1..4)"
                            ));
                        }
                    }
                    _ => {
                        return Err(format!(
                            "invalid sheet option: {}",
                            pair.join(" ")
                        ));
                    }
                }
            }
            icon_review::sheet(
                &artwork(root, batch)?,
                Path::new(out),
                px,
                zoom,
                batch.is_none(),
            )?;
            println!("icons: wrote {out}");
            Ok(0)
        }
        [flag, out] if flag == "--review" => {
            icon_review::html(&artwork(root, None)?, Path::new(out))?;
            Ok(0)
        }
        _ => Err(
            "usage: cargo xtask icons [--check | --batch <name> | --sheet <png> [--batch <name>] [--px N] [--zoom N] | --review <dir>]"
                .into(),
        ),
    }
}
