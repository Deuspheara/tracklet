# ADR 0027: Tracklet as an OAuth 2.1 provider, REST hooks and a public `/api/v1`

**Status:** accepted (2026-12-01). Phase 1 of the connectors plan. Amends
[ADR 0024](0024-api-contract-installed-apps.md) (a second described API) and the outgoing
webhooks (`crates/server/src/outgoing`).

## Context

Automation platforms and AI assistants should connect by clicking "Connect", choosing a
workspace and agreeing to named permissions, not by pasting an API key. Their packages are
installed and cannot be upgraded with the server, so what they call must stay stable. Today:

- `sync_server::Scopes` is three booleans; `write` implies `read` and `comment`.
- Every bearer is a row of `api_tokens` (kinds `session`, `personal`, `agent`, `run`), found by
  the SHA-256 of the token, rate limited per token hash.
- Outgoing webhooks are registered by admins signed in as themselves, deliver only while their
  creator is an admin, and build one workspace view per webhook per tick.
- The change log (`sync_actions`) records the person behind a change, not the key.
- `/mcp` answers a missing token with a bare `WWW-Authenticate: Bearer`. Writes made over it
  with a key are not gated; only the agent tools (`/api/v1/ai/tools/*`) are.

Constraints: synced models do not change (`model/src/compat.rs`); `/api/web` only grows; every
current address keeps working, including API keys, `/mcp` with a key and the admin webhooks page.

## Decision

### Scopes are a set

`Scopes` becomes a small bit set (`READ`, `WRITE`, `COMMENT`, `WEBHOOKS`) with `has()`; parsing
keeps `write` ⇒ `read + comment` and `webhooks` ⇒ `read`, and ignores words it does not know.
Stored text is unchanged (`"read write comment"`), so existing tokens mean what they meant.
Every check site reads `has(Scope::…)`; the three public fields go away so none is missed.

### Grants and tokens

New server-only tables (`migrations/0017_oauth.sql`):

| Table | Holds |
|---|---|
| `oauth_clients` | `client_id`, how it was registered (`ours`, `metadata` for a Client ID Metadata Document, `dynamic`), name, the domain shown at consent, redirect addresses, the grant kind it gets, a secret hash for our confidential clients, when its document was fetched |
| `oauth_requests` | an authorization waiting for consent: client, redirect, PKCE challenge, scopes, `state`, `resource`; ten minutes, used once |
| `oauth_codes` | a code's hash, its request, the person, workspace and scopes chosen; sixty seconds, used once |
| `oauth_grants` | one per (client, person, workspace): kind `automation` or `assistant`, scopes, created, last used, revoked |
| `oauth_refresh` | a refresh token's hash, its grant and family, the token it replaced, when it was used |

Access tokens are rows of `api_tokens` with kind `oauth`, `grant_id` and `family_id` set, pinned
to the grant's workspace and living one hour. Settings' key list and key revocation keep to
`personal` and `agent`. The grant's id and kind are carried in `Authed`.

**Where an OAuth token is accepted** is decided once, when the bearer is resolved
(`Authed::from_request_parts` and the other callers of `authenticate`), from the method and path,
not by each route:

| Grant kind | Accepted |
|---|---|
| `automation` | `/api/v1/*`, `/mcp`, `/mcp/readonly` |
| `assistant` | `GET /api/v1/*`, `POST /api/v1/ai/tools/*`, `GET /api/v1/ai/calls/*`, `/mcp`, `/mcp/readonly` |

Everything else answers 403 to an OAuth token: the WebSocket and `/sync/*`, creating workspaces,
accepting or sending invitations, agents and keys, the admin routes, attachments, `/api/web`.
So no grant can mint a credential that outlives it, and an assistant cannot write around the gate.
Tests check the rule for each kind on the routes that mint credentials, the WebSocket, the admin
routes and writes (`state.rs`, `tests/oauth.rs`).

- **Refresh rotation in families.** A code starts a family; each refresh claims the old token
  atomically (`UPDATE … SET used_at = now() WHERE hash = $1 AND used_at IS NULL RETURNING`),
  issues a new pair in the same family and deletes the family's older access tokens, so one
  access token is live per family. A used token presented again within 30 seconds (two requests
  of one client racing) ends the pair issued from it and gets a new one, so at most one branch
  lives; later, it ends the whole family (its refresh and access tokens). A code used twice ends
  the family it started. A refresh token is bound to its client: another `client_id`, or a
  confidential client without its secret, is refused. Refresh tokens live 90 days from their
  last use. Scopes come from the grant; consenting again ends the grant's older families.
- **Revocation** (`/oauth/revoke`, RFC 7009, client authenticated as at the token endpoint) of
  a refresh token ends its family, of an access token that token. Revoking a grant ends every
  family, token (the gate's short `run` tokens included) and webhook subscription it owns, in one
  transaction. A grant whose person left the workspace acts with no rights and delivers nothing.
- **Rate limits** key on `grant:<id>` instead of the token hash, so refreshing gives no new
  allowance. Failures at the token endpoint are counted per (client, address) so nobody can lock
  a platform out; `authorize` and `register` are limited per address (`throttle.rs`); dynamic
  clients that never got a grant are removed after a day.

### Endpoints

| Address | What |
|---|---|
| `GET /.well-known/oauth-authorization-server` | RFC 8414 metadata: S256 only, `code` only, grant types `authorization_code` and `refresh_token`, `client_id_metadata_document_supported`, `registration_endpoint` while dynamic registration is on |
| `GET /.well-known/oauth-protected-resource[/mcp]` | RFC 9728 metadata for the API and for `/mcp` |
| `GET /oauth/authorize` | checks everything first (client, redirect address, `response_type`, S256 challenge, scopes, `resource`); any problem is shown on our own page and never redirected. Then stores an `oauth_requests` row under a random 256-bit id and redirects to `/app/oauth/consent?request=<id>` |
| `POST /oauth/token` | `authorization_code` (PKCE verifier of 43–128 characters, same redirect, same client) and `refresh_token`; confidential clients authenticate with Basic or body secret, compared in constant time. PKCE is required of every client |
| `POST /oauth/revoke` | RFC 7009, always 200 |
| `POST /oauth/register` | RFC 7591, public clients only (`none`), off when `OAUTH_DYNAMIC_REGISTRATION=0` |

The web app's consent screen uses three additive `/api/web` operations: read a request (client
name, the domain the code will go to and how the client was registered, scopes in words, the
person's workspaces), approve it for one workspace, and deny it. Both answer the address to send
the browser to: the redirect address with `code`, `state` and `iss` (RFC 9207), or
`error=access_denied`. Approval claims the request atomically, re-checks the scopes against what
was asked, that the person is a member of the workspace and that the session is not limited to
another workspace (`unlimited`, `ctx_for`). The page is the web app's, under its `frame-ancestors
'none'`; approval needs the app header and our `Origin` like any write. A person not signed in
signs in and comes back to the relative `/app/oauth/consent` address only. `/oauth/*` reads no
cookie. Settings → Connected apps lists the person's grants (client, domain, workspace, scopes,
last use, what it did recently from the change origins) and revokes them.

### Clients

- **Ours** (Zapier, Make, n8n): registered by the operator command with a secret and exact
  redirect addresses; their grants are `automation`.
- **Client ID Metadata Documents**: a `client_id` that is an `https` address (not this server's)
  is fetched through the private-address check of `outgoing/address.rs` with private addresses
  always refused, whatever `WEBHOOK_ALLOW_PRIVATE` says (resolved names checked, no redirects, no
  proxy, 5 s, body read up to 64 KB as it streams, JSON). Results, failures too, are kept a day;
  a failed refetch refuses the client. Every failure reads the same. Its `client_id` must equal
  the address byte for byte, and its redirect addresses follow the rules below.
- **Dynamic registration**: kept while assistants need it, and the consent screen says the
  client is unverified.
- **The domain shown** is the host of *this request's* redirect address (where the code goes);
  for a loopback or private-use address, "an app on this device". A metadata document's own host
  is shown beside it when it differs.
- Redirect addresses: exact match, except a loopback `http://127.0.0.1|[::1]|localhost` address
  whose port may differ (RFC 8252). Allowed: `https`, loopback `http`, and a private-use scheme
  with a dot (`com.example.app:`). Never `javascript:`, `data:`, `file:` or a fragment.
- CIMD and dynamic clients always get `assistant` grants: a client cannot say it is an
  automation.

### Scopes offered

`read`, `comment`, `write` (implies both), `webhooks` (implies `read`). Assistant grants hold
`read` or `read write` only: the gate knows reading and writing, not commenting alone, and they
may not subscribe. A request without `scope` gets `read`. Consent may narrow, never widen.
`resource`, when given, must be this server's address or its `/mcp`.

### Who made a change

A server-only table `change_origins (workspace_id, tx_id, token_id, grant_id, at)` is written by
the public API for every transaction it sends with an API token or grant. `AuthCtx` gains
`origin` (set by `ctx_for`). The gate's short `run` tokens carry the grant or key of the call
they serve, so what an assistant did through the gate is its grant's. `api::run` records it under the transaction's id before sending
the change, so it can never be missing for a committed change (a refused change leaves a row
nobody reads). Nothing synced
changes. Rows go with the log's retention.

### REST hooks and fan-out

`/api/v1/webhooks` (`GET`, `POST {url, events, team?}`, `DELETE /{id}`) is for any member whose
token or grant has `webhooks`. The `webhooks` table gains `owner_id`, `grant_id`, `token_id` and
`kind` (`admin` or `subscription`); a subscription is removed with its grant or key, and
delivered with its owner's own view, while the owner is still a member and its grant or key is
alive (checked again at delivery). `token_id` is set for keys only, never an hourly access token.
List and delete see only the caller's own grant's or key's subscriptions. The admin page and its
secret, test and delete routes see `admin` webhooks only and keep today's rule (creator still an
admin). Caps: 20 admin webhooks per workspace (as today), 25 subscriptions per grant or key, 100
per person, 500 per workspace. Addresses pass the private-address check at registration and at
each delivery; private addresses only for an admin's subscription on a server with
`WEBHOOK_ALLOW_PRIVATE`. A new subscription starts at the end of the log.

Each tick reads the log once per workspace from the oldest cursor and groups subscriptions by
owner (a person's groups include the person, so a view is one person's): one view per owner
who has actions they can see, built only then, events computed once per owner and fanned out to
their subscriptions with their own cursor and kinds. An event lists the origins of the changes it
covers; a subscription owned by a grant or key hears nothing whose changes all came from that
grant or key (no loops). Writes made over the WebSocket carry no origin (OAuth tokens cannot
open it).

The event payload gains `"version": 1` and `origin` (`{"kind": "grant"|"key"|"person"}`, no
ids of others). Polling lists `GET /api/v1/triggers/{issue|comment|project}` answer the latest
50 items in the same shape with action `create`, newest first.

### `/api/v1` as a contract

`/api/v1` is described by `docs/api/v1.openapi.json`, generated with `server --openapi-v1` from
`utoipa` annotations, checked against the committed file by a test, and compared with the base
commit by `scripts/api_compat.py` like `/api/web`. Choice lists: teams (with statuses), members,
labels, projects. ADR 0024's rules apply to it.

### MCP

- A request to `/mcp` without a valid token is answered 401 with
  `WWW-Authenticate: Bearer resource_metadata="<public>/.well-known/oauth-protected-resource/mcp"`.
- OAuth access tokens are taken like keys. An **assistant** grant's token may read the API, but
  its writes go through the agent gate: on `/mcp` (checked by grant kind, so the gate's own `run`
  tokens never loop back) every writing or removing tool is called as
  `POST /api/v1/ai/tools/{tool}`, which runs the workspace tools pipeline (preview, limits,
  approvals, undo), and the route rule above refuses any other write from such a token.
  `Policy.unasked` is not extended to them. The rows an assistant may write without asking are
  counted per grant, so a refresh gives no new allowance. An **automation** grant writes like a
  personal key.

## Consequences

- One sign-in model for platforms and assistants; keys remain for scripts.
- Two described APIs under the same additive rule.
- Assistants that sign in wait for approvals beyond the workspace's write limits, as agents do.
- Dynamic registration lets anyone create a client; the consent screen and the assistant gate are
  what protect people, and it can be switched off once assistants use metadata documents.
- Self-hosted servers serve their own OAuth; marketplace listings point at the hosted server only
  (plan decision C0).

## Security review

An independent review of this design against the code (2026-12-01) found, and this text now
answers: OAuth tokens reaching routes outside `/api/v1` (the WebSocket, invitations, agents and
keys), which would bypass the assistant gate and mint credentials that outlive a revoked grant;
the consent screen naming a domain other than where the code goes; refresh races and branches
inside the grace window; lockouts and unbounded writes on the open endpoints; metadata fetches
and subscriptions reaching private networks; a fan-out that shared views between people; writes
through the gate recorded under the wrong origin; automatic error redirects and no `iss`;
widening scopes on re-consent; and subscription lifecycle gaps.

