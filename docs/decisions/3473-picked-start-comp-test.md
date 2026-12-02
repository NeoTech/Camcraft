## #3473 - Post cutter compensation at a picked contour start

Use one CL fixture for an outside climb contour with a mid-wall pick and two
arcs. Wear posts the recorded cutter-centre walk. Control posts the part
contour, with both arcs sharing their centres with the cutter-centre walk.
The test adds the compensation spans in memory because CL text omits them.

Check the straight engage and cancel blocks and both posted arcs in the
Haas script. The motion tests already check the pick projection and
refusals, so this test needs only the post crate. A CL format that stores
compensation spans could move that data into the fixture later.
