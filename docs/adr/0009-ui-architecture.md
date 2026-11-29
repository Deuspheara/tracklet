# ADR 0009: Single GPUI entity over the pool, one apply per frame

**Status:** accepted

## Context
UI thread must not decode, sort big lists or touch IO.

## Decision
IO tasks decode frames and queue messages; a pump applies them to the core in one batch (≥4 ms apart), then updates live queries incrementally from pool change events. Lists use `uniform_list`. Text editing is a custom wrapped multi-line `TextInput`; description edits become Loro updates flushed after 150 ms idle. Keybindings are JSON (`keymap.default.json`, user override in the config dir) naming GPUI actions.

## Alternatives considered
A component crate (version coupling to pinned GPUI); Elm-style store (more indirection).

## Consequences
Switching views refills one live query on the UI thread (a ~10k-row sort). Rich-text *marks* (bold/italic/…) are not implemented in the editor yet (see STATUS).
