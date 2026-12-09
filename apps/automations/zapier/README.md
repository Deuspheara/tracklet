# Tracklet for Zapier

The Zapier app (Platform CLI 19.3.0, Node 22). Hosted server only: `https://tracklet.tavren.app`
(`TRACKLET_URL` overrides it, for tests).

- **Sign-in**: OAuth 2 with PKCE (`enablePkce`) and rotating refresh tokens (`autoRefresh`); scopes
  `read write comment webhooks`. The connection is one person in one workspace; the label is
  "Workspace · Person" from `GET /api/v1/me`.
- **Triggers** (REST hooks, each with a polling list for samples): New Issue, Updated Issue (also
  "only when the status changes"), New Comment, New Project, Updated Project; filters by team and
  status. Hidden triggers fill the dropdowns.
- **Actions**: Create Issue, Update Issue, Change Issue Status, Add Comment to Issue, Create Project,
  Update Project.
- **Searches**: Find Issue (identifier, exact title or text), Find Project; with **Find or Create**.

Zapier does not deduplicate hooks and the server does not tell a Zap what its own connection changed,
so a Zap that creates an issue from a new issue does not loop. Hooks are not signed-checked here
(Zapier's hook URL is the secret); n8n checks the signature.

## Develop

```
npm install
npm run validate                       # zapier-platform validate --without-style
scripts/connectors_test.sh zapier      # from the repository root; needs `just up`
```

## Publish (the owner's)

```
npx zapier-platform login
npx zapier-platform register "Tracklet"          # once
npx zapier-platform env:set 1.0.0 CLIENT_ID=… CLIENT_SECRET=…   # from `server --oauth-client`
npx zapier-platform push
```

The redirect address is on the app's authentication page in Zapier (`zapier-platform describe`):
register exactly that with `server --oauth-client`. Then connect an account in the Zap editor, test
each trigger and action, run `zapier-platform validate` (with login) for the style checks, and
submit the integration for review. Needed for the listing: the icon (`icon.png`), the
support page (`/support`), the API docs (`/docs`) and a test account for Zapier's reviewers.
