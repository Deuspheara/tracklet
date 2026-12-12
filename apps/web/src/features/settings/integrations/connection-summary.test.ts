import { expect, test } from "vitest";
import { summaryOf } from "./connections-page";

test("a connector's line is translated, and English is the server's own", () => {
  const sent = "Sent by the server.";
  for (const id of ["github", "gitlab", "sentry", "slack", "teams"]) {
    expect(summaryOf({ id, summary: sent }, "en")).toBe(sent);
    expect(summaryOf({ id, summary: sent }, "fr")).toMatch(/équipe|tickets/);
  }
  // A connector we have no words for keeps the server's.
  expect(summaryOf({ id: "standin", summary: sent }, "fr")).toBe(sent);
});
