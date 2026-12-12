# Code structure and conventions (read this instead of the code)

Goal: an AI (or human) can change one thing by reading **one module header + one file**, never the whole tree. Every module starts with a `//!` header (what it is, what it owns, entry points, what it must not do). `docs/CODE_MAP.md` is generated from those headers (`just code-map`); read it first, then open only the files it points to.

## Layers (dependency direction: top may use bottom, never the reverse)
```
desktop::screens      one folder per screen: render + screen-local state + screen-local actions
desktop::actions      app-level mutations on shared state (set field, create issue, undo, ...)
desktop::state        plain data: the Tracklet root state split into sub-structs (no rendering, no gpui elements)
desktop::services     side-effect adapters: api_client, attachments upload, notifications, persistence of prefs
desktop::harness      dev/test only: capture, record, bench, fixtures, frame stats (never imported by screens)
ui::components        stateless/presentational widgets (one file per component or tight family)
ui::input             text/rich-text editing widgets
ui::{theme,motion,assets}  tokens and embedded assets
model / protocol / sync_client   domain and sync (do not touch for UI work)
```
Rules:
1. **ui knows nothing about Tracklet entities** (no issues, teams). Props in, events out. Anything that needs `Tracklet`/lookup data belongs in `desktop::screens::<screen>` (screen-specific) or `desktop::screens::shared` (reused by 2+ screens).
2. **State is data, render is a pure function of state.** State structs live in `state/` or `screens/<name>/state.rs`; no gpui `div()` there. Rendering reads state and returns `AnyElement`. Mutations live in `actions/` or `screens/<name>/actions.rs`.
3. **One screen = one folder** `screens/<name>/` with `mod.rs` (public surface + `render_<name>`), `state.rs`, `actions.rs`, `parts/` (render helpers private to the screen), `tests.rs`. Max ~500 lines per file; split by concern, not by size alone.
4. **No cross-screen imports.** Screens talk through `Tracklet` state/actions or `screens::shared`. If two screens need it, move it to `shared` or `ui::components`.
5. **Tokens only**: no hex colours, raw durations (see `scripts/lint_tokens.sh`). Sizes come from `ui::metrics` where one exists.

## Naming
- Render functions: `render_<thing>(…) -> AnyElement` (free fn or `impl Tracklet` method named `render_<thing>`). Never `build_`, `make_`, `view`, `draw`.
- Event/action methods on `Tracklet`: `<verb>_<noun>` imperative (`open_issue`, `set_issue_status`, `toggle_filter_menu`, `archive_selected`). Handlers wired to gpui actions: `on_<action>` (e.g. `on_open_palette`).
- State structs `<Screen>State` (`InboxState`, `SettingsState`); enums for modes `<Screen><Thing>` (`MyIssuesTab`). Fields describe data, not UI (`selected_issue`, not `blue_row`).
- Components: `PascalCase` builder struct or `snake_case` fn returning `impl IntoElement` with doc comment listing **states** (rest/hover/pressed/focus/selected/disabled) and props. File name = component name.
- Fixtures: `fixture::<scene>()` one file per scene under `harness/fixtures/`.
- Test names: `<unit>_<expected behaviour>`.

## Documentation
- `//!` header on every file: purpose (1 line), owns, entry points, depends-on, not-allowed.
- Public fn/struct: 1-line doc. Non-obvious invariants: a `// Invariant:` comment.
- `docs/CODE_MAP.md` (generated): module tree with each header's first line and entry points. `just code-map` regenerates; `just lint` fails when stale.
- `AGENTS.md` (root): 20-line quick start for AI agents: where things are, how to run captures/tests, rules above in short form.

## Size and structure lint
`scripts/lint_structure.sh` (part of `just lint`): fails on `.rs` files over 600 lines in `crates/desktop` and `crates/ui` (exceptions listed in the script with a reason), on `*_parts.rs` / `misc` / `utils` module names, and on missing `//!` headers.

## Server (backend crates)

Crates: `model` <- `sync_server` <- `server` <- `worker` (a crate never uses one to its right, checked). Layers inside `server`: routes (thin handlers) call use cases, use cases call the permission module and the database access; the other way round is not allowed.

Rules, checked by `scripts/lint_server_structure.sh` and `scripts/lint_server_layers.py` (part of `scripts/lint_structure.sh`) where marked:
1. A Rust file has at most 600 lines, tests included. *(checked)* The files still over it are listed with a ceiling in `scripts/structure_exceptions.txt`; a listed file may not grow, a file that fits again leaves the list, and no file joins it.
2. A module owns one subject, said in its `//!` header (what it owns, what it must not do). No module named `misc`, `utils`, `util`, `helpers` or `*_parts`. *(names checked)*
3. A function has at most about 100 lines and 7 parameters (clippy's `too_many_arguments` is on); split long ones into named steps.
4. Handlers read the request, call one use case and build the answer: no business rules and no SQL in them: queries live in a `store` module. *(SQL checked, with the store's side: a `store` knows nothing about routes)*
5. Who may do what is decided in the permission modules (`server/src/authz.rs` for roles and token scopes, `sync_server/src/authz.rs` for rows), never by a role comparison in a handler. *(checked: no role test outside `authz.rs`)*
6. Settings are read in `config/` only, one file per subject; the rest of the code receives them from `Config`.
7. A refactor moves code and changes no behaviour: its tests are moved, not edited.

## Keyboard routing

- Every focused text-editing element carries key context `TextInput` (`RichText` too for the rich editor); `ui::TextInput` sets it, hosts need nothing extra.
- Every non-modifier shortcut in `crates/desktop/keymap.default.json` (letters, digits, `/ ? [`, G-chords, Space, Enter, Backspace, arrows) lives in a context guarded with `!TextInput` (`IssueList && !TextInput`, `IssueDetail && !TextInput`, `Tracklet && !TextInput && !FxMenu && !FxPeek`). Modifier shortcuts (Cmd-K, Cmd-[ ...) may stay unguarded; Cmd-Z is guarded so inputs undo their own text.
- Action menus (any popover listing choices) are `ui::nav_menu`: it takes focus while open, drives one cursor from keys and pointer (Up / Down / Home / End / Enter / Esc / Right / Left, row shortcut keys), swallows every other bare key through a keystroke interceptor (so they work inside any key context), and hands focus back. Do not hand-roll `on_click` rows in an `anchored_popover`.
- Custom key-handler popups that are not `TextInput`s (filter/display menu, peek) set their own context (`FxMenu`, `FxPeek`) and are excluded from the global bare-key bindings the same way.
- Esc inside an input emits `TextInputEvent::Cancel`; the host closes or clears and moves focus back to the list. Dialogs closed without a `Window` are covered by `release_orphan_focus` (root render).
- `tests/typing_tests.rs` types `sapledrjkgxv/?[]cC1 ` into every host through its real opener and asserts verbatim text, no side effects and Esc behaviour; a lint test fails on any unguarded printable binding. Add new hosts to its `typing_hosts!` list.

## Controls and accessibility

Interactive controls are built on `gpui-base` inside `crates/ui` (ADR 0019). Screens use the component functions (`button`, `icon_btn`, `check_box`, `toggle`, `segmented_bar` + `segment`, `tab_button`), not a clickable `div`, whenever one fits. A control is done when:

- it has a role and a name (icon buttons: `.tooltip_with_shortcut` or `.accessibility_label`);
- it reports its state (checked, selected) and, when disabled, is announced as disabled, takes no click and leaves the tab order;
- it works from the keyboard (Tab reaches it, Enter / Space activate, arrows inside a tab list) and shows the focus ring for keyboard focus only;
- it honours reduced motion;
- a test reads it through `ui::a11y` (`controls`, `named`) and presses keys down *and* up (GPUI activates on release).

Every element with a click handler says what it is: a component that sets its role, or `ui::Pressable` (`.pressable(name)`, `_selected`, `_toggled`); a click catcher read elsewhere is `.silent()`. `just check-ids` fails on one that is neither.

Scroll areas end with `.with_scrollbar()` (`.with_scrollbar_for(&handle)` when the screen keeps the handle).

Menus: use `ui::nav_menu` (name the menu, `.label(..)` every row, `.checked` / `.choice` for rows that are on). A list or menu a screen draws itself says what it is with `ui::list_box` / `list_option` / `menu_entry`; `aria_active_descendant` only works on a descendant of the element that has the keyboard (a popover is not a descendant of its opener).

Use `.on_change(ui::changed(cx, |view: &mut V, value, window, cx| ..))` for checkboxes and switches. To see what macOS itself reads from a screen: `tracklet --capture out.png --route <r> --accessibility tree.txt` (offscreen; the last line says which element a screen reader is on).

## The browser build

`crates/desktop` and `crates/ui` also build for wasm32 (ADR 0020; `scripts/web_build.sh check`
type-checks it). Several things compile there and panic when they run:

- use `web_time::Instant`, never `std::time::Instant` or `SystemTime`, and never subtract from
  `Instant::now()` (the clock starts when the page loads);
- no `std::thread`, no temporary directory, no blocking channel;
- files the app keeps go through `platform::fs`; network requests through `platform` / `api_client::rt`;
- only bundled fonts exist: name `ui::FONT_UI` / `ui::FONT_MONO`;
- a right-click handler calls `ui::claim_right_click()` (or opens through `open_context_menu` /
  `open_entity_menu`, which do), else the browser's menu opens over the app's.

