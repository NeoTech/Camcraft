## #655 - The SolidCraft shell chrome (app bar, status band, window surface)

Step 5 of the SolidCraft look (decision 659 has the palette, the faces and
the contrast rule). This step adds the shell chrome. It reads the same
public sources as 659.

**Table rows.** `radius_window` is `radius_xl` (SolidCraft's window
surface) and `radius_menu` is `radius_md`. A theme file keeps its own
values. `theme.json.example` sets `radius_window` 10.

**Shell chrome.**

- The menu bar is SolidCraft's application bar: a dark band in both
  themes (`app_bar`), its titles in `app_bar_text`, a quiet hover
  (`app_bar_hover`) and open fill (`app_bar_tab_active`). The open fill
  is quiet on purpose: SolidCraft paints its own active tab chip on the
  bar with the same token (`ui-kit` `app_bar.rs` `tab_shape`, rev
  `93b055fe`), about 1.5:1 on the dark bar. The menu that opens below the
  title shows which menu is open (sn3ro's pre-check on #4245, finding 5:
  measured 1.16:1; kept as SolidCraft's value).
  `theme::app_bar(t)` gives these inks for the built-in tables; a theme file
  keeps the strip ground and its own text (the file format has no app bar
  keys; three more keys would pass its 64-entry colour cap).
- The page status banner is a slim band: a 3 px bar in the tone's ink left
  of the line, no box or card.
- Every window and dialog is built by CamCraft's one window component
  (`window_chrome::window` / `frame`, #4813). Its frame reads the visuals,
  and the skin gives the visuals SolidCraft's `Surface::Window` chrome: the
  panel fill, the `dialog_border` hairline, the `radius_xl` corner and
  `shell_shadow`. The menu takes SolidCraft's menu shadow
  (`skin::window_chrome`). The tool library takes the same frame and shadow.
- `Tokens::visuals()` gives windows the panel ground with a 1 px hairline,
  and SolidCraft's window and menu shadows.

**Deviation.** App bar inks and window shadows apply to the built-in tables
only; a theme file keeps CamCraft's behaviour.
