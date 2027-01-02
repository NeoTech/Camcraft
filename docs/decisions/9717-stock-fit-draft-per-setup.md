## #9717 - the typed room of a stock belongs to one setup

**What was decided.** The room draft of the Stock page ("Add sides", "Add
top", "Add bottom", "Add all round") remembers the document and the stock name
that it belongs to. When another setup opens, the draft of the setup that was
left is kept, and the fields take the first of these that exists: the room that
the setup's own stock leaves about the parts, the numbers that the user left in
that setup, the start value of 2 mm. Another document starts from 2 mm or from
its own stock. The "Quick op" form has one draft for each setup.

**Why.** The draft was one for the window. A setup without a room of its own
showed the number typed for the setup before it, and "Around the model" sized
the stock with that number.

**What follows.** The name of a stock is fixed when its setup is created
(`Setup2/Stock`, also before the stock is made), and no command renames a
setup, so a first fit does not reset the draft. The room is read in the frame
of the stock (`stock_fit::room`), so a cylinder on a mill, a turned box and a
stock that a new setup took over have their room too. It is read only when a
setup opens: after that the draft is the user's, and the size mode is chosen as
before. A deleted setup takes its numbers with it. The quick-op draft follows
the name of the setup: when a project without a setup gets its first one, the
form starts new. If a rename of setups comes, it must carry both keys.

**Dropped.** The start value for each stock whose room `stock_fit::sides` and
`stock_fit::bar` do not read: "Around the model" then wrote 2 mm over the room
that the user had typed. "Add to clamp" of a lathe: its start value is 0 and a
proposed bar has 25 mm, so a reset would shorten what the chuck holds; it needs
its own decision. The "Hole pattern" form also has one draft for each document, and
the issue does not name it.

**Cost to change later.** Two fields and one function in `state_stock_pose.rs`,
one function in `stock_fit.rs`, and one id in `stock_quick_op.rs`.
