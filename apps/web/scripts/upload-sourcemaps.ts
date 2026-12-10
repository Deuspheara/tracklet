/**
 * Uploads the source maps of `dist/` to Sentry and deletes them: none is served. Run after a build
 * with `TRACKLET_SOURCE_MAPS=1`, with `SENTRY_AUTH_TOKEN` and `SENTRY_ORG`; it is the one step
 * that gets the token. `deploy/ship_app.sh` runs it.
 */
import { execFileSync } from "node:child_process";
import { readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createSentrySDK } from "sentry";

const dist = fileURLToPath(new URL("../dist", import.meta.url));

const token = process.env.SENTRY_AUTH_TOKEN;
const org = process.env.SENTRY_ORG;
if (!token || !org) throw new Error("set SENTRY_AUTH_TOKEN and SENTRY_ORG");
const project = process.env.SENTRY_PROJECT ?? "tracklet-web";

const maps = readdirSync(dist, { recursive: true, encoding: "utf8" })
  .filter((name) => name.endsWith(".map"))
  .map((name) => join(dist, name));
if (maps.length === 0)
  throw new Error("no source maps in dist/: build with TRACKLET_SOURCE_MAPS=1");

// The name the build gave the page (`vite.config.ts`).
const release = execFileSync(
  "sh",
  [fileURLToPath(new URL("../../../scripts/sentry_release.sh", import.meta.url)), "name", "web"],
  { encoding: "utf8" },
).trim();

// A failed call throws and stops the ship, rather than leave the release without readable traces.
const sentry = createSentrySDK({ token, org, project, url: process.env.SENTRY_URL });
await sentry.release.create({ orgVersion: release, project });
// As they are: the build wrote the debug IDs. Rewriting would move the code against what is
// served.
await sentry.sourcemap.upload({ directory: dist, release, noRewrite: true });
await sentry.release.finalize({ orgVersion: release });
for (const map of maps) rmSync(map);
console.log(`uploaded ${maps.length} source maps for ${release}`);
