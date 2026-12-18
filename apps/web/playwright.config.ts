/**
 * End to end: the production build against a real server and a seeded database. Needs the
 * development services (`just up`) and, once, `bun run e2e:seed`. See README.md.
 */
import { defineConfig, devices } from "@playwright/test";

const database = "postgres://tracklet:tracklet@localhost:5432/tracklet_web_app";
const api = "http://127.0.0.1:8097";
const web = "http://127.0.0.1:4173";

export default defineConfig({
  testDir: "./e2e",
  // CI runs the slowest files in parts of their own and the rest in one more (TRACKLET_E2E_SKIP,
  // comma-separated file names): a new file lands in that last part by itself.
  testIgnore: (process.env.TRACKLET_E2E_SKIP ?? "").split(",").filter(Boolean),
  // Slow checks that pull requests leave to the nightly workflow carry the tag `@nightly`.
  // TRACKLET_E2E_NIGHTLY=1 runs just them, =all everything.
  grep: process.env.TRACKLET_E2E_NIGHTLY === "1" ? /@nightly/ : undefined,
  grepInvert: process.env.TRACKLET_E2E_NIGHTLY ? undefined : /@nightly/,
  // The tests share one database and watch each other's changes arrive.
  workers: 1,
  reporter: [["list"]],
  use: { baseURL: web, ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } },
  webServer: [
    {
      // CI hands over the server the `server-build` job made; otherwise it is built here.
      command: process.env.TRACKLET_E2E_SERVER
        ? JSON.stringify(process.env.TRACKLET_E2E_SERVER)
        : "cargo run -q -p server",
      cwd: "../..",
      url: `${api}/healthz`,
      reuseExistingServer: true,
      timeout: 600_000,
      env: {
        DATABASE_URL: database,
        DEV_AUTH: "1",
        BIND_ADDR: "127.0.0.1:8097",
        // A name, not a number, or there are no passkeys: e2e/passkeys.spec.ts opens `localhost`.
        PUBLIC_URL: "http://localhost:8097",
        // The sign-in test asks for a mail on every run.
        AUTH_MAIL_PER_IP: "1000",
        AUTH_VERIFY_PER_IP: "1000",
        // The development object store, for attached files.
        S3_ENDPOINT: "http://localhost:9000",
        S3_ACCESS_KEY: "minioadmin",
        S3_SECRET_KEY: "minioadmin",
      },
    },
    {
      // CI hands over the `web` job's build (TRACKLET_E2E_DIST); otherwise it is built here.
      command: `${process.env.TRACKLET_E2E_DIST ? "" : "bun run build && "}bunx vite preview --host 127.0.0.1 --port 4173 --strictPort --bypass-lock`,
      url: web,
      reuseExistingServer: false,
      timeout: 180_000,
      env: { TRACKLET_API: api },
    },
  ],
});
