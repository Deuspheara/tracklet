# Automation connectors

Thin packages that put Tracklet on Zapier, Make and n8n, over the public API (`docs/api/v1.openapi.json`,
[ADR 0029](../../docs/adr/0029-automation-connectors.md)). Marketplace listings (Zapier, Make) serve
the hosted server only; self-hosted servers use n8n with their own address, or an API key.

| Package | What | Tests |
|---|---|---|
| [`zapier`](zapier/README.md) | Zapier app: 5 instant triggers, 6 actions, 2 searches, 2 find-or-create | 12, real server |
| [`make`](make/README.md) | Make custom app as data, and the script that writes it to Make | 8, offline |
| [`n8n`](n8n/README.md) | n8n action node, webhook trigger, credential | 11, real server |

Every package sends the same things: a trigger subscribes at `POST /api/v1/webhooks` with its
filters (`actions`, `team`, `state`, `status`, `changed`) and removes the subscription when it is
turned off; actions are `POST/PATCH /api/v1/issues…` and `/projects…`; dropdowns read `/teams`,
`/statuses`, `/members`, `/labels`, `/projects`.

## Run the tests

`just up` for the services, then:

```
(cd apps/automations/zapier && npm install)
(cd apps/automations/n8n && npm install)
scripts/connectors_test.sh zapier n8n        # starts a server on a scratch database
(cd apps/automations/make && npm test)       # needs no server
```

The Zapier and n8n tests drive the packages' code against a real server, including real hook
deliveries (they wait for the server's five-second hook job). They do not run the platforms.

## What waits for the owner

Nothing here creates an account, publishes or submits.

1. **Register our OAuth client for each platform** (Zapier and Make), on the hosted server:
   `server --oauth-client Zapier <redirect address from Zapier's authentication page>`
   and `server --oauth-client Make https://www.make.com/oauth/cb/app` (inside the container, with
   `deploy/ctl.sh`). The id and secret are printed once.
2. **Zapier**: a developer account; `zapier-platform register`, then `push`; set the environment
   variables `CLIENT_ID` and `CLIENT_SECRET`; test the connection and each trigger in the Zap editor;
   then the public review. See [zapier/README.md](zapier/README.md).
3. **Make**: a Make account with the app SDK enabled; an API key with `sdk-apps:read` and
   `sdk-apps:write`; run `src/upload.mjs --live` (README); set the connection's common data; bind
   webhooks and triggers; test; then the review. See [make/README.md](make/README.md).
4. **n8n**: an npm account and the repository the package is published from (verification wants a
   public repository, a GitHub Actions publish with provenance and the MIT licence of the package);
   a support address in `package.json` (a placeholder is there); the Creator Portal submission.
   See [n8n/README.md](n8n/README.md).
5. Links every listing asks for, on the hosted server: the support page (`/support`) and the API
   docs (`/docs`). Zapier's icon is `zapier/icon.png`.

## Not checked against the platforms

The PKCE parameters each platform sends (Zapier's method is not documented; Make's `base64url(sha256(…))`
is its own documented example), the Make IML expressions (`if`, `ifempty`, `addSeconds`), the
section files accepted by Make's API, Zapier's static checks that need a login (`zapier-platform
validate` without `--without-style`), and the n8n node inside n8n itself.
