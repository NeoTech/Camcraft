## #2902 - Route milling replay connectors through clearance

Keep one timeline segment for each connector. Store its timed lift, traverse and
drop with the segment index. Operation steps and stock playback can then keep
counting the connector once. Representing each leg as a segment would require
new counting rules in both readers.

Use the higher cached opening Z of the two upright milling operations, or the
previous endpoint if it is higher. The cached openings travel with the paths
being replayed. Resolving the current height parameters could mix a stale path
with heights from a newer edit.

The document supplies the setup and operation eligibility. Bare toolpaths do
not identify the setup or machine family. Keep their straight connector, which
also remains the fallback for setup changes and non-upright paths. Extending
clearance routing to different setup frames or to posed motion would require a
frame and motion rule for those cases.
