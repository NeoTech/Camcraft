//! The `wincnc-plasma.cps` script suite (#9537, the per-script-suite law of
//! #926): the post binary on every recorded edge-case stream
//! (`recorded/streams/*.cnc`), its program or its named refusal compared
//! with the golden in `recorded/golden/wincnc-plasma/`. The recorded
//! streams are cutting streams with no plasma machine and no confirmed torch
//! settings, so the post refuses each by name; its plasma programs are
//! pinned by `script_dialects/wincnc_plasma.rs`.
//! Provenance: original; our own streams.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_wincnc_plasma::`
//!
//! Gate map (#9537): covers assets/posts/wincnc-plasma.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc, the post binary.

use crate::recorded;

post_suite!("wincnc-plasma.cps");
