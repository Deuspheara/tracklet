//! Workflow definitions: deterministic, no IO. A change to what a workflow does while runs of it
//! exist needs a patch (`ctx.patched`) or a new workflow type name, and a replay test.
//!
//! Parts: `sync` (one per connection), `agent` (one per run).
pub mod agent;
pub mod sync;
