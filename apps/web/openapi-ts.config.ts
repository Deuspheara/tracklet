import { defineConfig } from "@hey-api/openapi-ts";

/** The client is generated from the server's own description (`bun run api`). */
export default defineConfig({
  input: "./openapi.json",
  output: "./src/api/generated",
  plugins: [
    "@hey-api/client-fetch",
    "@hey-api/typescript",
    "@hey-api/sdk",
    "@tanstack/react-query",
  ],
});
