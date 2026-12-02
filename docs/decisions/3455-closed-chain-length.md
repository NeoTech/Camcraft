## #3455 - Include the closing segment in MCP chain lengths

The MCP `list_features` chain view adds the distance from the last point to
the first point when the chain is closed. Empty and open chains keep their
existing behavior.

This is the smallest change at the reporting boundary. The feature topology,
path geometry, and planner behavior remain unchanged. A 48-edge cylinder
pinning test proves the full closed perimeter.

We considered changing `feature::chain_points` or the chain construction, but
dropped both options because the defect is only in MCP length reporting.

Changing the reporting rule later requires updating the MCP pin and its
expected perimeter only.
