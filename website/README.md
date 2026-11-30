# The public website

Three static pages (`index.html`, `agents.html`, `install.html`) and what they load from
`static/`. No build step, no outside requests, no analytics. A server serves them at `/`,
`/agents` and `/install` (`deploy/README.md`, "The website").

Preview with the production web server, from the repository's root (`python -m http.server`
works too, with `.html` on the addresses):

```sh
docker run --rm -p 127.0.0.1:8088:80 -e TRACKLET_DOMAIN=localhost -e S3_BUCKET=tracklet-files \
  -v "$PWD/deploy/Caddyfile.tunnel:/etc/caddy/Caddyfile:ro" \
  -v "$PWD/deploy/routes.caddy:/etc/caddy/routes.caddy:ro" \
  -v "$PWD/website:/srv/site:ro" caddy:2-alpine
```

What the pages say must stay true of the app; change them together. In particular: the browser
app has no offline use, and only the built-in agent (and the pull request tool over MCP) waits
for approvals; only a created issue and a linked pull request can be undone.

The three pages share their bar and footer: change a shared part in all of them. No script runs.
Keep pictures plain: no labels, buttons or other things laid over them.

## Where the pictures come from

Pictures are cached for a week, by browsers and by the proxy in front of the server. A picture
that changes under the same name needs a new `?v=` number wherever the pages name it.

- Mac screens: the app's offscreen captures of its fixture data (made up), dark, at scale 2:
  `team`, `board` and `issue` (state `rich`) at 1280x800, `agent` (state `approval`) at 1180x780;
  turned into WebP at full size and 1280 wide with `cwebp`
  (`target/release/tracklet --capture <out.png> --route <r> --size <WxH> --theme dark`).
- `close-*`: parts cut from captures at full size: `agent` (the conversation), `palette` (the
  command menu, 1120x720), `projects` and `cycles` (1120x640), `team-narrow` (the list, for
  phones).
- Phone screens: `apps/mobile/store/screenshots`, resized.
- `static/img/share.jpg`: the top of the `team` capture, 1200x630, for link previews.
- The icon and faces are copies from `assets/` (Inter, licence beside the files).
