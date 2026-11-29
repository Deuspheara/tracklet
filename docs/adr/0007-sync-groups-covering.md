# ADR 0007: Groups, Covering actions and group snapshots

**Status:** accepted

## Context
Access must be enforced on push, catch-up, snapshots and batch loads, and membership changes must add/remove data on live clients.

## Decision
Groups: workspace, team, user (private), role (deterministic v5 id). Each model declares how its group derives from fields. Membership changes emit a `Covering` action (gained/lost) addressed to the affected user's private group. The session applies each Covering action exactly once (`covering_applied`), ships a `GroupSnapshot` for gained groups tagged with the Covering id, and sets a per-group floor so older actions are skipped. Clients install a snapshot only after the matching Covering action is applied (and only the latest gain's), replace the group's content, and persist a group as complete only after its snapshot. `Welcome` reconciles groups on every connect; a client that missed a Covering action in the log re-bootstraps. Clients with no history always bootstrap.

## Alternatives considered
Replaying the log with historical group sets (needs group history); re-sending everything on any change (wasteful).

## Consequences
Found and fixed by the simulation: reordered snapshots, snapshots duplicated via Range responses, gain→lose→gain in one packet, purge of rows hidden by pending deletes.
