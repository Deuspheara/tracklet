# ADR 0028: entitlements decide who may start agent runs

**Status:** accepted (2026-12-01). The first step of billing; there is no payment provider yet.

## Context

Agent runs call the model with the operator's API key. Anyone who can sign in to a server
(`SIGNUP_ALLOWED` and invitations decide who) can make a workspace and start runs there; the
per-workspace limits bound one workspace, not how many there are. Selling the feature needs a payment provider that is not set up. Until then only the accounts
the operator names may spend.

## Decision

- One server-only table, `billing_entitlements`: a row per paying account, saying who says so
  (`provider`), the plan and whether it includes agent runs. A request reads this row and nothing
  else. Nothing synced changes.
- A **provider** writes the rows. The only one is `mock` (`BILLING=mock`,
  `BILLING_MOCK_ACCOUNTS`): it grants the listed addresses' accounts when the server starts and
  when such an account is made, and removes accounts no longer listed at the next start.
- **Enforced** where the money is spent: starting a run, and before every request to the model
  (so a queued or waiting run of an account without the plan stops). The reason is shown through
  the existing "the agent is off" fields, so installed apps show it without an update.
- The entitlement belongs to the **account that starts the run**, not to the workspace: an invited
  teammate of a paying account cannot spend. Selling per workspace later means the rows gain a
  workspace and the check asks about both.
- `BILLING` unset limits nothing, so a self-hosted server behaves as before. A value that cannot
  be read stops the server instead of leaving spending open.

Agents connected over MCP or the public API use their own model and cost the server nothing: they
are not limited by a plan.

## Consequences

- The hosted server must set `BILLING=mock` and the list before this protects it; the server logs
  a warning when it has a model key and no billing.
- A real provider adds its webhooks and writes the same rows. Seats, read-only states and plan
  limits are not part of this step.
