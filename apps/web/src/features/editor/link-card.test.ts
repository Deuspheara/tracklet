import { describe, expect, it } from "vitest";
import { linkSite } from "./link-card";

describe("a link on its own line", () => {
  it("is named by its site", () => {
    expect(linkSite("https://www.github.com/a/b")).toBe("GitHub");
    expect(linkSite("http://example.org?x=1")).toBe("example.org");
  });

  it("is not made of words around it, or of no site", () => {
    expect(linkSite("see https://github.com")).toBeNull();
    expect(linkSite("https://localhost/x")).toBeNull();
    expect(linkSite("ftp://example.org")).toBeNull();
  });
});
