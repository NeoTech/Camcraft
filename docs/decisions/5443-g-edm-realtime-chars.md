## #5443 - Strip Grbl real-time characters from G-EDM comments

**Decided.** `assets/posts/g-edm.cps` replaces `!` (feed hold) and `~`
(cycle start) with a space in `plain()`, alongside `( ) % ;`. Every user
and stream text that the post writes into comments (machine name,
operation name and kind, setup name, wire side, condition name) goes
through `plain()` or `clean()`, and `onComment()` goes through
`commentText()` and `plain()`.

**Why.** `g-edm.cps` writes Grbl-family words for G-RBLv3. Grbl-protocol
controls treat `!` and `~` anywhere in a serial stream (comments
included) as immediate feed-hold and cycle-start commands. #5421 fixed
the same gap in the four milling Grbl-family posts, leaving `g-edm.cps`
open.

**Considered and dropped.**
- Stripping `!` and `~` to empty string: replaced with a space and
  collapsed via `\s+` to match `( ) % ;` in `plain()` and `commentText()`.
- Changing `?` (non-ASCII replacement in `plain()`): out of scope here;
  tracked separately in #5444 for all Grbl-family posts.

**Cost to change.** One character class in `plain()` in
`assets/posts/g-edm.cps`.
