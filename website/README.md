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
Keep pictures plain: no labels, buttons or other things laid over them. The captions and
pointer of the feature videos are part of the videos themselves. No AI-made pictures or videos.

## Where the pictures come from

Pictures, fonts and videos are cached for a week, by browsers and by the proxy in front of the
server. A file that changes under the same name needs a new `?v=` number wherever the pages and
`site.css` name it.

Each picture is there twice: AVIF, which the pages offer first, and WebP for browsers without it
(`avifenc -q 60 -s 3 -y 444 <png> <name>.avif`, from the same source as the WebP).

- Mac screens: the app's offscreen captures of its fixture data (made up), dark, at scale 2:
  `team` (state `rich`) at 1280x800, `agent` (state `approval`) at 1180x780;
  turned into WebP at full size and 1280 wide with `cwebp`
  (`target/release/tracklet --capture <out.png> --route <r> --size <WxH> --theme dark`).
- `close-*`: parts cut from captures at full size: `agent` (the conversation) and `team-narrow`
  (the list, for phones).
- Phone screens: `apps/mobile/store/screenshots`, resized.
- `static/img/share.jpg`: the top of the `team` capture, 1200x630, for link previews.
- The icon is a copy from `assets/`. The fonts are `assets/fonts/` (Inter, licence beside the
  files) cut down to Western Latin, punctuation, arrows and ⌘, as WOFF2. A page that needs
  another character needs the fonts made again:

  ```sh
  pyftsubset assets/fonts/Inter-Medium.ttf --flavor=woff2 --layout-features+=tnum \
    --unicodes="U+0000-00FF,U+0131,U+0152-0153,U+2000-206F,U+20AC,U+2122,U+2190-2193,U+2212,U+2318,U+21A9,U+23CE" \
    --output-file=website/static/fonts/Inter-Medium.woff2
  ```

## The feature videos

The home page's Plan, Write, Delegate and Move sections each show a video of the real browser
app, not drawn screens and nothing AI-made. `apps/web/scripts/site-film.ts` starts its own
server, worker, database (`tracklet_site`, dropped on each run) and containers, fills a made-up
workspace and records the browser while it types and clicks. `site-film-cut.ts` edits each
recording: camera, pointer, captions, and no waiting.

```sh
# from apps/web, with Postgres running; needs Docker, ffmpeg, cwebp and Playwright's Chromium
bun install && node scripts/site-film.ts          # FILM=plan,move films only those
```

It writes to `static/film/` each video wide and square for phones, as AV1 (`*-av1.mp4`) and as
H.264, and the `.webp` shown before it plays (needs an ffmpeg with `libsvtav1` and `libx264`). The agent's model is a stand-in with scripted replies (`scripts/site-film-model.ts`), so a
run costs nothing; the approval and the changes it makes are the app's own. The app's passing
notices are left out of the Write and Move videos.

The videos are silent, loop, and can be paused. With reduced motion the still is shown and the
video is a link. `loading="lazy"` keeps a video and its still from loading until the visitor is
near it in browsers that support it for video (Chromium so far); Safari and Firefox load them
with the page.
