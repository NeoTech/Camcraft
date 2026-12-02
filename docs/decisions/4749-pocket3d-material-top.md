## #4749 - 3D Pocket reads the carried stock top for every descent

**Decided.** The 3D level ladder reads one plane as "the top of the
material": `Pocket3DParams::material_top()`, which is
`Approach::entry_top(top_z)` (the shared #1559 helper that the 2D ladders
use). The first-level descent (`descent::from`, `descent::mat_top`,
`feed_down`), the ramp-to-depth start, the pass restart on the first
level, the substituted dive (`plunge_from_top`) and the crossing hop
(`hop_over_leg`) all start their feed at the plunge height over it. The
app's Pocket3D arm sets `material_top` with the same `carry_need!` rule as
the 2D Pocket and Adaptive arms: it generates once, and only if the plain
entry rapids into the carried stock does it generate again with the
carried top.

**Why.** The `Approach::material_top` contract says that a descent never
rapids into stock that stands over Top Z. The 3D ladder used `top_z` in
these places, so a 3D Pocket with Top under the stock top rapided into
the stock, and verify refused the program. One plane for all of them
keeps the plunge-law guard and the rapid stops in agreement.

**Dropped.** Only the first-level `mat_top` change (the issue's minimum):
the crossing hop and the substituted dive would still rapid to Top Z plus
the plunge height inside the carried stock. A new carried-stock field on
`Pocket3DParams`: the value already travels in `links.approach`.

**Cost to change.** Small. Where `material_top` is `None`, or at or under
Top Z, `material_top()` returns `top_z`, so every path without carried
stock is unchanged move for move (pinned by
`a_material_top_at_or_under_top_z_keeps_the_path`).
