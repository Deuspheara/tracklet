import { expect, test } from "vitest";
import { safeNext } from "./next-path";

test("only paths of this app are followed after signing in", () => {
  expect(safeNext("/acme/inbox")).toBe("/acme/inbox");
  for (const bad of [
    undefined,
    "",
    "https://evil.test",
    "//evil.test",
    "/\\evil.test",
    "/sign-in",
  ]) {
    expect(safeNext(bad)).toBe("/");
  }
});
