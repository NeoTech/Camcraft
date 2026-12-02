## #4766 - Open-run cut order

Use the existing geometric nesting rule for the `parent` field. Add a cut-order dependency from each open run to every closed ring that it lies within, crosses, or touches. Preserve the closed rings' existing order, and output each open run once.

The outline can release the part. Two disjoint rings can intersect the same open run, so the run must precede both rings. The plasma simulator checks `parent` against the enclosing emitted torch path. Treating each contact as a metadata parent cannot represent two rings and can cause a valid output to fail a false enclosure assertion.

Use the existing `ON_RING` distance of 0.001 mm to recognize contact after the region rounds the outline. A proper segment crossing has zero gap. For other segment pairs, check the distance from an endpoint of either segment to the other segment. A half-kerf tolerance would also reorder distinct contours based on tool settings. Checking whether their physical cuts overlap would require the compensated paths and their swept kerf widths.

If the traversal changes, it must still visit every affected open run before the closed ring.
