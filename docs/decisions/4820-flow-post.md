## #4820 - a Rotary Flow posts on its radial verdict

**Decided:** give law (f) the flow band's model facets. Add
`OpParams::RotaryFlow` to the explicit mesh-driven match arm in
`crates/app/src/operation/generate.rs` (the kind's depth law is `None`,
so the `Section` fallback cannot give it a model). Do not stand law
(f) down for the kind.

**Why:** the codebase's own doctrine measures rotary kinds with law
(f). `VerifyContext::Mode::Rotary` says "the envelope (f) measures the
ball exactly as `Envelope` does (posed centers, never a +Z lift)";
`fidelity_law` lists the rotary kinds under law (f) and already gives
`RotaryFlow` its `finish_tol`. The scan is pose-aware:
`scan::center_segments_tagged` lifts each ball center along the move's
own `axis` (the previous move's modal pose at its start), so it reads
the same posed band as `rotary_flow_guard::prove_path`. The proves-not
Gouge was only `cx.model == None`, not a doubt about the radial proof.

**Considered and dropped:** standing law (f) down for `RotaryFlow`
with a "radial verdict at generation stands" note. That would leave a
second safety law silent for a kind whose own doc says law (f) judges
it, and it would need a new warning kind to say "not judged" at the
right place. The repro shows the scan agrees with the radial guard:
before, `camcraft-cli process` exited 1 with "move 1 cuts past the
finish surface"; after, it exited 0 with zero warnings and wrote the
NC program. No gouge or rest was reported, so the double verdict is
not a false conviction.

**Cost to change later:** one match arm in `generate.rs`. Reverting
it restores the proves-not Gouge on every flow; standing law (f) down
instead needs a named non-blocking verdict at the app/verify seam.
