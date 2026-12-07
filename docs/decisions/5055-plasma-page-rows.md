## #5055 - plasma page rows for path rules and action points

- Chosen: the small-hole THC lock, corner rule, cut end rule and the action point list sit on the Passes tab; the lead-in rule sits on the Lead in / Lead out tab. A rule is a switch row; its rows show only while it is on.
- Chosen: feed factors show as percent of the cut feed and are written back only on an edit (as the small-hole feed does).
- Chosen: a new file `plasma_rules_page.rs`, so `plasma_page.rs` stays small.
- Chosen: a new rule starts from fixed defaults (corner 90 deg, 50 %, 2 mm before and after; cut end 10 mm, 50 %; lead-in 50 %; action point 10 mm, 100 %, THC lock on).
- Dropped: a separate Rules tab (a new tab changes the page layout test for no gain).
- Dropped: a G41/G42 gate on the rows. The operation door already refuses rules under control compensation; the page hint says so.
