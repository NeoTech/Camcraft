# #9182 - Correct #9131's Dropped note for jaw-leaves-block pins

- **What:** In the `#9131` decision entry (`#9166`, now gathered in `RECOMMENDED.md`), the last line of **Dropped** states that `#8877` has pins for reading only the pose after the tag. Since `#9166`, `has_share_as_fixture` answers for those earlier `#8877` pins, so they no longer pin the jaw-leaves-block (`castings::unnamed_stocks`) branch.
- **Why:** `turn_fixture_into_block::a_tag_that_takes_the_body_out_of_the_block_asks` now pins the jaw-leaves-block path directly, and `a_tag_with_an_asymmetric_carried_block_checks_turn_order` pins the composition order in `carried_turn`.
- **Dropped:** Editing `RECOMMENDED.md` directly on this issue branch (cut tooling gathers decision files from `docs/decisions/`).
