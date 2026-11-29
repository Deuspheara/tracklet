# ADR 0019: `gpui-base` under our components

Status: accepted (pilot done; see "Result of the pilot")

## Context

The component library (`crates/ui`) drew controls from plain `div`s. No element declared an
accessibility role or name, a disabled control still took clicks and Tab, and behaviour such as
roving focus was written by hand. GPUI Kit publishes its behaviour layer, `gpui-base`
(Apache-2.0), without a visual style: activation, focus, keyboard, accessibility, motion. It pins
`gpui-pre =0.3.14`, the GPUI we build on. ADR 0009 had set aside "a component crate" because it
would couple us to its GPUI version.

## Decision

- Depend on `gpui-base =0.11.0` (exact pin) instead of copying its source, so upstream fixes keep
  arriving. Copy a file into `crates/ui` only when its behaviour must change, keeping its notice.
  The styled `gpui-component` layer is not used.
- Only `crates/ui` names it (`scripts/lint_structure.sh`). Screens call our component functions;
  where one returns a foundation control (`button` -> `ui::Button`, `toggle` -> `ui::Switch`, ...)
  the type is re-exported from `ui`.
- `ui::init` calls `gpui_base::init`; `ui::set_theme` sets our theme and projects its colours and
  radii onto the foundation's semantic tokens (caret, selection, ring, scrollbars). Every theme
  change goes through it.
- `ui::changed` adapts a view method to a control's `on_change`.
- Accessibility is tested with the foundation's observation of real accessibility nodes
  (`ui::a11y`, feature `test-support`), not a second description of state.
- The bundle ships the licence (`packaging/licenses/`).

## Risks

`gpui-pre` and GPUI Kit are published by one person. Both are below 1.0 and release weekly. We pin
exact versions and review each upgrade; vendoring is the way out. When Zed releases GPUI from its
own repository, we can move only once `gpui-base` does (the types must be the same crate).

## Result of the pilot

Buttons, icon buttons, the form checkbox, the switch, segmented controls and header tabs.

Measured on the same Mac, release builds, before and after:

| | before | after |
|---|---|---|
| 448 captures (all routes and states, light and dark) | | identical, pixel for pixel |
| Binary size | 47.55 MB | 48.60 MB (+1.04 MB, 2.2 %) |
| One offscreen capture, wall time (7 runs) | 1.71 to 1.86 s | 1.68 to 1.79 s |
| 10k-issue scroll, frame p50 / p95 / p99 | 1.97 / 2.38 / 3.45 ms | 1.99 / 2.40 / 3.87 ms (one run each) |
| Frames over 8.4 ms | 0 | 0 |

The lock file grew by 37 packages. macOS reads the converted controls (offscreen check,
`--accessibility`): switches as check boxes with their value, tabs as radio buttons with the
chosen one, icon buttons by name. Nobody has tried VoiceOver on them yet.

Recommendation: **go** (the owner confirms after trying VoiceOver), with these findings:

- The controls are API compatible: screens changed little (`on_change` for switches and
  checkboxes, an id for each segmented control, names for icon buttons without a tooltip).
- The foundation sets its own line height and centring; wrappers restore ours.
- `Tab` outside a `Tabs` list is only focusable through our ring helper; the header tab rows are
  not yet one tab list.
- Activation happens on key release; tests must send both.
- Most clickable things (sidebar and list rows, property chips, menu rows) are still plain
  `div`s, and macOS sees only what has been converted: the issue list screen exposes its three
  tabs and nothing else. Screens have about 350 click handlers against about 150 uses of the
  converted components.

## Overlays (TRK-77)

- Dialogs: cards and the shared modal are read as `Dialog` / `AlertDialog` with a name (and the
  question of a confirmation). `ui::focus_trap` now takes the keyboard in when it opens, keeps it
  there even when nothing inside is a tab stop, and Escape closes every dialog.
- Kept ours, not `gpui-base`'s `Dialog`: its open state, host, backdrop and keys would replace our
  state-driven overlays and exit animations for the same semantics.
- Kept our anchored popover (window fitting with tests) and tooltips (the shortcut chip, group
  delay); a tooltip's words are the control's name already. No hover card yet.

## Menus and lists (TRK-78)

- `nav_menu` (kept ours; it already has type-ahead, Home / End, shortcuts, focus restore) is read
  as a named menu. Rows are menu items, check boxes or radio buttons, say when they are disabled,
  and the cursor's row is the one announced. `ui::NavItem::label` is the name and is required;
  `nav_menu` takes the menu's name.
- Pickers, the command menu and the emoji picker are named lists of options; filter and context
  menus are named menus (submenus nested under the row's name); the select trigger is a combo box.
- GPUI points assistive technology at a row only from an ancestor that has the keyboard, and a
  popover is not inside the layer that opened it. So the menu panel of the active level takes the
  focus itself.
- In a list filtered by a text field (pickers, command menu, emoji) the field has the keyboard
  and GPUI can neither point at the highlighted row from there nor offer a live region
  (`gpui-component`'s command menu has the same shape). The row is therefore spoken with the
  system announcement as it changes (`ui::announce_choice`), as are the calendar's days.
- `gpui-base` keeps its disabled-node wrapper private: copied to `ui` with its notice
  (`a11y_disabled.rs`).
- Pointer safety for submenus (`ui::heading_to`) is ours; neither upstream layer has it.

## Text fields (TRK-79)

Decision: keep our `TextInput` and port the behaviour it lacked. The rich editor (Loro marks,
blocks, slash and mention menus) is built into it, and `gpui-base`'s field owns its own text
(a rope, its undo, multiple cursors), so replacing ours would mean two editors.

| Behaviour | Ours before | `gpui-base` | Now |
|---|---|---|---|
| Input methods (marked text) | yes | yes | unchanged |
| Caret, selection, drag, clipboard, undo | yes | yes | unchanged |
| Double click word, triple click line, drag by unit | no | yes | added |
| Move by word | yes | yes | unchanged |
| Select / delete by word, to a line edge, to the ends | no | yes | added (macOS keys) |
| Role, name, value, text and caret for screen readers | no | yes | added (`a11y_text.rs` copied with its notice) |
| Character positions for screen readers | no | single line | not done |
| Blinking caret | no | yes | not done (with motion, TRK-82) |
| Right-click edit menu | no | yes | not done |
| Masking, multiple cursors, touch handles | no | yes | not needed |

## Readable text (TRK-80)

- Selection is `gpui-base`'s window-wide `TextSelection` (one layer in the root view); our
  `ui::read_text` element joins it, keeping our own text runs (its `SelectableText` takes
  highlights only, not fonts). `TextView` (markdown) is not used: our comments are Loro rich
  text, not markdown.
- Used for comments, the inbox and peek description, inbox comments and the latest project
  update. Mouse: drag, double click, triple click, Shift-click; Cmd-C copies one line per block,
  also while a field with nothing selected has the keyboard. A drag starting in a field stays in
  the field.
- Not done: selecting with the keyboard alone (upstream offers none), error messages, blank lines
  are left out of a copy, links in comments cannot be clicked (they could not before).

## Scrolling (TRK-81)

- Scroll areas get `gpui-base`'s `Scrollbar` through `ui::ScrollbarExt::with_scrollbar` (or
  `_for(handle)`), themed in `foundation`: hidden at rest, shown while the content moves or under
  the pointer, draggable. It adds no layout node: 446 of 448 captures are identical; the two that
  differ show a scrolled page with its bar.
- Horizontal areas keep their own hints (board `scroll_hint_x`, the timeline's thumb).
- Lists stay `gpui::list` (ADR 0011); `VirtualList` and scroll bounce are not used.
- 10k-issue scroll, release, five runs each, alternating, on a busy Mac: frame p50 about
  2.8 ms before and 2.9 ms after, p95 4.0 and 4.1, p99 4.7 and 4.5; no measurable cost.
- Not done: resizable detail panels (the sidebar already resizes).

## Motion (TRK-82)

- Kept our helpers (`ui::motion`): they carry our durations, restart from the current value when
  interrupted, and have exit presence where the design wants it. `gpui-base`'s springs, stagger
  and presence add movements the motion tokens do not ask for (nothing longer than `SLOW`).
- One reduced-motion switch (`motion::follow_system`): our helpers, GPUI's `with_animation`, the
  switch and the scrollbar now give the same answer. It is read at start and again whenever the
  window comes back to the front; before, a change needed a restart (neither upstream follows it
  live on macOS).
- Added the blinking text caret (still under reduced motion and in captures).

## Remaining controls (TRK-83)

Behaviour ported into our components; `gpui-base`'s `Toast`, `Calendar` and `DatePicker` own
their state and would replace our stores for the same result.

- Toasts: a status with the message and a named button, said aloud (`ui::announce`, the macOS
  announcement: GPUI has no live region), and held while the pointer is on one.
- Progress bars and rings: progress indicators with their percentage.
- Calendar: a grid called by the month, days called by their date; the date picker's presets are
  buttons. Dates can already be typed there.
- Section headers of cycles and insights say whether they are open.
- Not done: keyboard focus on those headers (with rows and cards, TRK-86), avatars' names
  (TRK-86). Calendar days are spoken as the arrow keys move (see Menus).
