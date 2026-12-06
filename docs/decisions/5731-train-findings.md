## #5731 - Three statements of merge train 1

- Decided: correct the MCP name of Rotary Flow, the manual release run and the list of workspace modes, and pin each with a site test against the source.
- Why: the reviews of the train and of a source pull request found them.
- Decided: also rewrite the cut steps of `developers/releases.md` for the split point, by the order of the maintainer session.
- Why: a delta review of the train found the old procedure on the page.
- Decided: the site test reads no source outside `site_step::INPUTS`; the seven workspace captions are written out in the test.
- Why: a read of an unlisted file fails the xtask pin, and a change of that file does not select the site step. The input list is in a process file.
- Dropped: a change of the review level of the source pull requests. It is not a documentation text.
