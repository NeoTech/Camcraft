# 4327: ISO30 is its own connection code

Issue: #4327 (holder-library track #3919).

**Chosen.** `ISO30` is a separate steep-taper code (`SteepTaper::Iso`,
size 30 only). It mates only `ISO30`, not `SK30`. The ISO30 holder
entries become built-in components, with the existing outline and gauge
length. No holder family or dimension is added.

**Why.** The library defines ISO30 with the SK30 steel (DIN 69871 /
ISO 7388-1 size 30), but that outline does not prove that a router
spindle and a DIN 69871 spindle are interchangeable in every respect
(drawbar, drive keys, tool-change gripper). Mating only the same code is
the stricter reading; a user who needs both can state the code that
matches the machine.

**Dropped.** An alias of `SK30` in `ConnectionCode::parse`: it would make
the two codes mate with no evidence beyond the shared taper.

**Saved projects.** Library entries and their names are unchanged, so a
project that names an ISO30 holder resolves to the same geometry. Only
the built-in catalogue gains entries. Source: ISO 7388-1, DIN 69871 (public standards).
