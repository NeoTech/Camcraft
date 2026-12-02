## #4461 - Record the Klartext full-diameter drilling depth

Use the existing full-diameter drilling stream with the Fehlmann Picomax55
fixture. Add the drill kind and stock bounds to the Klartext test input so the
post can qualify the tool and write the blank. Pin the final peck feed to
Z-12.803.

Adding tool information to the shared stream changes existing post goldens.
Keeping the setup in the Klartext test lets all posts use the same recorded
peck moves. If those moves change, update the affected post goldens.
