import { describe, expect, it } from "vitest";
import { branchName, slugify } from "./branch";

describe("branchName", () => {
  it("matches the desktop's default", () => {
    expect(slugify("Fix: the  login -- bug!")).toBe("fix-the-login-bug");
    expect(slugify("  ---  ")).toBe("");
    expect(slugify("a".repeat(100))).toHaveLength(48);
    expect(branchName("Ada", "ENG-12", "Fix login bug")).toBe("ada/eng-12-fix-login-bug");
  });
});
