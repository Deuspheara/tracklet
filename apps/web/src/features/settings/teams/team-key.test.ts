import { expect, test } from "vitest";
import { suggestKey } from "./team-key";

test("a key comes from the name", () => {
  expect(suggestKey("Engineering")).toBe("ENG");
  expect(suggestKey("Design systems")).toBe("DS");
  expect(suggestKey("  ")).toBe("");
});
