## #5492 - Place short height labels at the plane edge

**What was decided.** Project the rightmost point of each visible rectangle or cut outline. Place each short name next to that point. Separate the labels by the measured line height. Keep the operation name and the resolved values in the Heights key.

**Why.** The projected right edge follows the camera. Screen positions and measured text let the layout separate labels at different window sizes.

**Dropped.** A different fixed corner for each plane. At small projected scales, the corners still put the labels on top of each other.

**Cost to change later.** Change the viewport label placement and its tests. The height values come from the same draft as the plane geometry.
