## #4677 - Report door: status-line path leak and owed screenshots

**Decided:** Make no code change for #2750. The leak is fixed on `main`
(PR #2748): `debug_info::shared_report` runs `report_scrub::scrub_paths`, so
each path of the status line shrinks to its file name. The pinning tests are
`report_tests::the_report_door_scrubs_a_status_path_that_is_not_the_project`
and `report_scrub::tests::scrub_paths_keeps_only_the_file_name_of_each_path`.
This PR re-runs both on current `main` and records the result.

**Screenshots (#2746):** They are owed on PR #1798, not in the repository.
They come in one batch run, with the other owed UI pictures. The batch run
posts them as a comment on PR #1798.

**Why:** A second fix would repeat the scrubber. A different scrub rule
(drop the status line) would hide the message text that a report needs.

**Dropped:** Omit the status line from the shared report.

**Cost to change later:** Small. The scrubber is one function.
