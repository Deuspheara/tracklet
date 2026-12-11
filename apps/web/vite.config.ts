import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import babel from "@rolldown/plugin-babel";
import { sentryVitePlugin } from "@sentry/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import react, { reactCompilerPreset } from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** The server the dev app talks to. The app itself only ever asks for `/api` on its own origin. */
const api = process.env.TRACKLET_API ?? "http://127.0.0.1:8080";

const git = (...args: string[]) =>
  execFileSync("git", args, { cwd: here("."), encoding: "utf8" }).trim();

/**
 * `tracklet-web@<workspace version>+<build>`, named by `scripts/sentry_release.sh` as for every
 * other surface (docs/sentry.md): the build is `TRACKLET_BUILD_NUMBER`, else the commit time.
 */
function releaseName(): string {
  return execFileSync("sh", [here("../../scripts/sentry_release.sh"), "name", "web"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  }).trim();
}

const release = releaseName();

/**
 * With `TRACKLET_SOURCE_MAPS=1`, a build makes hidden source maps and writes their debug IDs.
 * It needs no token and sends nothing: `scripts/upload-sourcemaps.ts` uploads the maps afterwards
 * and deletes them. Only from a clean checkout, so that the maps are of the code the release
 * names. Without the flag, nothing changes.
 */
const maps = process.env.TRACKLET_SOURCE_MAPS === "1";

function sourceMaps(command: string) {
  if (command !== "build" || !maps) return null;
  if (git("status", "--porcelain") !== "") {
    throw new Error(
      "TRACKLET_SOURCE_MAPS is set but the checkout has changes: commit them first, so that the uploaded source maps are of the released code",
    );
  }
  return sentryVitePlugin({
    telemetry: false,
    // Quiet about the token the plugin does not get here; a failure still throws below.
    silent: true,
    release: { inject: false, create: false, finalize: false },
    sourcemaps: { disable: "disable-upload" },
    errorHandler: (error) => {
      throw error;
    },
  });
}

export default defineConfig(({ command }) => ({
  plugins: [
    tanstackRouter({ target: "react", autoCodeSplitting: true }),
    react(),
    babel({ presets: [reactCompilerPreset()] }),
    tailwindcss(),
    sourceMaps(command),
  ],
  define: { "import.meta.env.TRACKLET_RELEASE": JSON.stringify(release) },
  build: { sourcemap: command === "build" && maps ? "hidden" : false },
  resolve: { alias: { "@": here("./src") } },
  server: {
    port: 5173,
    // The Host header is kept, so the server sees the page's own origin.
    proxy: {
      "/api": { target: api, changeOrigin: false },
      // The server's public pages, which sign-in links to.
      "/terms": { target: api, changeOrigin: false },
    },
    // Icons are shared with the desktop app.
    fs: { allow: [here("."), here("../../assets")] },
  },
  preview: { proxy: { "/api": { target: api, changeOrigin: false } } },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
    setupFiles: ["./src/test/setup.ts"],
  },
}));
