## #5444 - Grbl-family comments write no `?` and no byte from 0x80 up

**Decided.** Each Grbl-protocol post (`grbl.cps`, `grblhal.cps`,
`fluidnc.cps`, `carvera.cps`, `grbl-laser.cps`, `g-edm.cps`) has one
function `rtFree()`. It replaces `?`, `!`, `~` and each whitespace
character with a space, and each character outside printable ASCII with
`_`. `clean()` (or `plain()` in `g-edm.cps`) uses it for each name,
`note()` uses it for each comment line, and `onComment()` uses it before
the prelude's `commentText()`. `Fräser` posts as `Fr_ser`, `Pocket?` as
`Pocket`, `a~b!c` as `a b c`.

**Why.** Grbl takes `?` (status report), `!` (feed hold), `~` (cycle
start) and each byte from 0x80 up (extended real-time commands: overrides,
safety door, jog cancel, coolant toggles) out of the serial stream at any
position, also inside a comment (Grbl v1.1 wiki, "Grbl v1.1 Commands",
section "Real-time commands"). The old cleaners wrote `?` for each
non-ASCII character and kept a typed `?`. A UTF-8 byte from 0x80 up in a
comment is also a real-time byte: `à` is C3 A0, and 0xA0 toggles flood
coolant in Grbl 1.1.

**`_`, not a space or a transliteration.** `_` shows the operator that a
character was there, and two words stay one name. A transliteration (`ä`
to `a`) needs Unicode normalization in the script engine, and covers only
a part of the characters. Whitespace (a tab, a line feed, a no-break
space) becomes a space before the `_` rule, so it does not show as `_`.

**One guard in `note()`.** Each comment of these posts goes through
`note()`, so text that a later change writes without `clean()` still holds
no real-time character. The post's own texts hold none, so the guard
changes no golden.

**Considered and dropped.**
- One shared helper in the prelude (`crates/post/src/post/js_host.rs`,
  `commentText()`): it serves each dialect, and a `?` or a non-ASCII
  substitute is a Grbl rule. Each post keeps its own cleaner, as the
  fixes of #5421 and #5443 did.
- `tinyg.cps`: TinyG is not a Grbl-protocol control, and this change does
  not check if TinyG reads `?` inside a comment. Not changed here.
- A removal without a space: `a~b!c` would post as `abc`; the other
  delimiters already become a space.

**Cost to change.** One function and three call sites in each of six
posts.
