## #10236 - A 3D ladder carries the stock over Top Z also where a feed goes straight down into it

**Decided.** The solid checks and the entry starts of a 3D ladder read one plane: `Approach::material_top`, the stock over the region of the operation.

- `LevelStock::carry_need_3d` (`crates/app/src/operation/top_stock/fed_dive.rs`) asks for the carried top when a rapid enters the standing stock (as before, #4749), or when a vertical feed goes down into it over a disc that the path did not clear. The ladder then runs again with the carried top, as it did for a rapid.
- 3D Pocket and Multi-Axis Rough use it. Multi-Axis Rough had no such step.
- Stock that cannot be read over the region counts at its highest point.
- The salt `stamp_10236` reads the higher of the part and each stock of the setup (`stamp_8959::judged_top`). A top that nothing can read is salted.

**Why.** With stock 1.7 mm over Top Z and a plunge height of 2 mm, each rapid stops over the stock, so nothing was carried. A pass start on the first level read Top Z as the top of the material and fed 1.7 mm straight down into solid, with no note.

**Dropped.**

- A second plane for the solid checks only (`Pocket3DParams::stock_ceiling`, the first version of this change). It read `Approach::stock_top`, which is the highest point of the part and the stock anywhere. A boss beside the pocket raised it over the start of each ramp and helix. The ladder then refused them all and plunged into the stock (review of head `8967e95538`).
- A start of each entry over `Approach::stock_top`. It is safe, but each entry beside a tall boss would ramp down through air for the height of the boss.
- Feeds in `dives_into` for the 2D arms too. Existing tests (`contour_carried_arc`, `contour_arc_thin_dive`, `contour_carried_bore`; #9038, #9115) say that a 2D entry which only feeds does not carry the stock.

**Cost to change later.** Small. The trigger is one file with two callers.
