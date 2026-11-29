# ADR 0011: Variable-height virtualized issue list

Status: accepted. `uniform_list` forced group headers (38px) and rows (44px) to share one height, which made the list measurably looser than the reference. The issue list now uses GPUI's `list(ListState)` with per-item measured heights; `Tracklet::rebuild_items` calls `ListState::reset` and restores the logical scroll offset so sync updates do not move the viewport. View switches reset to the top. Risk: measuring costs more than uniform math at 10k items; mitigated with a 600px overdraw only and verified by `just bench-scroll` (to be added). Fallback if the scroll bench exceeds budget: revert to `uniform_list` with equal pitch and internal header padding.

## Measured (`just bench-scroll`, 10,000 issues, 600 scroll steps of 3 rows, offscreen)
Layout + paint (CPU, excludes GPU present) per frame: p50 3.2 ms, p95 4.2 ms, p99 5.3 ms, 0 of 512 recorded frames above the 8.4 ms (120 Hz) budget. Offscreen windows receive no display-link frames, so the bench draws explicitly and times each `Window::draw`. The ring buffer (`frames.rs`) also feeds the debug panel (p50/p95/p99 + slow count).
