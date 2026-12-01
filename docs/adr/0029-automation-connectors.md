# ADR 0029: connectors for Zapier, Make and n8n

**Status:** accepted (2026-12-01). Phase 2 of the connectors plan. Builds on
[ADR 0027](0027-oauth-provider-and-public-api.md); nothing is submitted or published by it.

## Context

Phase 1 made Tracklet an OAuth 2.1 provider with REST hooks and a described `/api/v1`. The
automation platforms need small packages over it: triggers (new or updated issue, comment,
project, with team and status filters), actions (create, update, change status, comment, find,
find or create) and a way to sign in. Marketplace listings serve the hosted server only
(plan decision C0); self-hosters use n8n with their own address.

What the platforms' current documentation says (checked 2026-12-01; none of it was run on the
platform itself):

| | Sign-in | PKCE | Hooks | Notes |
|---|---|---|---|---|
| Zapier | OAuth 2, `oauth2Config` | `enablePkce: true`; the verifier is `bundle.inputData.code_verifier`; the method is not named in the documentation (S256 is expected) | `type: 'hook'` triggers with `performSubscribe`, `performUnsubscribe`, `perform`, `performList`; hooks are not deduplicated | its example sends `client_secret` and `code_verifier` together |
| Make | OAuth 2 connection, redirect `https://www.make.com/oauth/cb/app` | by hand in the connection: `temp.code_verifier`, `base64url(sha256(..., 'base64'))`, method `S256`; the documented verifier (`{{uuid}}`) has 36 characters, the server wants 43 to 128 | dedicated attached webhook, instant trigger | no HMAC check of a delivery is documented; a universal module is mandatory for review |
| n8n | `oAuth2Api` with grant type `pkce` | sends the secret as a Basic header; S256 read from a summary of the source only | webhook trigger with `checkExists`, `create`, `delete`; the raw body is available | the callback address is the instance's own |

So the server's rule (S256 from every client, ours included) needs no change; Make needs a
longer verifier than its example, and only an account at each platform can show that the PKCE
parameters are what the server accepts.

## Decision

### The server grows by adding

All additions are optional fields, new routes or new answers; `scripts/api_compat.py` sees nothing
gone (ADR 0024).

- **Subscription filters** (`POST /api/v1/webhooks`, migration 0019): `actions` (`create`,
  `update`, `remove`), `state` (workflow statuses of issues and of the issues of comments, by id or
  name; a name means that status in every team), `status` (project statuses) and `changed` (an
  update is kept only when it changed one of these fields: `state_id` makes "only when the status
  changes"). They narrow what `events` and `team` already did; empty means all. Each may be a list
  or one string of words separated by commas, because no-code tools send either. `state` needs
  `issue` or `comment` among the events and `status` needs `project`, and `remove` alone cannot be
  filtered by team or status (a removed item has none), so a filter never silently matches nothing. The team narrows issues and their comments; projects belong to the workspace
  (before, a team filter dropped project events altogether).
- **Updated items in the polling lists** (`GET /api/v1/triggers/{event}?action=update`): read from
  the end of the change log (at most 2,000 changes) with the caller's own view, one item per
  change (transaction) of an issue, comment or project, in the shape of a delivery, with an `id`
  made from the item and the change so a poller does not take two changes of one item for one, and
  a `changed` that says what that change changed. Moving an issue to the trash is a change
  (`deleted`). The lists take the same filters (`state`, `status`, `changed`, `team`); a status is
  the item's now, as for a hook. `action=create`, the default, is what the list always was.
- **`GET /api/v1/me`**: the person, the workspace and the scopes a token acts with: what a
  connection shows and tests itself with.
- **`GET /api/v1/statuses`**: each workflow status name once, whatever the teams.
- **`GET /api/v1/issues?title=`**: an exact title (ignoring case), so "find or create" cannot take an
  issue that merely mentions the words.
- **`410 Gone` ends a subscription**: the REST hooks way for a platform to say nobody listens. An
  admin's webhook is only ever removed by an admin.
- **`server --oauth-client <name> <redirect>...`** registers one of our clients (its id and secret
  are printed once); `--oauth-clients` lists them, never a secret.
- OAuth scopes may be joined with commas as well as spaces.
- The web app's **API tokens** page can make a key for an automation tool (`read write comment
  webhooks`): no screen offered the `webhooks` scope before, so n8n could not subscribe with a key.

Two things are as they were and now written down: changes made to one item within one look of the
hook job (five seconds) are one event, `create` when the item was made in that stretch, so an issue
created and moved to Done at once is a "new issue" and not an "updated issue"; and the server never
tells a subscription what its own grant or key changed.

### The packages (`apps/automations`)

One thin package per platform; every call is the public API; no package keeps state or a secret.

- **Zapier** (`zapier`, JavaScript, `zapier-platform-core` 19.3.0): OAuth with PKCE and rotating
  refresh tokens, REST hook triggers each with a polling list, creates for issues, comments and
  projects, searches and "find or create". The connection is one person in one workspace, chosen on
  the consent screen, so no call names a workspace. Dropdowns read the lists of the API; statuses
  are chosen by name, which the API reads in the issue's own team.
- **Make** (`make`): the custom app as data (`src/app.mjs`): connection with PKCE written out,
  remote procedures for the dropdowns, dedicated attached webhooks with instant triggers, actions,
  searches and a universal module, plus `src/upload.mjs`, which writes it with `@makehq/sdk` and is
  a dry run unless asked. The module type ids, connection and webhook types and the audience are the
  account's to give.
- **n8n** (`n8n`, TypeScript, `n8n-nodes-tracklet`): an action node, a webhook trigger that checks
  Tracklet's signature (a delivery that cannot be checked is refused) and a credential with the
  server address and an API key. OAuth is left out: n8n's callback is the instance's own, so a
  client would have to be registered per instance and a hosted secret handed to every user.
  The key route works for hosted and self-hosted servers alike.

Triggers are instant (hooks) everywhere. The polling lists exist for samples and for tools without
hooks; a poller that writes can see its own changes there, which a hook never delivers.

## Consequences

- Phase 2's packages are done and tested against a real server (`scripts/connectors_test.sh`), not
  against the platforms. What waits for the owner: developer accounts at Zapier and Make, an
  OAuth client registered with each platform's redirect address, the Make app uploaded and
  its common data and bindings set, npm publishing and the verification of the n8n node, and each
  marketplace review. `apps/automations/README.md` has the list.
- The n8n package is MIT licensed (verification asks for it) inside an AGPL repository: the owner
  decides whether that stays.
- A listing cannot change after review without a new review, and an installed package cannot be
  upgraded with the server: what the packages call is `/api/v1` and only grows.
