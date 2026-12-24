//! Shared command help for `cargo xtask`.

pub(crate) const USAGE: &str = "\
usage:
  cargo xtask gate quick [--base main] [--heavy]   tests the diff touches (test fns where it can), then clippy -D warnings for the crates it touches; the site tests when a site_step::INPUTS path changed
  cargo xtask gate batch                           per-crate debug prebuilds, then parallel lanes for each test target minus SLOW_BINARIES, ui, clippy, site tests (#1941, #2727, #4133)
  cargo xtask gate light                           the light twins of the heavy tests, in release (#2569): a tool, no condition (#6194)
  cargo xtask gate heavy [--base main]             the release --ignored heavy lanes the diff reaches, also through crate dependencies (#2568)
      gate heavy: --covers <PR>:<head sha> [--covers ...]   a wave's trial tree: refuse a head that is not an ancestor of HEAD,
                                                   print the heads and HEAD^{tree}, write covers.txt to the logs (#3460)
  cargo xtask gate release [--no-snapshots]        everything, plus the --ignored heavy lanes (one step per binary) and the ui snapshot lane
                                                   site tests (python, zola, node): a missing tool is SKIP in quick/batch, FAIL in release (#4133)
                                                   (--no-snapshots: not the Windows-made pixel goldens - cut.yml on Linux, #1413)
  cargo xtask gate test <filter> [--crate c] [--binary b] [--exact]   exactly the matching test(s)
      any gate (not test): --only <step> [--only <step>...]   run only the steps whose name starts with <step> (kernel, clippy, ui, site tests)
      any gate (not test): --failed <gate-logs/run>           run only the steps that failed in that earlier run (#1702)
      any gate: --dry-run (or --plan) prints the plan without running it. Logs: gate-logs/<tier>-<timestamp>/.
  cargo xtask gate batch|release --lane N/M        lane N of M of that tier plan: each step is in exactly one lane; a
                                                   batch lane builds only its own crates, and a release lane keeps the
                                                   two whole-workspace builds; writes lane-result.tsv (#2908, #5153)
  cargo xtask gate-verdict <dir>...                one verdict from the lane records under the dirs: lanes, runners, times, red steps (#2908)
  cargo xtask cut-runners [--max N]                the CUT_GATE_RUNNERS value on stdin: one line for each lane, or a
                                                   refusal of a runner that is not the cut or post-merge runner (#5153)
  cargo xtask icons [--check | --batch <name> | --sheet <png> [--batch <name>] [--px N] [--zoom N] | --review <dir>]
                                                   rasterise every icon master to its committed PNGs, check drift,
                                                   or create the native-size review sheet and map
  cargo xtask logo [--check]                       generate assets/logo/icons/ (PNG sizes, camcraft.ico) from the logotype (#1459)
  cargo xtask decisions --version X.Y.Z            gather docs/decisions/*.md into RECOMMENDED.md
  cargo xtask release-notes --version X.Y.Z [--from <ref>] [--to <ref>] [--repo <owner/repo>] [--cut-list <N,M>] [--dry-run]
                                                   write RELEASE_NOTES.md, CHANGELOG.md rows, and known issues via gh (#5346)
  cargo xtask contributors                        refresh the offline contributor manifest from public GitHub logins
  cargo xtask release --version X.Y.Z --no-tag [--title T] [--skip-gate] [--skip-build] [--installer] [--dry-run]
                                                   the release cut on release/vX.Y.Z (scripts/release.ps1's phases)
  cargo xtask merge-plan <PR>... | --label <name> [--json] [--check] | --delta <PR> --reviewed <sha> | --reviewed-heads [<PR>]
                                                   the merge order of open PRs (waves, refresh only at merge time)
                                                   or the delta class of a PR since a reviewed head (#1221)
  cargo xtask cut-times [--file PATH] [--threshold 3h] start|end <step> | table | report
                                                    the time of each cut step: record start and end,
                                                    print the table for the release PR body, name the
                                                    slow steps when the cut passes the threshold (#5347)
  cargo xtask process-bump                         PROCESS_VERSION + 1, the one writer of that file (#1153)
  cargo xtask boundary [--list] [--lower]          the front-end bypass counts against xtask/boundary-baseline.txt: fail on a rise (#6886)
  cargo xtask package [--version X.Y.Z] [--out dist] [--bin-dir target/release] [--dry-run]
                                                   stage the Windows portable tree and write camcraft-<ver>-win-x64.zip
                                                   (no bump/commit/build; version defaults to post.exe --version;
                                                   reports version/stage/zip to $GITHUB_OUTPUT when set)
  cargo xtask docs-images [--check]                render all User Guide PNGs off-screen or verify site/static/images/guide/ (#1902)
  cargo xtask catalog [--case <family/case>] [--check] [--screenshots] [--pdf]
                                                   rebuild/verify example catalog cases, render screenshots onto an
                                                   images-only branch, or build per-case PDFs (#2393)";
