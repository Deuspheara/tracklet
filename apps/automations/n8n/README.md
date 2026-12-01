# n8n nodes for Tracklet

`n8n-nodes-tracklet`: the **Tracklet** node (issues: create, update, get, get many, change status, find or
create; comments: add; projects: create, update, get many) and **Tracklet Trigger** (issue created or
updated, comment added, project created or updated, with team and status filters and "only when the
status changes").

## Credentials

**Tracklet API**: the server address (`https://tracklet.tavren.app`, or your own server) and an API key.
Make the key in Tracklet under Settings → API tokens → "Key for an automation tool": it acts as you, in
one workspace, with `read write comment webhooks`. The trigger needs the `webhooks` scope to subscribe.

A server that is not on the public internet cannot call a hosted Tracklet's trigger; for a
self-hosted server, n8n and Tracklet on one network, set `WEBHOOK_ALLOW_PRIVATE=1` on the server (an
admin's key may then subscribe a private address).

The trigger checks Tracklet's signature (`tracklet-signature`, HMAC-SHA256 of the raw body with the
secret returned when the hook was made) and refuses a delivery it cannot check.

## Develop

```
npm install
npm run lint
scripts/connectors_test.sh n8n         # from the repository root; needs `just up`
```

`npm test` builds the package and runs the tests against a server named by `TRACKLET_URL`. They drive the
nodes with a stand-in for n8n's context over a real server; they do not run n8n itself.

## Publish (the owner's)

n8n verification asks for: an MIT licence (set in `package.json`; the rest of this repository is
AGPL-3.0-or-later, so keep or change it on purpose), no runtime dependencies (there are none), a public
repository that matches the `repository` field, publishing from GitHub Actions with a provenance
statement (`n8n-node release`, trusted publishing on npm), English text and `npx
@n8n/scan-community-package n8n-nodes-tracklet` passing. `author.email` is a placeholder
(`support@tracklet.invalid`): put the support address there first. Submit at creators.n8n.io/nodes.
