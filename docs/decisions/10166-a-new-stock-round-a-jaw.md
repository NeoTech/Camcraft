## #10166 - A new stock with a jaw of another setup in it asks the operation on the part

**Decided.** When a step gives an operation another stock, and a fixture of another setup is in
that stock, the operation asks for a review, also when its places are on the part. The post is
held until the review. The note is `LOOSE`.

**Why.** #10144 reads a stock that a step moves, turns or gives another shape. `SetStock` wrote a
new solid and read no operation. A pick of the stock source read none either. A link and the
delete of a setup asked only an operation whose places are on a stock. The gouge check reads no
fixture, and the strike check of a setup reads the fixtures of that setup only.

**The steps.** `SetStock` (a box, a cylinder, a model), `SetSetupStockSource`, a link or an unlink
that turns nothing, and `DeleteSetup`. The issue let the worker choose between a repair and a new
issue for the last three. They have one function, `Changes::block`, so they are repaired here.

**How.** `SetStock` gives its new solid to `turn_places::round`, because the world has the old
stock still, or none. The model that the new stock is made from is read from the command, for the
same reason. The other steps change which block a setup takes: `block::Next` says that before the
step, and has the pick of the stock source now too.

**A pick asks as a link does.** The pick goes through `Changes::block`, so it also asks the
question of #8877: an operation on the stock of a fixture, when the block under it changes. A link
that gives the same block asked that already.

**The same stock again asks nothing.** The shape, the place and the solid are the same then. A
stock that was only proposed is different: a proposal asks nothing, because the window lays it
outside the undo history and no operation posts from it. So the step that states it asks.

**A setup with no stock yet.** A setup can take the stock of the setup before it when that one has
none. The first `SetStock` there asks the operations of the setup that takes it.

**What stays silent.** As in #10144: a stock that does not reach the jaw, or only touches it; a jaw
of the setup of the operation; a vise or a plate that CamCraft made; an operation on the jaw, or a
stock that is made from it. A link that gives an equal block at the same place also stays silent.

**Not repaired here.** An operation that goes to another setup (`SetOperationSetup`), where the jaw is
in the stock already, still gets no note and posts. The same question there makes 5 rows of two
older tests ask, which pin that this step is silent (#8605), and a paste has the same answer in
them. The move and the paste are decided together in #10182.

**Dropped.** One check at the post for each fixture in a stock. It is a larger change with a new
file version, and the coordinator put it in an issue of its own
(https://github.com/NeoTech/Camcraft/issues/10166#issuecomment-8224271107).

**Cost to change later.** Small: one function in `round.rs`, one in `block.rs`, and one call in each
of the two commands.
