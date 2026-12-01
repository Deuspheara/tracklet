import { expect, test } from "vitest";
import { changeLine, kindLabel } from "./describe";

test("says what an app did in a short sentence", () => {
  expect(changeLine("issue", "create")).toBe("Created an issue");
  expect(changeLine("comment", "update")).toBe("Changed a comment");
  expect(changeLine("project_update", "delete")).toBe("Removed a project update");
  expect(changeLine("issue", "covering")).toBe("Changed an issue");
});

test("names the two kinds of app", () => {
  expect(kindLabel("automation")).toMatch(/like you/);
  expect(kindLabel("assistant")).toMatch(/agent rules/);
});
