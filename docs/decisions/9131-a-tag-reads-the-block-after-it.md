## #9131 - A tag also reads the blocks that the body stands in after it

**Decided.** A tag in a setup that holds the part turned puts the body back to its
place in the document (#8877). The tag now reads the blocks in two poses of the
body: the turned pose before the tag (`bodies::unnamed_stocks`), and the pose in the
document after it (`tag::has_share_as_fixture`). An operation on a block of the one
or the other keeps its places, and the user is asked (`LOOSE`). The post waits.

- The block that a setup takes from the setup before it is read as each of the two
  setups holds it, as for an untag.
- A block that is made from a model names its part, so it asks nothing.
- A clamp with no share of the block before the tag and after it asks nothing.

**Why.** The turn took the body and the places of the operation out of the block.
The tag took only the body back. While another part had a share of the block, nothing
read the body there, and the program was posted beside it with no message.

**What asks more now.** A clamp whose box has a share of the block at its place in the
document, and that the turned setup held away from the block, asks one time at its
tag. A clamp that has a share before the tag asked already (#8877). Nothing in the
document says that it is not the part.

**An import as a fixture** over such a model is refused by the message of #8877: the
user marks the model first, then imports it again.

**Dropped.** To read only the pose after the tag: a body that leaves the block with
the tag is a question too, and #8877 has pins for it.

**Cost to change later.** Small: one function in `turn_places/tag.rs`.
