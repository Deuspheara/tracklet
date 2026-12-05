/**
 * Creates (or empties and refills) the database the browser tests use. It has its own name and
 * takes no address from the environment, because seeding with `--reset` erases what is there.
 */
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const NAME = "tracklet_web_app";
const root = fileURLToPath(new URL("../../..", import.meta.url));

function run(command: string, args: string[], env: Record<string, string> = {}): string {
  const result = spawnSync(command, args, {
    cwd: root,
    env: { ...process.env, ...env },
    encoding: "utf8",
    stdio: ["inherit", "pipe", "inherit"],
  });
  if (result.status !== 0) throw new Error(`${command} ${args.join(" ")} failed`);
  return result.stdout;
}

const psql = ["compose", "exec", "-T", "postgres", "psql", "-U", "tracklet", "-d", "postgres"];
if (
  !run("docker", [...psql, "-Atc", `SELECT 1 FROM pg_database WHERE datname = '${NAME}'`]).trim()
) {
  run("docker", [...psql, "-qc", `CREATE DATABASE ${NAME}`]);
}
const args = ["--reset", "--issues", "600", "--comments", "500", "--out", "target/web-seed.json"];
// CI hands over the seed the `server-build` job made; otherwise it is built here.
const built = process.env.TRACKLET_E2E_SEED;
console.log(
  run(built ?? "cargo", built ? args : ["run", "-q", "-p", "seed", "--", ...args], {
    DATABASE_URL: `postgres://tracklet:tracklet@localhost:5432/${NAME}`,
  }),
);
console.log("Restart a running test server: it keeps the old workspace in memory.");
