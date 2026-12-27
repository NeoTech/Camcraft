## #7741 - Start playback on the stock the setup receives

Use the supplying setup's current stock for playback. Follow the turns into
the receiving setup even when no operation cut the blank earlier.

We ruled out starting with the first operation's local copy. Widening the
original blank leaves that copy unchanged. A different approach would
need to keep both views in the same frame and repeat the tests for
uncut stock, earlier cuts and refused turns.

The incoming-stock sheet of the setup page keeps its own reading
(`stock_sim_carry::incoming_body`, with the lead setups of #8911): this
change touches the playback only.
