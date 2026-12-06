# ADR 0032: Slack and Sentry

**Status:** accepted (2026-12-03). Phase 5 of the connectors plan. Builds on
[ADR 0030](0030-connector-registry.md) (the registry, `team_resources`, the generic connection
screens) and [ADR 0031](0031-token-vault-gitlab-jira-import.md) (the token vault, `ExternalLink`),
and keeps [ADR 0024](0024-api-contract-installed-apps.md): `/api/web` and `/api/v1` only grow.

## Context

Teams talk in Slack and find errors in Sentry. Phase 5 brings both in:

- **Slack:** create an issue from a message, previews of Tracklet links, notifications of a team
  to the channels it chose, notifications of a person to themselves, and a `/tracklet` command.
  Driven by Slack's Events API: an app outside Slack's Marketplace may read a channel's history
  only once a minute, so nothing here reads history. Thread sync is not in this phase.
- **Sentry:** create or link a Tracklet issue from a Sentry issue, keep the two statuses in step,
  and resolve the Sentry issue when the Tracklet issue is done.

Both connect by OAuth and keep tokens, so they use the vault. Unlike GitHub and GitLab, both send
requests that a person in the other product caused (a command, a button, a form) and wait for an
answer within a few seconds; most of the risk is there. Marketplace listings serve the hosted
server only (plan decision C0): a self-hoster makes their own Slack app from a manifest we ship,
and their own Sentry integration.

Constraints: synced models change only by appending; `/api/web` and `/api/v1` only grow; the
released Mac app (0.2.0-beta.2) keeps working; phones gain added fields only.

## Decision

### 1. Slack: one app per server

The operator registers one Slack app (`deploy/slack/manifest.json`, with the server's address
filled in) and gives the server `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET` and
`SLACK_SIGNING_SECRET` and `SLACK_APP_ID`; the vault (`TOKEN_VAULT_KEYS_FILE`) is needed too. Without all of them
Slack is known but not configured, as GitLab is. The app asks for these bot scopes and no more:

| Scope | For |
|---|---|
| `commands` | `/tracklet` and the message shortcut |
| `chat:write`, `chat:write.public` | notifications in channels (public ones without joining) and to people |
| `links:read`, `links:write` | previews of Tracklet links (the server's host is the app's unfurl domain) |
| `channels:read` | listing public channels, for teams to choose among, and checking a channel is not shared with another organisation |

Linking a person (section 3) uses Sign in with Slack (`openid`, `profile`), a separate flow:
the install asks for no user scope and no user token is ever kept. Token
rotation is on in the manifest: bot tokens last twelve hours and are refreshed through the vault
like GitLab's.

**Connecting** a Slack workspace is the generic flow (ADR 0030): an admin signed in as themselves
is sent to `https://slack.com/oauth/v2/authorize` with the connect value as `state` and the fixed
`redirect_uri` `{PUBLIC_URL}/api/web/integrations/slack/callback`; the code is exchanged at
`oauth.v2.access` with the client secret. The answer must be a bot token for one Slack workspace:
an organisation-wide install (`is_enterprise_install`) is refused and its token revoked. The
connection's id at the provider is the Slack workspace id (`T…`); one Slack workspace connects one
Tracklet workspace at a time (the existing unique `(provider, external_id)`). Disconnecting asks
Slack to uninstall the app (`apps.uninstall`), best effort, and forgets the connection, its
tokens, its channel routes and its linked people.

A Slack bot token belongs to the Slack workspace's installation of the app, not to the person
who connected it: Slack hands the same installation's token to every install. So Slack's
`release_tokens` (a sign-in refused because that Slack workspace is connected elsewhere, or a
reconnect replacing tokens) **drops** the tokens without revoking them, which would end the
connection that still serves; and a Slack connection is not released when the admin who
connected it leaves (ADR 0031's rule is for tokens that are a person's grant: GitLab's). Only an
explicit disconnect uninstalls. `app_uninstalled` and `tokens_revoked` (for the bot) from Slack
release the connection (tokens erased, connection revoked).

Calls go only to `https://slack.com/api/` (a stand-in address is accepted only with
`CONNECTOR_STAND_IN=1`), follow no redirects, time out, and read bounded answers. Slack answers
`200` with `ok: false` for most errors: `invalid_auth`, `token_revoked`, `token_expired` and
`account_inactive` lead to one refresh and then `Revoked`; `ratelimited` and `429` with
`Retry-After` become `RateLimited`. Error texts from Slack are never copied into answers or logs:
only the error code, which is a short word from a fixed vocabulary, after checking it is one.

### 2. Requests from Slack

Three addresses take Slack's requests; none of them is the generic connector webhook, because
two of them are forms and all three must answer in Slack's own shapes:

| Address | Takes |
|---|---|
| `POST /webhooks/slack/events` | the Events API (JSON) |
| `POST /webhooks/slack/commands` | `/tracklet` (form) |
| `POST /webhooks/slack/interactions` | the message shortcut, modal submissions (form, `payload=` JSON) |

Each request, before anything in it is read:

1. Content type checked (`application/json` for events, `application/x-www-form-urlencoded`
   for the other two); declared length at most 256 KB; read with a time limit into at most
   256 KB.
2. **Signature:** `X-Slack-Signature` must be `v0=` and the hex HMAC-SHA256 of
   `v0:{X-Slack-Request-Timestamp}:{exact body}` under `SLACK_SIGNING_SECRET`, compared in
   constant time. The timestamp must be digits and within five minutes of the server's clock in
   either direction.
3. **Replay:** the SHA-256 of the signature is recorded in a server-only table
   (`slack_requests`, kept fifteen minutes, longer than the window); a signature seen before is
   refused, and so is a request whose record cannot be written. Events are also deduplicated by
   Slack's `event_id` in the same table, as Slack retries them with new signatures.
4. **Parsing**, only then: the JSON, or the form and then its single `payload` field as JSON (a
   repeated field is refused).
5. **Which workspace:** `api_app_id` must be present and be `SLACK_APP_ID`; the Slack workspace id
   from the verified body names a live connection of `slack` (`revoked_at IS NULL`); for a person
   (command, interaction), their own Slack workspace (`user.team_id`) must be it too, so that a
   person of another organisation in a shared channel is no one here.
6. **Answers:** once the signature holds, Slack is answered `200` whatever happens next (an
   unknown workspace, a limit reached, a failure): Slack turns off an app's events when most of
   them fail, which would stop every customer's. Only a bad signature or a malformed request gets
   an error. Requests are limited per connection after the check, and the ones over the limit
   are dropped with that `200`.

A bad signature counts toward the operator's alert as GitLab's does. Requests are answered within
Slack's three seconds: anything slower (a preview, a reply in a thread, a direct message) is done
after the answer by a task on the server, bounded in number; nothing about Slack goes through
Temporal, so no token can reach a workflow's history. Work lost to a restart is lost (a preview
does not appear); nothing in Tracklet depends on it.

`url_verification` is answered with its `challenge` only after the signature check.

### 3. People: who acts from Slack

Everything a person does from Slack (create an issue, see one, a preview of a link they posted)
is done as **their Tracklet account, with their rights**, or not at all. A Slack user is linked to
a Tracklet account in a server-only table, `chat_identities` (connection, the Slack user id, the
account, when), only by **Sign in with Slack** started in Tracklet:

- The person, signed in to Tracklet, presses *Link Slack account* (web or desktop, under
  Notifications). The server makes a connect value of kind `slack_identity` (random, stored
  hashed, ten minutes, once, bound to the person, the workspace and the connection) and sends the
  browser to Slack's OpenID Connect authorization (`scope=openid profile`, `team=` the connected
  Slack workspace, a nonce); Slack sends it back to
  `{PUBLIC_URL}/api/web/integrations/slack/identity/callback`.
- The code is exchanged at `openid.connect.token`; the Slack user and workspace are read from
  `openid.connect.userInfo` with that token, which is then dropped (never stored). The Slack
  workspace must be the connected one, else nothing is linked.
- The callback requires a Tracklet session whose account is the one the value was made for
  (as the connect callback does), and that the person is still a member; the nonce sent must
  come back in the `id_token`.
- One Slack user links one account per connection, and one account one Slack user; linking again
  replaces. Unlinking is a button.

Not done: matching people by email. Slack workspace admins can set their members' emails (and
SSO sets them), so matching by email would let a Slack admin act as any Tracklet member. Not done
either: a link sent from Slack (`/tracklet link` answering with a one-time address), as whoever
opens such an address links their account to the sender's Slack user; it can be sent on.

A link is used only while it holds: each request reads again that the account is a member of the
connection's workspace (and is not a suspended or removed member); a link of someone who left is
deleted when found. Account erasure deletes its links. A person without a link who uses the
command or the shortcut is answered, privately, with the address of the page to link.

### 4. What Slack does

- **`/tracklet`** (answers are ephemeral: only the person sees them)
  - `/tracklet` or `/tracklet help`: what it does.
  - `/tracklet ENG-12`: the issue, as the person sees it (identifier, title, status, assignee,
    priority, link). Not found and not visible answer the same.
  - `/tracklet new [title]`: opens the new issue form (below), with the title filled in.
  - `/tracklet link`: the address of the page where the person links their account.
- **Create an issue from a message:** a message shortcut, *Create a Tracklet issue*, opens the
  same form with the title from the message's first line (at most 200 characters) and the
  description quoting the message (at most 4,000 characters) with the message's permalink
  (`chat.getPermalink`).
- **The form** (`views.open` with Slack's `trigger_id`): team (the teams the person can create
  issues in, at most 100), title, description. Its `private_metadata` carries only the channel
  and message it came from, which only Slack can send back; on submission the person's rights and
  the team are checked again, the issue is created through the same path as `POST /api/v1/issues`
  as the person, and the answer closes the form. Then, after the answer, a private message to
  the person with the new issue's identifier, title and link. For a message shortcut, a reply in
  the message's thread too, carrying the identifier and link only (no title), and only in a
  public channel that is not shared with another organisation.
- **Previews** (`link_shared`, not the composer's preview): only addresses whose scheme, host and
  port are exactly `PUBLIC_URL`'s, with no user name, and whose path is
  `/app/{slug}/issue/{identifier}` after decoding, with `slug` the connected workspace's; at most
  five per message; only when the person who posted the link is linked and can read the issue;
  and only in a public channel not shared with another organisation (`conversations.info`:
  `is_ext_shared`, `is_shared`, `is_org_shared` all false). Every team in Tracklet is seen by its
  members only, so a preview shows the channel what the person who posted chose to share:
  identifier, title, status and assignee, never the description or comments. Otherwise nothing
  is previewed.
- **Text to Slack**: messages are blocks whose Tracklet text is `plain_text` (never mrkdwn), sent with `unfurl_links`, `unfurl_media` and `link_names` off, so a
  title cannot mention `@channel`, make a link or be previewed. Links are built from `PUBLIC_URL`
  only. **Text from Slack** goes into a description as quoted plain text, bounded: Slack's
  `<url|text>` becomes `text (url)`, never a link Tracklet renders from Slack's markup.

### 5. Notifications to Slack

- **A team's channels.** On Slack's connection screen, an admin chooses, per team, the public
  channels its news goes to; the screen says that everyone in the channel will read the titles
  of that team's issues. Slack's resources are channels, listed by the connector's sync like
  GitLab's projects: public, not archived, **not shared with another organisation**. They are
  kept by **id** (`C…`), with the name only to show (`connection_streams.label`, added), and a
  choice is accepted only of ids of this workspace's last listing, so renaming or creating a
  channel in Slack never redirects a team's news. The choice is the team's `team_resources` row;
  for Slack a team with no row takes **none** (`Resources.default_all: false`, a field added to
  the description; the screens word it). Each chosen channel is also an outgoing webhook row of
  a new kind, `chat` (`webhooks.connection_id`, added; the channel's id; the team as filter;
  events: issue created and issue status changed; `created_by` the admin who chose). Delivery
  reuses the outgoing pipeline of ADR 0029 (the change log's cursor, retries with back-off),
  with each kind handled explicitly: a `chat` or `sentry` row hears only what its admin sees
  and only while they administer, like an admin's hook; its delivery keeps only the issue's id
  and what changed, and the sender reads the issue again when it sends; it is never posted to
  an address. Before posting, the channel is checked again (still not shared, not archived).
  The message carries identifier, title, status, who changed it and a link; no description.
  Removing a channel or disconnecting removes the row (`ON DELETE CASCADE`).
- **A person's own.** What reaches a linked person's inbox is sent to them as a Slack message
  from the app, the way phones are pushed (`server::push`): the same `pending` notifications (unread,
  not archived or snoozed), the same five-second wait, each once by a cursor kept with the link.
  Which kinds are sent is a server-only row like `push_prefs`: `chat_prefs (workspace, user,
  provider, kinds)`, all kinds when there is no row. A new job (`Job::Chat`, every ten seconds)
  sends them, checking membership and the link at each send. A message says what the
  notification says (title and what happened, as a push does), never a comment's text: Slack
  keeps messages in its own exports.

### 6. Sentry

**One integration per server.** The operator registers a Sentry integration (public on
sentry.io for the hosted server; a self-hoster registers their own) and gives the server
`SENTRY_URL` (default `https://sentry.io`), `SENTRY_CLIENT_ID`, `SENTRY_CLIENT_SECRET` and
`SENTRY_APP_SLUG`, with the vault. Its permissions: *Issue & Event: Read & Write* (to read and
change statuses), *Project: Read* (to list projects), *Organization: Read*; webhooks: `issue`
(`installation` always comes); an `issue-link` component (below); *Verify Install* on.

**Regions.** sentry.io keeps an organisation's data in one region, US (`us.sentry.io`) or EU
(`de.sentry.io`), chosen when the organisation is made; asking `sentry.io` for an EU
organisation's issues answers nothing. So two kinds of address are kept apart: what belongs to
the integration (the install page, tokens, verifying, removing) goes to `SENTRY_URL`; what belongs
to an organisation (reading it, its projects and issues, setting a status) goes to its region. The
region is found when the organisation is connected, by asking each region for the organisation
with the new token (the one that answers with its slug is it), remembered in memory, and found
again the same way after a restart. The connection keeps the organisation's slug (`account`),
which the server hands the connector with each connection (`ConnectionRef::account`). For
sentry.io the regions are `https://us.sentry.io` and `https://de.sentry.io`; a self-hosted Sentry
has one, its own address; `SENTRY_REGION_URLS` overrides the list. Links on issues point at the
organisation's own address, `https://{org}.sentry.io/issues/{id}/`, which serves both regions.

**Connecting** starts in Tracklet, as every connector does: an admin is sent to
`{SENTRY_URL}/sentry-apps/{slug}/external-install/?state=<connect value>`, chooses the Sentry
organisation, and Sentry sends the browser back to the generic callback
(`{PUBLIC_URL}/api/web/integrations/sentry/callback`) with `code`, `installationId`, `orgSlug`
and the `state`, which is checked first, as for every connector. The code is exchanged at
`POST /api/0/sentry-app-installations/{installationId}/authorizations/` with the client secret:
that it is accepted for that installation is what proves the installation. The organisation
named by the browser is then checked by reading it with the new token (an installation's token
reaches only its own organisation). The integration has *Verify Install* on, and the server
verifies (`PUT /api/0/sentry-app-installations/{uuid}/` `{"status": "installed"}`) only after
the connection is kept: an installation begun in Sentry, without Tracklet's value, stays
unverified and does nothing. The connection's id at the provider is the installation's uuid.

**Tokens** last eight hours. They are refreshed through the vault with Sentry's recommended
grant: a JSON Web Token signed (HS256) with the client secret, `iss` and `sub` the client id, a
one-minute life and a random `jti`, sent to the same address; no refresh token is spent, so two
refreshes at once cannot lose the grant. On disconnect the server asks Sentry to remove the
installation (`DELETE /api/0/sentry-app-installations/{uuid}/`, not documented by Sentry, best
effort) and forgets it; the screen tells the admin to uninstall it in Sentry too.

**Deliveries** come to the generic webhook (`POST /webhooks/connectors/sentry`, ADR 0030): JSON,
`Sentry-Hook-Resource` names the kind and `Sentry-Hook-Signature` is the hex HMAC-SHA256 of the
exact body under the client secret, compared in constant time before anything is read. Sentry
signs no timestamp, so a delivery could be replayed: a repeated body is already ignored (stored
by its hash), and **no delivery's content is trusted for a status**: a delivery only says "look
at this Sentry issue", and the server reads that issue's status from Sentry with the
installation's token before it changes anything. A replayed delivery therefore changes nothing
that Sentry's current state does not say. Kinds kept: `issue` (`resolved`, `unresolved`,
`ignored`); `installation` `deleted` releases the connection (tokens erased, connection revoked);
no Sentry delivery restores one; the rest is ignored. As GitLab's,
they are applied by the sync workflow (a new applier, `SentryIssues`), never in the request, so
Sentry's one-second answer is kept.

**Create or link from Sentry** is Sentry's `issue-link` component; its schema is in
`deploy/sentry/schema.json`. Sentry's server calls Tracklet:

| Address | Sentry sends |
|---|---|
| `POST /webhooks/sentry/issue-link/create` | fields `team` (a team's key), `title`, `description` |
| `POST /webhooks/sentry/issue-link/link` | field `issue` (an identifier, `ENG-12`) |

Each request carries `Sentry-App-Signature`, the same HMAC over the exact body, checked before
anything is read; the body is bounded (64 KB) and read with a time limit. The installation it
names must be a live connection. No select field asks Tracklet for its options: Sentry signs such
requests over an empty body, so their signature is a constant that proves nothing about the
query, and answering them would let whoever saw one list a workspace's teams or issues. Fields
are typed text instead, and checked.

Everyone in the Sentry organisation can use the component, including people with no Tracklet
account, so what it may do is bounded by the workspace's choices: Sentry's resources are its
projects (read by the connector's sync), and each team chooses the Sentry projects it takes,
**none by default** (`Resources.default_all: false`, as Slack's channels), so nothing of a team is
reachable from Sentry until one of its admins says so. An issue is created, or linked, only in a
team that takes the Sentry issue's project; otherwise, and for an identifier that names nothing
in the connection's workspace, the same fixed refusal (no telling "not taken" from "no such
issue"). Identifiers are looked up only in the connection's workspace.

- **Create** writes an issue by Sentry's actor (its creator is the admin who connected Sentry: an
  actor is no user), in the team's first unstarted status, with the
  title and description given plus "From Sentry: <link>"; the Sentry user's name is shown as
  plain text. It is idempotent per connection and Sentry issue: creating again (a replay, a
  double submit) answers the issue made before.
- **Link** attaches the Sentry issue to an existing issue. It is weaker than create on purpose:
  a link made from Sentry lets Tracklet resolve the Sentry issue, but Sentry's statuses never
  move an issue someone only linked; only issues created from Sentry follow Sentry's status
  (below).

The answer is `{webUrl, project, identifier}`: the issue's Tracklet address, the team's key and
the number, nothing else of the workspace. Sentry stores that link on its side. Tracklet writes
an `ExternalLink` (section 7) whose address it builds from `SENTRY_URL`, the organisation's slug
and the issue's numeric id (never from `webUrl` or any other host in a body), and records the
pair in a server-only table, `sentry_issue_links` (connection, Sentry issue id, Tracklet issue,
the Sentry project's slug, whether it was created from Sentry).

**Alerts (TRK-191).** The schema also has Sentry's `alert-rule-action` component, **Create a
Tracklet issue**, for issue alert rules: fields `team` (a team's key, required), `labels` (names,
comma-separated) and `priority` (0 to 4).

- **When a rule is saved**, Sentry sends the fields to `POST /webhooks/sentry/alert-rule-action`,
  signed and checked as the issue-link requests. A team that is not found gets the fixed
  refusal; unknown labels and priorities are named. Nothing is kept: Sentry sends the settings
  again with every alert, and they are checked again then.
- **When the alert fires**, Sentry delivers `event_alert` (`triggered`) to the generic webhook;
  it is kept and applied by the sync workflow (`SentryIssues`), as `issue` is. The delivery is
  trusted for the Sentry issue's id and the settings only: the project (the delivery names it by
  number) and the issue are read from Sentry with the installation's token. The team must take
  that project, as for Create. Under Create's lock, an alert for a Sentry issue that already has
  a Tracklet issue (made, or linked by hand) changes nothing; otherwise the issue is made as
  Create makes it (title from the event, the rule's name, level and culprit, and the link;
  unknown labels left out), recorded as `created`, so it follows Sentry's status.
- Sentry did not ask for that issue, so Tracklet tells it:
  `POST /api/0/sentry-app-installations/{uuid}/external-issues/` at Sentry's own address (where
  its documentation puts it); when that answers not found, once more in the organisation's region
  (TRK-261: the region alone answered not found in production), with the same
  `{webUrl, project, identifier}` as Create's answer.
- An alert that cannot go anywhere (no team, a project the team did not take, an issue Sentry
  does not know, Sentry not told) is kept as a dead letter of the connection with its reason;
  Sentry's own outages and Tracklet's are tried again on the next run.
- **Metric alerts** name no Sentry issue and are not taken.

Not checked against the real Sentry (from its documentation and source): the exact bodies of the
settings request and of `event_alert`, whether the settings request is signed over its body, the
region that answers `external-issues`, and whether a trial or free plan delivers alerts.

**Statuses in step.**

| When | Then |
|---|---|
| A Tracklet issue moves to a completed status | its linked Sentry issues are resolved, unless they already are |
| A Tracklet issue moves from completed to an unstarted or started status | its linked Sentry issues that are resolved are unresolved |
| A Sentry issue is resolved (read from Sentry) | the Tracklet issue created from it, if not completed or canceled, moves to its team's first completed status |
| A Sentry issue is unresolved (read from Sentry; a regression) | the Tracklet issue created from it, if completed, moves to its team's first unstarted status |
| Canceled in Tracklet, ignored in Sentry | nothing |

Tracklet to Sentry goes through the outgoing pipeline (as Slack's channels): one webhook row of
kind `sentry` per connection, for issues created or whose `state_id` changed (the pipeline folds
a creation and the changes that follow it in the same moment into one event), seen with the eyes of the
admin who connected while they administer, skipping changes Sentry's actor made (so a change
never echoes back). The
sender reads the Sentry issue's status first and writes only what differs
(`PUT /api/0/organizations/{org}/issues/{id}/`). Sentry links are found from the issue's id in
`sentry_issue_links`, never from the body.

### 7. What both write in Tracklet

- **Sentry links are `ExternalLink` rows** with `provider = "sentry"` and a new kind,
  `EXTERNAL_ISSUE = 3`, accepted for `ExternalLink` only (`GitLink` keeps 0 to 2). `repo` is the
  Sentry project's slug, `reference` the Sentry short id (`API-1A`), `number` the Sentry issue
  id, `state` open or closed (resolved). Ids derive from the issue and the Sentry issue, so
  linking twice converges. Desktop builds before this phase show such a link as if it were a
  branch named after the Sentry project (their fallback for kinds they do not know), opening the
  right Sentry page; current builds show it with Sentry's name and status. Phones list links
  by title, reference and address only, so they show a Sentry link as it is.
- **The actor** of what Sentry does is `connector_actor_id(ws, "sentry")`, named "Sentry".
  Slack writes nothing as an actor of its own: what comes from Slack is the linked person's.

### 8. Addresses

Added only:

| Address | |
|---|---|
| `POST /webhooks/slack/events`, `/commands`, `/interactions` | Slack's requests |
| `GET /api/web/integrations/slack/identity/callback` | linking a person |
| `POST /api/web/workspaces/{ws}/chat-link/{provider}`, `DELETE` same | start linking, unlink (web, phones) |
| `GET, PUT /workspaces/{ws}/chat/slack`, `POST, DELETE /workspaces/{ws}/chat/slack/link` | the same for the desktop, which does not use `/api/web` |
| `GET /api/web/workspaces/{ws}/push-preferences` | adds `chat`: per connected chat product, whether this person is linked, the account, the kinds |
| `PUT` same | takes `chat` too (optional: phones that do not send it change nothing of it) |
| `POST /webhooks/connectors/sentry` | ADR 0030's route, now with Sentry behind it |
| `POST /webhooks/sentry/issue-link/create`, `/link` | Sentry's issue-link component |

### 9. Screens

- **Web and desktop:** Slack and Sentry appear on Connections and the generic connection screen
  (connect, health, disconnect). Slack's screen shows each team's channels, wording the default
  as "none". The Notifications page gains a *Slack* part: link or unlink the account, and a
  switch per kind (like push's).
- **Phones:** the push settings show a *Slack* switch when the person is linked (all kinds or
  none), from the added `chat` field; linking is done on the web or desktop.

## Review taken in

An independent security review of this design came before the code. Taken in:

- Sentry's reach is opt-in per team (none by default), links from Sentry never let Sentry's
  status move the issue, identifiers are looked up in the connection's workspace only, and
  "not taken" answers as "not found" (H1).
- Slack's audience is wider than Tracklet's: channels shared with other organisations are never
  listed, previewed into or posted to; thread replies carry no title; the screen says who will
  read; previews only in public, unshared channels (H2).
- Channels kept and chosen by id, only from the last listing (M1).
- Slack's tokens are the installation's: refused or replaced sign-ins drop them without
  revoking, and the connecting admin leaving does not uninstall; no user scope at install (M2).
- `app_uninstalled` and `tokens_revoked` release the connection (M3).
- Signed requests are answered `200` even when dropped; no `410` to Slack or Sentry (M4).
- Sentry's create is idempotent per Sentry issue (M5).
- The outgoing pipeline handles `chat` and `sentry` explicitly: admin eyes, own senders, no
  address, deliveries without the issue's body, the connector's own changes not echoed (M6).
- Replay records outlive the window and must be written; `event_id` kept the same way; the
  raw bytes verified before the form and its one `payload` are parsed; `api_app_id` required;
  the person's own Slack workspace checked (L1, L2).
- The identity callback checks the session's account and the nonce (L3).
- Messages without unfurls or name links, Tracklet text as plain text, Slack's links made plain
  (L4).
- Sentry addresses built from `SENTRY_URL`; `installation.deleted` releases; nothing restores
  (L5).
- Direct messages check membership and the link at each send, and carry no comment text (L6).
- Preview addresses matched exactly after parsing (L7).

Not taken: rate-limiting the operator's bad-signature alert separately (it already counts once
per minute, as GitLab's does); confirming a link from Sentry by a Tracklet member (the weaker
link above gives the same safety with no round trip); letting a Slack admin take back a Slack
workspace connected by someone else (the other workspace's admin disconnects, or uninstalling
the app in Slack releases it).

## Second review (of the code) taken in

A second independent review, of the diff, found no signature bypass and no cross-workspace
access. Taken in:

- Slack's read methods (`conversations.list`, `conversations.info`, `chat.getPermalink`) take only
  forms: every call is now sent as a form (blocks and views as JSON fields), and the stand-in
  refuses JSON for those methods, as Slack does.
- Connecting Slack or Sentry again keeps the connection's id (their tokens are the
  installation's), so channels, linked people and Sentry links survive a revoke and reconnect.
- One Slack workspace per Tracklet workspace; a second is refused.
- What Tracklet told Sentry is remembered for ten minutes, so Sentry's echo of it does not undo
  a person's reopen; a move that follows Sentry forgets it.
- A channel's news is not posted for an issue that has moved to another team since.
- `app_uninstalled` and `tokens_revoked` are applied in the request, never dropped by a limit or
  for want of room.
- A refresh refused for an unknown reason no longer ends the Slack connection; only Slack's
  words for a gone grant do.
- Channel ids are chosen exactly as listed.
- Push preferences refuse an unknown chat product before writing anything.

Not taken: making Sentry's create one transaction with the issue (the issue goes through the sync
engine; a failure between the two leaves an issue without its Sentry link, logged, and the next
create from Sentry makes another). The released Mac app (0.2.0-beta.2) does not know
`default_all` and words Slack's and Sentry's teams as taking "all" when they take none; the
next release words it right, and the web is always current.

## Consequences

- Teams can be told in Slack without anyone giving Tracklet a Slack token of their own.
- A restored backup, or a lost vault key, asks Slack and Sentry to be connected again (ADR
  0031); linked people, channels and Sentry links stay.
- Self-hosters create their Slack app from the manifest in a minute; their Sentry integration by
  hand (Sentry has no manifest).

## Not checked

Read from Slack's and Sentry's documentation and Sentry's source (2026-12-03), not run against
real accounts: that the install, token and verify addresses answer on `sentry.io` for an EU
organisation (Sentry serves them from its central part); whether an installation's own token
may delete it; how Slack words `ok: false` codes it
adds later (unknown codes are treated as failures to retry). Real accounts wait for the owner;
everything here is proven against stand-ins of both.

## Not done here

- Thread sync (comments mirrored between a Slack thread and an issue).
- Private channels as notification targets (the app would have to be invited, and the channel
  list needs `groups:read`).
- Organisation-wide Slack installs (Enterprise Grid).
- Sentry's metric alerts (no Sentry issue to key on; TRK-191 takes issue alerts).
