## #5472 - TinyG comments write no `?` and no byte outside printable ASCII

**Decided.** `tinyg.cps` gets one function `rtFree()`, as the six
Grbl-protocol posts got in #5444. It replaces `?`, `!`, `~`, `%` and each
whitespace character with a space, and each character outside printable
ASCII with `_`. `clean()` uses it for each name, `note()` uses it for each
comment line, and `onComment()` uses it before the prelude's
`commentText()`. `Fräser` posts as `Fr_ser`, `Pocket?` as `Pocket`,
`a~b!c` as `a b c`, `50%` as `50`.

**Source.** TinyG wiki, "TinyG Feedhold and Resume"
(https://github.com/synthetos/TinyG/wiki/TinyG-Feedhold-and-Resume),
section on the single-character controls of build 449: `!` (feedhold),
ctrl-X (reset) and ctrl-D (job kill) are trapped anywhere in the input,
also inside a G-code comment. `~` (cycle start) and `%` (queue flush) are
trapped only at the start of a line. TinyG wiki, "TinyG Status Reports"
(https://github.com/synthetos/TinyG/wiki/TinyG-Status-Reports): a `?`
requests a status report; the page does not say if a `?` in the middle of
a line or inside a comment acts.

**Why also `?`.** The source does not show that a `?` inside a comment is
inert. The safe reading is that it can act, so user text loses it. A `?`
that the old cleaner wrote for each non-ASCII character showed nothing to
the operator, so it goes too.

**Why also `~` and `%` in `note()`.** Each comment line of this post
starts with `(`, so `~` and `%` there do not act by the source. `clean()`
already removed them, and older builds and other senders can read them
differently; the removal costs nothing and keeps the six Grbl posts and
TinyG on one rule.

**`_` for a control byte.** Ctrl-X (0x18) and ctrl-D (0x04) are outside
printable ASCII, so they become `_` like a non-ASCII letter. The old
cleaner made them `?`.

**Goldens.** No golden of `tinyg` holds `?`, `!`, `~`, `%` or a non-ASCII
character in a comment, and the post's own note texts hold none, so no
golden changes.

**Considered and dropped.**
- No change, with the source as the reason: the source does not show
  that a `?` inside a comment is inert, and the old cleaner and the
  prelude's `commentText()` both write a `?` for each non-ASCII character.
- One shared helper in the prelude (`commentText()`): it serves each
  dialect, and the substitute character is a rule of the control. Each
  post keeps its own cleaner, as #5444 did.

**Cost to change.** One function and three call sites in one post.
