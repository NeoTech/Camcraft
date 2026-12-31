## #8921 - A rapid down over a carried stock is proved clear by the moves, against the true solids

**Decided.** This is one repair for #8921 and #9916. In a setup that takes its stock
from an earlier one, the rapid law read the box round that stock, and nothing read
its findings again: a carried stock has no sure grid, and the proof of #9581 began
from one. So a rapid was held in air that a cut had opened, and in the corner of the
box that a turned block does not fill.

A rapid straight down that the law names there is now read again by the same proof,
with no grid:

- **The metal** is the uncut stock of the first setup, turned as the part is turned,
  and the block that the setup declares. The shank and holder law already reads
  these solids (#9001). They hold all of the stock that comes in.
- **The cuts** are those of the operations ahead: those of the setup itself as they
  are, and those of the setups before, turned with the part. A cut is read only
  where its tool stands upright in this setup, within 1e-9.
- The proof is that of #9581: the footprint of the tool is divided until each square
  is empty or is taken whole by one cut. A square with no proof keeps the finding.

**What stays held**, because it is not proved:

| Case | Reason |
|---|---|
| A cut from below or from the side, after a flip or a side-on turn | it does not open the stock from above |
| The cuts of the setups before, where the setup declares a block over or past the stock that comes in (#9073, #9139) | no earlier cut went through that block |
| A round or a mesh stock whose true shape can stand past its facets | the facets are no outer bound |
| A path in a pattern folder | each copy sees other cuts |
| A setup with a yaw, or a 3+2 plane | the moves are in another frame |
| A move with a leaning or a rotary axis, and an arc in a vertical plane | the proof does not know what it takes |
| A move that states an upright axis after a leaning one | the tool leans where it starts and turns on the way |
| A move that states no axis after a leaning one, or no angle after a rotary one | the pose before it holds |

**A setup on the way that declares a block of its own** is not read here: that block is
in no solid. It holds the post by its own law (#9140), also when it is declared later.

**A path in a pattern folder.** A member is made alone first, and a hold there ended it
(#9212). Now a rapid that is clear alone goes on to the second reading, with the copies.
Where a copy has more stock the path is planned over it. Where each copy has the same
stock the finding stays.

**No stamp word.** The change only takes findings away. A path that is stored with the
old finding stays held until it is generated again. That is the safe side, and no
saved example is regenerated.

**Why.** The grid of a carried stock has one height for each cell and is turned from
cell to cell. The place of a wall is only in the moves, and a rigid turn keeps it.

**Dropped.**

- A sure grid of the setup's own cuts over the uncut box: it does not know the turned
  shape (#9916) nor what the setups before opened.
- To take the finding away where the stock is turned: that is no proof.
- To read the stock as a smaller box: no box is a tight bound at 30 degrees.

**Cost to change later.** Small: `rest/dive_places.rs`, one branch in
`prior_reread.rs`, and a grid that is optional in `verify/dive_proof.rs`.

**Known limits.**

- Only a rapid straight down is read again. A lateral rapid, a feed plunge and the
  skin of the part read as before.
- A hole that a planner refuses at Generate ("below the stock top") is refused as
  before: that law is not changed. It reads cells. At 30 degrees it refuses a drill of
  4 mm that is 0.1 mm beside the block, and accepts one that is 3 mm beside it.
