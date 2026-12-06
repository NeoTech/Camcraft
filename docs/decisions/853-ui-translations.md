## #853 - Interface languages: English-keyed catalogues, a bundled CJK face, and the seams a translation rides

**Scope of this entry (Part 1, #4255).** This PR lands the language core and
its zh-CN data only. The bundled font, the View-door picker, the `prefs.json`
`language` key and the translated seams/snapshot described below belong to
Part 2 (#4256 / PR #4259) and Part 3 (planned); they are recorded here as the
shape of the whole pilot, not as files this PR adds.

**What was decided.** A pilot of the multi-language direction, one complete
language (Simplified Chinese) end to end:

- A new dependency-free crate, `camcraft-i18n`, holds `Lang`, the catalogue
  reader and the lookup (`tr`, `tr_in`, `count`, `set_lang`,
  `init_from_env`, `missing`, `report`). The crate has no runtime dependency:
  it is a leaf, and no other crate in this PR depends on it. Part 2 makes
  `camcraft-ui` depend on `camcraft-i18n` **directly** (`ui -> i18n`);
  `camcraft-app` does not depend on `camcraft-i18n`. The graph stays acyclic.

**Part 2 inter-crate dependency decision (#4259).** `crates/ui/Cargo.toml`
adds `camcraft-i18n = { workspace = true }`. The exact imported items are
`Lang` (the descriptor and `Lang::ALL` for the picker rows), `lang` (the
language in force, read by the font seam and the frame edge), `set_lang`
(a live pick), `init_from_env` (startup's `CAMCRAFT_LANG` / locale read),
`env_override` (a one-run override must refuse a pick and must not be written
back), and the `#[doc(hidden)]` test seams `init_from_reader` (pose an
override without touching the process environment), `state_for_test` and
`restore_for_test` (a `Drop` guard that leaves neither thread-local global
dirty for the next test). All are re-exported from the one dependency-free
crate; none drags in a new edge. They cannot be passed in from the caller: the language is a singleton
seam - shell, ribbon, settings and the font installer must all see the same
value - and a CLI/env read happens inside startup, before the surface exists
to hand it in. A thread-local current language (one per window thread) is the smallest
shape that gives every seam one truth without threading a parameter through
every draw call. The dependency edge is `ui -> i18n` only: `camcraft-app`
stores the `language` tag as text and never links the crate. A change in
`camcraft-i18n` therefore rebuilds `camcraft-ui` only (it has no other
dependents in the workspace); a change in `camcraft-ui` rebuilds nothing in
`i18n`. The alternative - a `tr` callback passed into the UI from the app -
was dropped: it would put the catalogue behind the app and make the font seam
reach across two crates for a value it needs every frame.
- **English is the key.** A catalogue line is `"English source" = "translation"`,
  so a miss shows the English string (never a key, never a blank), and a
  rewording in the source degrades to English until a translator follows it.
  Transported CL/G-code/project text never passes through the lookup.
- The catalogue is `assets/i18n/zh-CN.toml` (3 638 pairs), checked without a
  build by `scripts/i18n/check.py`, with a translator's guide beside it.
- The language follows the system locale on first start (`LC_ALL`, then
  `LC_MESSAGES`, then `LANG`). The View door's **Language** list and the
  Settings > Appearance picker are generated from `Lang::ALL` (English and
  简体中文); "follow the system" is the *absent-key default*, not a picker row
  - a pick writes a BCP 47 tag to `prefs.json`'s `language` beside the theme,
  and no tag means the system locale decides again on the next start.
  `CAMCRAFT_LANG` (BCP 47: `zh`, `zh-CN`, `zh_Hans`) overrides both for that
  run and is never written back. The picker adds rows to an existing painted door rather than a
  new ribbon cell, so the English window's pixels do not move. English
  installs no font and translates no string, so it is byte-identical to
  before.
- A translated language installs `NotoSansSC-Regular-Subset.ttf` (Noto Sans
  SC 400, OFL 1.1) first in `Proportional`, so Latin, digits and hanzi in one
  label share one face and one line height. The subset is GB2312 plus
  punctuation: 8 090 code points, 2.3 MB, reproducible from the upstream
  variable font with `scripts/fonts/subset_sc.py`.
- Translation happens at five seams, not at 4 600 call sites: the property
  grid (`label_cell`, `group`, `action_bar`), the model tree (`t_row`), the
  ribbon (`text_of`, `caption`, dropdown rows, machine tabs), the operation
  tabs, and a handful of page details.

**Why.**

- The maintainer's goal in #853 starts with "English as the source and
  fallback". English-as-key is the smallest shape that keeps that promise
  and needs no dependency, against #853's own warning that the mechanism
  "adds a dependency, so it needs a decision". If the maintainer prefers
  Fluent, only `crates/i18n` changes: every call site already says `tr`.
- The seams are where nearly every label funnels, so a five-file change
  covers the ribbon, the tree, every property page and its footer. The
  remaining work (hints, status line, app refusals, panel titles) is listed
  in `docs/I18N.md` rather than half-done.
- Layout: the worry was that Chinese would break the fixed ribbon cells. The
  measurement says otherwise - at 11 px the English operation captions
  already overflow the 74 px cell in 13 of 42 cases (`Multi-Axis Contour`
  = 101 px), while their Chinese translations measure 33-55 px. Two tests
  pin it: every translated ribbon caption fits the cell, and the translated
  set is narrower in aggregate than the English one. The snapshot
  `tests/snapshots/egui_app_zh.png` shows the whole window in Chinese.

**What was considered and dropped.**

- Rewriting call sites to symbolic keys (`ribbon.save`): every string would
  need a name, and a missing one would show a key. Dropped for this pilot.
- A separate languages page or a new ribbon cell: the door already exists and
  is where panel/view choices live; a new cell would move the English ribbon's
  pixels for every user, including those who never change language.
- Shipping the full Noto Sans SC (16 MB) or the whole CJK TTC: the subset
  carries every shipped string, which a test proves by reading the TTF
  `cmap`; a rare hanzi outside GB2312 falls back to a box like any missing
  glyph in any app.
- Translating the app's refusal and diagnostic sentences now: #853 requires
  each to keep a stable name or code so issue reports and tests still match,
  which is its own change.

**Cost to change later.** The catalogue format and the lookup live in
`crates/i18n`; swapping them for Fluent replaces that crate and keeps every
`tr` call site. Adding a language is a row in the `crates/i18n` `REGISTRY`, a
catalogue file and, if the script is not covered, one font; `ALL`, locale
parsing, the cache and the picker all read that row, with no call-site change.
The seams are ordinary functions, so widening the translated surface is
additive.
