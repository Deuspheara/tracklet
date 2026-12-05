# ADR 0035: Microsoft Teams

**Status:** accepted (2026-12-05). TRK-181, first part. Builds on ADR 0030 (connectors), ADR 0032
(Slack) and the plan Quentin approved (`plans/TRK-181-teams-plan.md`).

## Context

Teams is where many organisations talk, as Slack is for others. ADR 0032 already gives a chat
product what it needs: a team's channels chosen on the connection screen, `chat` webhook rows fed
by the outgoing pipeline, and people linked by signing in. Teams differs in four ways:

- **No install token.** A Teams bot calls the Bot Connector with its own credentials, the same
  for every organisation; nothing is handed over per organisation, so nothing goes in the vault.
- **Requests carry a token, not an HMAC.** Each request from Teams has a JWT signed by the Bot
  Connector, whose keys are published.
- **The bot cannot list a tenant's teams.** Without Microsoft Graph it learns of a team only when
  it is added to it.
- **No Rust SDK.** Microsoft's SDKs (Bot Framework, now the Microsoft 365 Agents SDK; TeamsFx,
  deprecated) are for .NET, JavaScript and Python. The Bot Connector is a small REST protocol;
  we speak it directly, as we do Slack's Web API.

Multi-tenant Azure Bot resources can no longer be created (since 2025-07-31). A *Single Tenant* bot
whose Entra app registration is multitenant is Microsoft's stated path for a bot used by other
organisations (Learn, "Agent tenancy"); not yet tried against a second tenant.

## Decision

1. **One bot per server.** The operator registers a multitenant Entra app and a Single Tenant
   Azure Bot in their own tenant, and gives the server `TEAMS_APP_ID`, `TEAMS_APP_SECRET` and
   `TEAMS_TENANT_ID` (`deploy/README.md`, "Microsoft Teams"). Without all three Teams is known but
   not configured. No Graph permission is asked. The app package (`deploy/teams/manifest.json`)
   declares a notification-only bot in team scope.
2. **Connecting an organisation** is the generic flow (ADR 0030): a Tracklet admin signs in with
   Microsoft (OpenID Connect, `organizations`, `openid profile`), with PKCE from the flow's
   verifier and a nonce derived from it. The ID token comes straight from Microsoft's token
   address over TLS; its issuer (which names the tenant), audience, nonce and expiry are checked,
   and personal accounts' tenant is refused. The tenant id is the connection's id; the sign-in's
   domain is the name shown. No token is kept. One organisation per Tracklet workspace, as Slack.
   Disconnecting forgets the connection, its channels and routes; only the organisation's Teams
   admin can remove the app from Teams, and requests from a tenant no longer connected are
   ignored.
3. **Requests from Teams** come to `POST /webhooks/teams/messages`. In order:
   - JSON only, at most 256 KB, read with a time limit.
   - The `Authorization` token, before the body is used: RS256 only (the token's `alg` cannot
     choose); the key by `kid` from the Bot Connector's OpenID metadata
     (`https://login.botframework.com/v1/.well-known/openidconfiguration`) and its `jwks_uri` on
     the same host; issuer `https://api.botframework.com`; audience the bot's app id; `exp` and
     `nbf` with five minutes' leeway. Keys are kept a day; a token naming an unknown key has them
     read again at most once a minute. If no keys could ever be read, `503`.
   - The activity's `channelId` is `msteams`, the key is endorsed for it (else `403`), and its
     `serviceUrl` is the token's `serviceurl` claim.
   - The `serviceUrl` must be one the bot's token may go to: https on the default port at
     `smba.trafficmanager.net`, `*.botframework.com`, `*.teams.microsoft.com` or
     `*.teams.microsoft.us`; otherwise the request is ignored.
   - The tenant (`channelData.tenant.id`) must be a live connection's; the activity (conversation
     and id) is taken once (`slack_requests`, under `teams:` keys, kept fifteen minutes).
   - Once the token holds, Teams is answered `200` whatever happens next, as Slack is. A bad
     token counts toward the operator's alert. Requests are limited per connection, except the
     bot's removal.
4. **Channels.** When the bot is added to a team (`conversationUpdate`, `teamMemberAdded` naming
   the bot), its General channel (the team's id) is kept, and after the answer the Bot Connector
   is asked for the team's channels (`GET {serviceUrl}/v3/teams/{team}/conversations`). Channels
   made, renamed or restored later are kept from their events; deleted ones, and all of a team the
   bot left or that was deleted or archived, are forgotten. Only standard channels are kept: one
   Teams calls private or shared is never kept, so never offered or posted to. Kept channels are
   `teams_channels` rows (with the `serviceUrl` to post to, from a verified request) and
   `connection_streams` rows labelled "Team › channel": the connection screen offers them as
   Slack's, `default_all` false. A team's choice is `chat` webhook rows, made by the same
   `routes_changed` as Slack's, now per product so that choosing Teams channels leaves a team's
   Slack ones alone.
5. **Posting.** A `chat` row of a Teams connection is delivered by `teams::deliver`: the news is
   read again as Slack's is (`slack::notify::news`), the channel must still be kept, and an
   Adaptive Card is posted (`POST {serviceUrl}/v3/conversations/{channel}/activities`) with what
   happened, identifier and title, status and assignee, and one button to the issue (from
   `PUBLIC_URL`). Tracklet's text is in `TextRun`s, which Teams shows as written: no Markdown, no
   mention, no link from a title. No description or comment. The bot's token comes from the
   operator's tenant by client credentials (scope `https://api.botframework.com/.default`), is
   kept in memory until five minutes before it ends, and asked again once when refused.

## Not done here
- People: linking a Teams user to their Tracklet account, and their own notifications (slice 2).
- Creating an issue from a message, commands, previews of Tracklet links (later slices).
- The Teams Store listing (Microsoft's review, publisher verification).
- Requiring that whoever connects be an admin of their Microsoft organisation: anyone of it can
  connect it to a Tracklet workspace they administer, first come; nothing reaches that
  organisation's Teams unless its admin installed the app. Checking a directory role needs Graph
  or optional claims; to decide before the Store.

## Not checked (only against a real tenant)
- That real tokens carry the issuer, audience and `serviceurl` claim as documented (Microsoft's
  own sample token shows another issuer).
- That a Single Tenant bot installed in another organisation's Teams is reached, and its token
  from the operator's tenant is taken there.
- The team-channels call, its `membershipType`, and whether private or shared channels' events
  say what they are.
- The shapes of `conversationUpdate` and `installationUpdate` as Teams sends them.
- How the card shows in Teams' desktop, web and phone apps.
- The `serviceUrl` hosts of government clouds.
- Teams' standard channel being free of charge on Azure Bot Service.

## Consequences
- Nothing new in the vault; one table, `teams_channels`.
- The web's connection screen shows Teams like Slack. Its warning that everyone in a channel reads
  the titles is shown for Slack only (`connection-page.tsx`), to extend to Teams.
