# #9409: Seat-check pins for an own stock

## Rule 1 — `mod_vise` hang key (`crates/app/src/seat_check_other.rs`)

**Decision:** Do not add a test that changes the stock mesh while keeping `self.all.min.z` constant to change the `mod_vise` hang key (`up` and `block_gap`).

**Why:** No such stock can exist for a mod vise:
- In `seat_check_other::mod_vise`, `up` is computed directly as `s.all.min.z - top`, where `top` comes solely from the plate pose and `def.top_z`. Unlike a chuck (which has a bore), a mod vise has no shoulder height independent of `s.all.min.z`.
- `Scene::hang` (`crates/app/src/seat_check.rs:252-262`) already appends `self.all.min.z`, every fixture's pose (`pos`, `rot`), and `seen::sizes(&s.def)`.
- If a stock mesh change moves a side face enough for `block_gap` to exceed `s.held.tol`, `touch` and `holds_it()` both become `false` and the hold stops offering `f.hang` altogether. Within `s.held.tol`, no measurable hang height changes while `self.all.min.z` is unchanged.

**Dropped:** Constructing a synthetic mod-vise shoulder mesh (impossible under the current `up = s.all.min.z - top` rule).

## Rules 2 and 3

- **Rule 2 (`seat_check_judged.rs`, `said`):** Pinned by `a_plate_with_mod_vise_blocks_gets_only_one_hold_when_stock_is_beside_and_above_it` in `crates/app/tests/carried_vise_seat/own_jaws.rs`.
- **Rule 3 (`held_stock_bodies.rs`, `.filter(|_| self.exact())`):** Pinned in `crates/app/tests/carried_vise_seat/own_model.rs` using an open model stock (missing a wall facet) with steel inside vs beside it.
