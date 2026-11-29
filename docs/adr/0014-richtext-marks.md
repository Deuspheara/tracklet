# ADR 0014: Rich text as Loro marks (inline marks + line-level `block` marks)

**Status:** accepted (extends ADR 0004)

## Context
Descriptions and comment bodies are Loro text containers synced as incremental update bytes. We need bold, italic, strike, inline code, links, headings 1-3, bullet/numbered/check lists, quotes, code blocks, @mentions, per-editor undo, and none of it may change the sync protocol: marks must merge commutatively like text.

## Decision
- **One `LoroText` (key `text`) per field.** Newlines separate hard lines; there is no tree of block nodes.
- **Inline marks** are Loro marks: `bold`, `italic`, `strike`, `code` (value `true`, expand `After`, so typing at the end of a styled run continues it), `link` (value = URL, expand `None`), `mention` (value `u:<uuid>` or `i:<uuid>`, expand `None`, covers the visible `@Name` / `ENG-12` text).
- **Block formatting is a line-level mark** `block` (value `h1|h2|h3|ul|ol|todo|done|quote|code`, absent = paragraph, expand `None`) covering the whole line *including its trailing newline*. A line's block is the `block` attribute of its first character (its newline for an empty line). Rejected alternatives: Quill-style attribute on the newline only (a trailing empty line has no newline to carry it, and splitting a line would drop it), a separate list of block nodes (concurrent line splits would need our own merge rules).
- **Normalisation.** After every local edit the editor re-marks the touched lines: lines created by Enter inherit the block (headings continue as paragraphs, `done` as `todo`), joined lines take the first line's block. Two replicas that normalise the same edit write the same value, and `block` is last-writer-wins per character span, so concurrent block changes converge (property tests in `crates/model/src/tests.rs`).
- **Trailing empty line.** A final empty line has no character to hold a mark, so its block is kept locally (`RichDoc::tail`) and is persisted by the first character typed into it. Other clients see a plain empty line until then.
- **Style config** (expand type per key) is registered on every document we create (`configure_styles`), including the server's merge in `richtext::merge`, so all replicas agree. A key must never change expand type.
- **Undo** is `loro::UndoManager` inside `RichDoc`, one per open editor: it only reverts local ops and transforms over remote ones. Consecutive typing (inserts or deletes, < 800 ms apart) is grouped with `group_start/group_end`; format, block, newline and mention operations are their own steps. Undo/redo produce ordinary update bytes and flow through the same 150 ms flush.
- **Mentions** are marks, not text conventions: the committed value carries `u:<uuid>`/`i:<uuid>` spans. `richtext::new_mentions(old, new)` returns the mentions added by an update; notifications of kind `mention` are produced server-side (clients cannot insert notifications, authz denies it), see Consequences.
- **Markdown shortcuts** (`# `, `- `, `[] `, `1. `, `> `, three backticks, `**x**`, `*x*`, `` `x` ``, `~~x~~`) are pure functions in the model (`block_shortcut`, `inline_shortcut`) applied by the editor as normal edits plus marks, so they undo as one step.
- **Presence** reuses `Presence.cursor` (a char offset in the description) with `typing = true`; selection ranges are not sent.

## Consequences
- Old plain-text values are valid rich values (no marks, all paragraphs); the plain-text helpers (`to_plain`, `edit`, `merge`, server API) keep working and ignore marks.
- Block marks add one mark pair per formatted line; the documents are small, `RichDoc::layout` is recomputed per edit.
- The mention notification needs a small hook in `sync_server/src/engine.rs` (Comment insert and Issue description `LoroUpdate`): call `model::richtext::new_mentions(old, merged)` and `self.notify(user, NOTIF_MENTIONED, issue)` for `MentionKind::User` entries. That crate was out of scope for this change; the model API is ready.
- Rendering is in `ui::input` (per-line shaping, so headings can have their own size and line height); read-only comment bodies use `ui::rich_read`.
