import { describe, expect, it } from "vitest";
import { linkIssues } from "./link-issues";

describe("linkIssues", () => {
  const link = (text: string) => linkIssues(text, ["ENG", "DES"]);

  it("links the identifiers of the workspace's teams", () => {
    expect(link("Next: ENG-12 and DES-3.")).toBe(
      "Next: [ENG-12](#issue:ENG-12) and [DES-3](#issue:DES-3).",
    );
    expect(link("ABC-1 is nobody's, and XENG-1 is not one")).toBe(
      "ABC-1 is nobody's, and XENG-1 is not one",
    );
  });

  it("leaves code, links and addresses as written", () => {
    const text = "`ENG-1` [ENG-2](https://x.test) https://x.test/ENG-3\n```\nENG-4\n```";
    expect(link(text)).toBe(text);
  });

  it("leaves a block of code that is still being written", () => {
    expect(link("```\nENG-4")).toBe("```\nENG-4");
  });
});
