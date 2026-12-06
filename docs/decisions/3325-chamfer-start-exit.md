## #3325 - Start and exit picks on closed 2D chamfers

Use the existing ring seating logic to place picks on the upright closed 2D chamfer path at zero tip offset. Keep each loop's cutting direction, full circuit, and edge-break metadata. When the picks land on different loops, cut the start loop first and the exit loop last. Two separate seats on the same loop are refused because both picks must preserve full coverage.

Refuse sketch input, tilted tools, and tip offsets before generation when those conditions are known. Refuse open and mixed runs once the generator resolves the selected geometry. Supporting those cases would require defining how picks map to the cutting path and verifying the approach, exit, and coverage for each case. The other operation kinds in #3325 stay open.
