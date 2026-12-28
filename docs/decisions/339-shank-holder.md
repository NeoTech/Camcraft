## #339 - The shank holder: a part on the end of a shank

**Decided (workholding slice 42k).** A new built-in accessory, "Shank
holder": a block that takes a round shank with a key, the part bolted to the
end of the shank. It is one fixture with the figures of the block, the shank
and the key. Its frame is the centre of the shank's end, so a longer shank
lowers the block and leaves the part. It stands under the middle of the
stock. "Key turn" turns the shank in the block.

- One fixture and not two (the mockup has a row for the block and one for the
  shank): the two always move together, and a length or a turn is then one
  edit that cannot leave them apart. A second length of shank is a copy of
  the library item. Cost to change: the reader splits one fixture in two.
- The key turn turns the part and the stock, because the part is bolted to
  the shank. The block stands. It is one batch: the part's turn, the holder's
  move under the stock, the key. It is refused when the holder does not stand
  under the middle of the stock, because the part would not turn about the
  shank.
- The part's own turn in the Stock group does not move a holder in this
  change (the vise page owns the refit of placed steel after a turn). The row
  of the holder then says that it is not under the middle of the stock and
  has "Seat under the stock". A turn of the key is refused when the setup
  also holds a built-in vise, because the vise would not follow the part.
- The key permits 1, 2 or 4 turns. A finer key waits: the part's turn in the
  Stock group knows quarters only.
- It sets no work zero and writes nothing in the program. The zero from the
  holder needs the receiver on the machine and the datum shift in the post
  (slices 42f to 42i, the owner's questions Q2 to Q5). The row and the guide
  say so.
- No new project file version: the accessory key is read leniently (#812), so
  an older build keeps the holder's steel and says that it cannot edit it.
- Not in it: a bolt head over the part, a shank along X or Y, a saved set-up
  with a holder.
- The figures are generic (a 20 mm shank, 60 mm long, in an 80 x 80 x 50
  block), not those of a maker.
- Where the holder stands: under the middle of the stock, at the face that
  lies on the shank (`held_stock` for a stock that the setup takes over, the
  mesh of the stock for a stock of its own). When that stock is not known (an
  operation before it is not generated) the holder is refused by name and the
  row has the button that generates that operation. The face is read at 401
  points of the round end; a hole over the middle is refused by name.
- What the post gate does with it in this change: nothing of its own. The
  seat checks of `main` list it as steel that does not carry the part (the
  table of `seat_check_alone` and `seat_check_carriers` says `Never`), so the
  part counts as held by nothing, and `main` holds the post with its
  "part hangs" finding until the user says so. A check of the end of the shank
  (a gap, a tilt, an axis beside the part) is not in this change. The collision
  checks read the block, the shank and the key as steel.
