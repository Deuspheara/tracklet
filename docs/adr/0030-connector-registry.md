# ADR 0030: a connector registry, with GitHub moved onto it

**Status:** accepted (2026-12-02). Phase 3 of the connectors plan. Builds on the integrations
design (`crates/connectors`, `crates/server/src/integrations`) and keeps
[ADR 0024](0024-api-contract-installed-apps.md): `/api/web` only grows.

## Context

Connections to outside products were written for one product. `Integrations.github` was the only
gateway; eight queries named `'github'`; the connect flow, the app's webhook and the callback were
GitHub's routes; the web and desktop screens were GitHub's pages. GitLab, Slack and Sentry come
next (phases 4 and 5), each with a different sign-in, different abilities (Slack does not sync
repositories; Sentry does not write code links) and different settings per team.

Constraints: synced models do not change (`model/src/compat.rs`); every current address keeps
working (`/workspaces/{id}/integrations/github…`, `/webhooks/github-app`,
`/webhooks/github/{hook}`, `/workspaces/{id}/github/…`, `/api/web/integrations/github/callback`);
the released Mac app 0.2.0-beta.1 manages GitHub through those addresses and reads their answers
field by field; phones need nothing; today's GitHub tests pass unchanged.

## Decision

### A description per connector (`connectors::Description`)

Each connector says what it is, as data the screens draw from: its id (`github`), name, a line
of summary, how one signs in (an app installed on an account, or OAuth), its abilities, the events
its webhook stores, the resources it reads (singular and plural word, an address pattern to open
one, whether teams may choose among them), the server settings that turn it on, the hosts of its
links, and, when it has one, the page of its own that the generic screen links to (GitHub keeps
its page with the webhook, team rules and repositories).

`Provider` becomes a name (`Provider::Github` still reads the same in code), so a connector is
added without touching an enum that every match must follow.

### `ConnectorGateway` split by ability

`Connect` (begin, finish, disconnect, read what the browser brought back), `Sync` (streams,
check, changes, item), `Webhook` (verify, and what a verified event means: store it, revoke or
restore the connection, or ignore it) and `Write`. `ConnectorGateway` stays as the name of all
four together, implemented for any type that has them, so existing code and tests compile as
they were. A registered connector (`connectors::Registered`) holds its description and the
abilities it has, each optional; the description's list of abilities is computed from them, so
the two cannot disagree.

### The server: a registry in place of `Integrations.github`

`Integrations` holds the registered connectors by id. Each server-side entry also says how the
server applies what is read (GitHub: pull requests and pushes become code links; a connector
without an applier cannot be synced). Queries take the provider as a parameter: no `'github'` is
left in a query outside migrations. The routes take the connector from the address:

| Address | |
|---|---|
| `GET /workspaces/{id}/connectors` | new: every connector this server knows, with its description, whether it is configured, and how many connections the workspace has |
| `GET, POST connect, POST {c}/sync, DELETE {c}` under `/workspaces/{id}/integrations/{provider}` | the GitHub routes, now for any connector; `github` answers as before, with `connector` (the description) and `choices` added |
| `PUT /workspaces/{id}/integrations/{provider}/teams/{team}/resources` | new: a team's choice of resources |
| `GET /api/web/integrations/{provider}/callback` | the callback, for any connector |
| `POST /webhooks/connectors/{provider}` | new: the webhook of any connector with that ability; `/webhooks/github-app` stays GitHub's |

The connect value records its connector and only comes back through that connector's callback.
After connecting, the browser goes back to the connector's own page when it has one
(`/settings/github` for GitHub, as before), otherwise to `/settings/connections/{provider}`.

### Per-team choice of resources

A new server-only table, `team_resources` (migration 0020), holds for a team and a connector the
resources the team takes; a team with no row takes all of them, which is today's behaviour, so
nothing changes until someone chooses. For GitHub the resources are repositories: a pull request,
branch or commit of a repository a team did not choose neither links nor moves that team's issues,
whichever way it arrived (the app or the older per-repository webhook). Each connector's choices
are its own: the filter reads the choices of the connector the event came through. Names compare
without case, as GitHub's do. Choosing is for admins signed in as themselves, like the rest of the
page. An agent asked to link a pull request (`link_pr_to_issue`) is not filtered: it acts on a
person's explicit request and already ignored team rules; later deliveries still do not move that
team's issues.

### Screens

Web and desktop gain **Settings → Connections** (the list, from `GET /connectors`) and one
**connection screen** drawn from the description: connect, each connection's health and
resources, sync now when it syncs, disconnect, and each team's choice of resources. GitHub's
page stays, with its extra sections, and the generic screen links to it. Older desktops never ask
for the new address and keep their GitHub page.

### A stand-in connector

`connectors::standin` is a connector with no outside service: connecting succeeds at once with a
made-up account, it lists three resources, and it has no webhook or write. The server registers it
only when `CONNECTOR_STAND_IN=1` (tests, captures and trials; never set in production). It proves
that a connector appears on both screens, connects, lists resources and takes a per-team choice
with no screen code of its own.

## Consequences

- Adding GitLab (phase 4) is a description, a gateway and an applier; its screens exist.
- The token vault (phase 4) belongs to `Connect`: connectors that keep tokens will store them
  there, keyed by connection; GitHub still keeps none.
- Slack's channels and Sentry's projects are resources: the per-team choice already holds them.
- The released Mac app sees the same GitHub answers with fields added, and the same addresses.

## Not done here

- No connector besides GitHub and the stand-in is registered.
- The legacy per-repository webhook (`/webhooks/github/{hook}`) stays GitHub's own code: it has
  no connection row and is not a registry connector.
