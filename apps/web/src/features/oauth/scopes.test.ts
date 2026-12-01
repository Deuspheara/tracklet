import { describe, expect, it } from "vitest";
import { appOrigin, scopeLines } from "./scopes";

describe("scopeLines", () => {
  it("says each scope once, in order, without what write implies", () => {
    expect(scopeLines(["write", "comment", "read"])).toEqual([
      "Read issues, projects and comments you can see",
      "Create and change issues and projects as you",
    ]);
    expect(scopeLines(["comment"])).toEqual(["Comment as you"]);
    expect(scopeLines(["webhooks", "read"])).toHaveLength(2);
    expect(scopeLines(["admin"])).toEqual([]);
  });
});

describe("appOrigin", () => {
  it("names the domain, or this device", () => {
    expect(appOrigin("zapier.example")).toBe("zapier.example");
    expect(appOrigin(null)).toBe("an app on this device");
  });
});
