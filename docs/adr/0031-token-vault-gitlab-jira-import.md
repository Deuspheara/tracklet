# ADR 0031: a token vault, GitLab on the registry, and a Jira import

**Status:** accepted (2026-12-02). Phase 4 of the connectors plan. Builds on
[ADR 0030](0030-connector-registry.md) (the registry, `Connect`/`SyncSource`/`Webhook`/`Write`,
appliers, `team_resources`, the generic connection screens) and keeps
[ADR 0024](0024-api-contract-installed-apps.md): `/api/web` and `/api/v1` only grow.

## Context

GitHub connects as an installed app and keeps no token: the server signs a short-lived one when it
needs it. GitLab has no such thing on gitlab.com's free plan: a person signs in with OAuth and
GitLab hands back an access token (two hours) and a refresh token (rotated at each use). Those
must be kept somewhere, safely, for as long as the connection lives. Slack, Sentry and the vendor
tools of phases 5 and 7 will keep tokens the same way.

GitLab's links cannot go in `GitLink`: its rows are checked to point at `https://github.com`, and
synced models do not change (`model/src/compat.rs`). Jira is where most teams come from: it is an
import, not a connection.

Constraints: the released Mac app (0.2.0-beta.1) keeps syncing and managing GitHub; phones need
nothing; every current address answers as before.

## Decision

### 1. The token vault (`server::vault`)

**What it holds.** One row per connection that keeps tokens, in a server-only table
`connector_tokens` (migration 0021): `connection_id` (primary key, `REFERENCES connections ON
DELETE CASCADE`), `key_version`, `nonce`, `sealed`, `expires_at` (of the access token, in the
clear, to know when to refresh without opening it), `refreshed_at`, `created_at`. Nothing else
about a token is stored anywhere: not in `connections`, not in `connector_events`, not in logs.

**Encryption.** AES-256-GCM (aws-lc-rs), a fresh random 96-bit nonce for every seal. The sealed
plaintext is a small JSON object `{access, refresh}`. The associated data binds a sealed value to
its row: `tracklet-vault/1`, the connection id, the provider and the key version, each
length-prefixed, so a sealed value copied to
another connection, another provider or relabelled with another key version does not open.

**Its own versioned key.** `TOKEN_VAULT_KEYS`, a new setting read only from the server's
environment, never committed (the example file names it with no value): a comma-separated list of
`<version>:<base64 of 32 random bytes>`, for example `2:…,1:…`, read from the file named by
`TOKEN_VAULT_KEYS_FILE` (a root-only file mounted into the server and worker as a secret, so it is
neither in `.env`, which `pull_backups.sh` copies, nor in `docker inspect`), or from the variable
itself for development. The highest version seals; every listed version opens. Rotation: add a new version, restart; each token is sealed again under the
newest key when it is refreshed (under the row's lock, never on a plain read, which could write
back a refresh token already spent), and `server --vault-reseal` seals every row again at once
under the same lock, after which the old version can be removed. The server refuses to start when
a version or a key repeats or a key is not 32 bytes. A row sealed under a version no longer listed
does not stop the server: its connection is marked "sign in again" and the operator is told. The key
is independent of `SECRET_KEY` (which derives webhook secrets): learning one gives nothing of the
other. Without `TOKEN_VAULT_KEYS`, connectors that keep tokens are known but not configured (like
GitHub without its app): their connect button says what the server lacks.

**Apart from database backups.** The backup job dumps the database without the rows of
`connector_tokens` (`pg_dump --exclude-table-data`), so no backup, and no copy pulled to another
machine, holds a token, sealed or not. After a restore those connections show as needing a new
sign-in; nothing else is lost. The key itself is in the server's environment only.

**Reading and refreshing.** A connector never sees the table: it asks the server's vault through a
trait of `connectors` (`TokenStore`): `read(connection)` and `refresh(connection, stale, how)`.
Every write bumps the row's `generation`. `refresh` runs in one transaction that
takes the connection's advisory lock with `lock_timeout` and `statement_timeout` set above the
provider call's own timeout: if the stored generation is no longer the one the caller read,
someone else refreshed already and that pair is returned; otherwise the connector's refresh call
is made, the new pair sealed and stored, and the transaction commits. A waiter that times out
reads again instead of refreshing. So two replicas or the worker never spend the same rotating refresh token
twice. Tokens are refreshed five minutes before they expire, and once more when the provider
refuses one early. A refresh the provider refuses (`invalid_grant`) means the grant is gone: the
tokens are erased and the connection marked revoked ("connect again"); when it follows a refresh
whose commit failed, it is logged as lost in flight. The vault reads a row only for a connection
of the provider asking (`provider` checked in the query), through a handle bound to one connection.

**Never through Temporal.** Tokens and import credentials never cross a workflow or activity
boundary or the outbox: activities carry connection ids, and the connector reads the vault itself
inside the activity. Temporal's own databases are backed up, so anything crossing would land in
backups. The Jira import runs as an in-process server task, not a workflow.

**Never shown.** Tokens live in a `Secret` type whose `Debug` prints `[redacted]`, which has no
`Display` or `Serialize`; no API answer carries a token or any part of it; provider error bodies
are not copied into errors or logs (only the status). Connection answers say whether tokens are
held (`tokens: true`) and when they expire, nothing more.

**Erased.** On disconnect: the provider is asked to revoke both tokens (a token it already refuses
counts as revoked), then the connection row is deleted and its tokens with it. On account erasure
(`erase`): every connection the person made is released as on disconnect (hooks removed and
tokens revoked at the provider, both best effort), its tokens deleted, and the connection marked
revoked ("the person who connected it was removed"). Reconnecting an account sets who connected
it to the person who just signed in; a sign-in whose account is already connected to another
workspace has its new tokens revoked at once rather than dropped. When the person who connected is no longer a
member of the workspace (members are removed through the sync engine, which calls no provider),
the next sync or delivery finds it, erases the tokens and marks the
connection revoked the same way: a token belongs to the person who granted it and only works for
the workspace while they are in it. A connection's tokens are only ever read for that
connection's workspace.

### 2. OAuth sign-in for GitLab

- **One OAuth application per server**, registered by the operator at the GitLab instance the
  server is set up for: `GITLAB_URL` (default `https://gitlab.com`), `GITLAB_CLIENT_ID`,
  `GITLAB_CLIENT_SECRET`. The hosted server uses gitlab.com. A self-managed GitLab is served by a
  Tracklet server set up for it, with its own application; the address comes from the operator,
  not from a member, so it is not put through the private-address check (a self-hoster's GitLab is
  often on their own network). Self-managed instances typed in per workspace are not done here
  (see "Not done here").
- **Authorization code with PKCE (S256) and `state`.** `state` is today's connect value: random,
  stored hashed, ten minutes, once, bound to the person and the connector, checked before anything
  else. The PKCE verifier is 32 random bytes kept in the same `connect_states` row (migration
  0021) and deleted with it; the code is useless to whoever intercepts it without the verifier. An
  error the provider sends back is shown as a fixed sentence, never its own words. The token answer
  must be a bearer token; its expiry is counted on the server's clock. The `redirect_uri` is fixed (`{PUBLIC_URL}/api/web/integrations/gitlab/callback`)
  and sent at both steps.
- **Scope `api`.** GitLab has no narrower scope that can create project webhooks, and webhooks
  are what makes links appear within seconds. The connect screen says that the access is the
  person's GitLab access and is used only to read merge requests and pushes and to add and remove
  Tracklet's own webhooks.
- **Who.** After the exchange the server asks GitLab who the token belongs to (`GET /user`). The
  connection's id at the provider is the instance's host and that user's numeric id
(`gitlab.com:123`), so ids of two instances never meet. One GitLab account connects one
  workspace at a time (the existing unique `(provider, external_id)`), like a GitHub installation.

### 3. GitLab as a registry connector (`connectors::gitlab`)

A description, three abilities (connect, sync, webhook; no writes yet), and the server's
code-links applier:

- **Resources:** the projects the person can maintain (`min_access_level=40`, needed for
  webhooks), named by their path (`group/sub/project`); per-team choice as for repositories.
- **Sync:** merge requests updated after the cursor, oldest first, a bounded number of pages; a
  cheap check asks for one. Reconciliation runs exactly as for GitHub (ADR 0030's schedule).
- **Webhooks:** project webhooks (group webhooks need a paid GitLab plan; checked 2026-12-02).
  Each reconciliation makes sure every project read has exactly one Tracklet hook for this
  connection (merge request and push events, TLS verification on) at
  `{WEBHOOK_PUBLIC_URL or PUBLIC_URL}/webhooks/connectors/gitlab?c=<connection id>`: a missing or
  disabled one is added again, and hooks of older Tracklet connections on that project are removed.
  Each hook has two secrets derived independently, with distinct labels and length-prefixed
  fields, from `SECRET_KEY`, the Tracklet connection id (new at every connect, so a hook left
  behind by an earlier connection never verifies again) and the project id: a token, which GitLab
  sends back in `X-Gitlab-Token` and which is written `v1.<connection id>.<project id>.<hex>`, and a
  signing token (GitLab 19 and later), with which GitLab signs `id.timestamp.body` in
  `webhook-signature`. **A delivery must carry a valid signature** whose timestamp is at most five
  minutes old and one minute ahead, and a matching token, both compared in constant time; only a
  server set up with `GITLAB_UNSIGNED_HOOKS=1` (a self-managed GitLab older than 19) takes the
  token alone. The connection and project come from the token's own fields (digits and a uuid,
  bounded): nothing of the body is read before the check. Deliveries are then limited per
  connection; one for a connection that is unknown or revoked is answered `410 Gone`, so GitLab
  disables a hook nobody uses. On disconnect the connector removes its hooks and revokes the
  tokens, best effort: the connection is forgotten even when GitLab cannot be reached, as leftover
  hooks can no longer verify.
- **Failures:** only a refused refresh (`invalid_grant`) or a 401 that outlives one refresh ends
  the connection; a 403 or 404 on one project skips that project.
- **What it means for issues:** the same rules as GitHub. Merge requests and pushes are read into
  the same `PullRequest`/`Push` shapes (with their forge), named issues are found the same way
  (`refs`), and the same `Plan` decides links and moves, with the workspace's code-review rules
  (today stored as `github_team_rules`, now read by both connectors, and editable once either is
  connected). Link addresses are built from
  `GITLAB_URL`, the checked project path and number, never copied from a body. Draft, ready, merged, closed
  and from-a-fork behave as for GitHub. Pinned links, edits and late deliveries too.
- **Rate limits:** GitLab's 429 and `RateLimit-Reset` become `RateLimited`, as GitHub's do.
- **A stand-in:** `connectors::fake::gitlab` answers like GitLab (OAuth, user, projects, merge
  requests, hooks) for tests, with every check above exercised against it.

### 4. `ExternalLink`, a new appended model

GitLab's merge requests, branches and commits become `ExternalLink` rows: `GitLink`'s fields
plus `provider` (`"gitlab"`, later `"sentry"` …), appended at the end of `ALL_METAS`. Its kinds
and states are `GitLink`'s; later products add kinds. Written only by the server (clients are
refused, as for `GitLink`); ids derive from issue and source as `GitLink`'s do, with sources named
by provider so they never meet GitHub's; the address must be `https://`, without user name,
password or characters needing quotes. It follows its issue when the issue moves team, is
removed with it, and counts as issue activity, as `GitLink` does.

History: entries about such links use the field `external`, sent only to peers that know
`ExternalLink`, as `github` entries are only sent to peers that know `GitLink`. The actor of what
GitLab does is `connector_actor_id(ws, "gitlab")` (`github_actor_id` is the same function for
`github`), named "GitLab" in lists.

Older builds: the server never sends `ExternalLink` rows or `external` entries to a desktop built
before this phase, so it shows nothing of GitLab links and keeps syncing; phones read links from
the server's `code_links`, which now lists both kinds; web and new desktops show them next to
GitHub's.

### 5. Jira import

Through the existing import (`import::Bundle`, `plan`, `apply`: ids from the source's own ids,
so running it again adds only what is new):

- **Two ways in:** Jira's REST API with an Atlassian account email and API token (Jira Cloud) or a
  personal access token (Data Center), for one project; or a CSV file exported from Jira's issue
  search ("all fields"). No vault: the token is used for that run, in memory, and never stored,
  logged or returned.
- **The site's address is typed by a person**, so the server calls it only through the
  private-address check and pinned resolution of outgoing webhooks (HTTPS, public address, no
  redirects, no proxy), one pinned client per run, with timeouts and bounded answers. Outgoing
  webhooks' `WEBHOOK_ALLOW_PRIVATE` does not apply: a separate `IMPORT_ALLOW_PRIVATE` (off) does.
  Every address is built from the checked base; links in answers (`self`, `next`, avatars) are
  never followed; paging values are sent as encoded query values and a repeated one stops the run.
  Errors and the report carry statuses, never answer bodies.
- **What comes in:** the project as a team (its key), statuses by category (to do, in progress,
  done), issues with summary, description (as text), priority, labels, assignee, reporter,
  parent, due date, created date, comments; people as members without accounts. A run started
  from the apps never matches people to members by the email the source gives: an admin chooses
  the source, and it must not write in an existing member's name (the operator's `--import`
  still matches). At most 10,000 issues, 100 comments an issue and 100 KB a
  description in a run, and a time limit.
- **Admin-only web page**, signed in as oneself (no API keys, no OAuth grants: it creates members),
  under Settings → Import: start a run, then follow it (state, counts, the report). One run at a
  time per workspace (a partial unique index, so replicas agree), two on the server at once, ten
  starts an hour per person; a run still marked running an hour on (its server stopped) is
  marked failed when runs are next listed or started. Answers are read in chunks, 16 MB each and
  256 MB a run at most, and each page is turned into the import's shape as it arrives. A run is a server task recorded in a server-only table `import_runs` (who,
  when, source kind and project key, state, report), never the token.

### 6. Addresses

Added only:

| Address | |
|---|---|
| `POST /webhooks/connectors/gitlab` | ADR 0030's route, now with a connector behind it |
| `GET /api/web/integrations/gitlab/callback` | ADR 0030's route |
| `POST /api/web/workspaces/{ws}/imports/jira` | start a Jira import |
| `GET /api/web/workspaces/{ws}/imports/{run}`, `GET …/imports` | follow runs |

### 7. Web and desktop

GitLab appears on the existing Connections list and screen (no screen code of its own). On the
web, the generic screen of a code connector without a page of its own also shows the team rules
(the same as GitHub's). Issue pages show GitLab links beside GitHub's (`app!12`), and their
activity under GitLab's name. The Jira import is a section of the web's Import page, for admins;
the desktop has no import screen.

## Review taken in

An independent review of this design came before the code. Taken in: signatures required on
GitLab deliveries; the two hook secrets derived apart; the connection id in hook secrets so old
hooks die; resealing only under the lock, with a generation; nothing secret through Temporal; the
key read from a file; lock and statement timeouts; per-project failures no longer revoke;
disconnect best effort; `410` for unknown hooks; per-connection limits; headers to the webhook
check and nothing of the body before it; `created_by` on reconnect; instance in the account id;
hooks deduplicated and repaired; a separate private-address switch for imports; a stored random
PKCE verifier; length-prefixed associated data. Not taken: hooks only on projects a team chose
(the default is every project, and the per-team filter already keeps the rest from moving issues).

## Second review (of the code) taken in

A second independent review, of the diff, found no token leak and no verification bypass. Taken
in: every write of a connection's tokens (refresh, reconnect, revoke, release) holds the
connection's lock, and a refresh writes only over the generation it refreshed, so a refresh
cannot bring back tokens just erased or overwrite a reconnect's; a row that does not open is
revoked without waiting on a lock its caller holds; a connection the provider refuses is released
(tokens revoked at the provider and erased), not only marked; a hook of another workspace's
connection on the same project is left alone (only this connection's duplicates go); GitLab's
token is checked from the headers before a delivery's body is read; a revoked connection that is
connected again gets a new id; Jira answers are bounded as they stream, keys are checked, and a
repeated paging token stops the run; web-started imports do not match people by email.

## Consequences

- Slack, Sentry and vendor tools (phases 5 to 7) keep their tokens in this vault and their links
  in `ExternalLink`, with no new synced model.
- A restored backup asks every OAuth connection to sign in again.
- Losing `TOKEN_VAULT_KEYS` means the same; rotating it needs no downtime.

## Not done here

- Self-managed GitLab instances typed in per workspace (their own OAuth app per workspace, its
  secret in the vault, the address through the private-address check). The plan named it; it waits
  until someone asks, as one server per instance works today.
- Real accounts: the GitLab application on gitlab.com and test accounts on GitLab and Jira are
  the owner's to make; this phase is proven against stand-ins.
- The desktop's generic connection screen does not show the team rules; they are set on the web
  (or on the desktop's GitHub page when GitHub is connected).
- The import from a Jira full backup (XML), and Jira attachments.
