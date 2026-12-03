import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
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
 * `tracklet-web@<workspace version>+<build>` (docs/sentry.md): the build is
 * `TRACKLET_BUILD_NUMBER`, else the commit time in Unix seconds.
 */
function releaseName(): string {
  const cargo = readFileSync(here("../../Cargo.toml"), "utf8");
  const version = /\[workspace\.package\][^[]*?^version = "([^"]+)"/m.exec(cargo)?.[1] ?? "0.0.0";
  let build = process.env.TRACKLET_BUILD_NUMBER;
  if (!build) {
    try {
      build = git("log", "-1", "--format=%ct");
    } catch {
      // Not a checkout: a build of its own.
      build = "0";
    }
  }
  return `tracklet-web@${version}+${build}`;
}

const release = releaseName();

/**
 * With `SENTRY_AUTH_TOKEN` (and `SENTRY_ORG`), a build makes hidden source maps, uploads them to
 * the `tracklet-web` project and deletes them: none is served. Only from a clean checkout, so
 * that the maps are of the code the release names. Without the token, nothing changes.
 */
function sourceMaps(command: string) {
  const authToken = process.env.SENTRY_AUTH_TOKEN;
  if (command !== "build" || !authToken) return null;
  const org = process.env.SENTRY_ORG;
  if (!org) throw new Error("SENTRY_AUTH_TOKEN is set: set SENTRY_ORG too");
  if (git("status", "--porcelain") !== "") {
    throw new Error(
      "SENTRY_AUTH_TOKEN is set but the checkout has changes: commit them first, so that the uploaded source maps are of the released code",
    );
  }
  return sentryVitePlugin({
    org,
    project: process.env.SENTRY_PROJECT ?? "tracklet-web",
    authToken,
    telemetry: false,
    release: { name: release, inject: false, setCommits: false },
    sourcemaps: { filesToDeleteAfterUpload: ["dist/**/*.map"] },
    // A failed upload stops the ship, rather than leave the release without readable traces.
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
  build: { sourcemap: command === "build" && process.env.SENTRY_AUTH_TOKEN ? "hidden" : false },
  resolve: { alias: { "@": here("./src") } },
  server: {
    port: 5173,
    // The Host header is kept, so the server sees the page's own origin.
    proxy: { "/api": { target: api, changeOrigin: false } },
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
