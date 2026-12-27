## #9363 - The model box of a setup origin is the box of the parts

**Decided:** `setup_align::part_aabb_in` gives the model box in the three places that read it: `commands::place_setup_origin` (`OriginAt::ModelBox`), `setup_origin::origin_words_with` (no stock) and the text beside "Place origin" on the Setups page. A vise, an accessory, a plate and a tagged mesh are left out, of each setup.

**Why:** These places read `solid_aabb_in`, which measures the fixtures too. With a vise in the job, the origin went to the corner of the vise body. The heights (#1529), the stock fit (#1538) and the anchors of the WCS page read the parts only.

**What changes for a user:** A setup with a fixture and no part gets the refusal "there is no model to read a box from". Before, the origin went to the box of the fixture. A stored origin does not move: the origin is a placed point, not a link to the box. An origin that an older version put on a vise must be placed again.

**Considered and dropped:**

- Remove `solid_aabb_in`, or make it leave the fixtures out: `OpFrame::solid_aabb_in_setup` and its tests use it as the box of each solid. That is a different question.
- A note on a stored origin that is on the corner of a vise: a user can place it there on purpose.

**Cost to change later:** Three calls. No stored field and no project format changes.
