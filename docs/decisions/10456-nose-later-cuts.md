## #10456, #10457 - the spindle nose: suppressed cuts of a later setup, and arcs in XZ and YZ

**What was decided**

- **A suppressed cut of a later setup in the same hold took nothing** from the stock of the setup
  before (`rest::SharedCuts::posted`). Only the read of the spindle nose uses this door. The
  other readers of `SharedCuts::of` keep what they had.
- **An arc in a vertical plane (G18, G19) is read where it goes.** Its chords are 0.001 mm from
  it, and the nose is put 0.001 mm lower there. In the proof its own cut is put as much higher.
  An arc that needs 1024 chords or more for this is never proved clear.
- **The lowest place of such an arc counts** in the lowest Z of the path, also where it is between
  the two ends of the arc.
- **A place over the work limit has a pin**: it is named, and it is never taken as clear.

**Why.** The read of #10179 says that clear is a proof. It was not one for these two shapes: a nose
22 mm in the walls posted with no word, and so did a nose up to 0.1 cell in the stock.

**Considered and dropped**

- The filter in `SharedCuts::of` itself. That also changes the other laws that read it, which
  have their own gate for a suppressed cut.
- The chord error of 0.1 cell with the nose put that much lower. It holds right jobs with up to
  0.1 cell of air over the stock.

**Limits**

- A wall that only a suppressed cut took away stands now. So a right job with a gap at the side of the
  nose that is under the finest cell can be held as "too close", as it is with no such cut (#10179).

**Cost to change later:** low. One function in `app`, and the chord error of one read in `sim`.
