import { describe, expect, it } from "vitest";
import type { CodeLink } from "@/api/generated";
import { gitIcon, gitShort, gitState, orderLinks } from "./git-state";

describe("a Sentry issue", () => {
  it("reads as resolved or not, by its short id", () => {
    expect(gitState(3, 3).label).toBe("Resolved");
    expect(gitState(3, 0).label).toBe("Unresolved");
    expect(gitIcon(3, 0)).toBe("issue");
    const link = { kind: 3, repo: "api", number: 101, reference: "API-1A", provider: "sentry" };
    expect(gitShort(link as CodeLink)).toBe("API-1A");
  });
});

describe("gitState", () => {
  it("words a pull request, a commit and a branch as the desktop does", () => {
    expect([0, 1, 2, 3].map((state) => gitState(0, state).label)).toEqual([
      "Open",
      "Draft",
      "Merged",
      "Closed",
    ]);
    expect(gitState(2, 0).label).toBe("Pushed");
    expect(gitState(2, 2).label).toBe("Merged");
    expect(gitState(1, 0)).toEqual({ label: "Branch", color: "text-fg-tertiary" });
    expect(gitState(0, 0).color).toBe("text-ok");
  });
});

const link = (
  id: string,
  kind: number,
  reference: string,
  number = 0,
  provider = "github",
): CodeLink => ({
  id,
  provider,
  kind,
  state: 0,
  repo: "acme/app",
  number,
  title: id,
  reference,
  url: "https://github.com/acme/app",
});

describe("linked code", () => {
  it("is listed as on the desktop: pull requests, then what they do not cover", () => {
    const links = [
      link("commit", 2, "0123456789abcdef"),
      link("covered", 1, "fix"),
      link("older", 0, "fix", 1),
      link("loose", 1, "spike"),
      link("newer", 0, "more", 2),
    ];
    expect(orderLinks(links).map((l) => l.id)).toEqual(["newer", "older", "loose", "commit"]);
    expect(links.map(gitShort)).toEqual(["0123456", "app", "app#1", "app", "app#2"]);
  });
  it("words GitLab's merge requests its way, and keeps its branches apart from GitHub's", () => {
    const merge = link("merge", 0, "fix", 7, "gitlab");
    expect(gitShort(merge)).toBe("app!7");
    const github = link("branch", 1, "fix");
    expect(orderLinks([github, merge]).map((l) => l.id)).toEqual(["merge", "branch"]);
  });
  it("has a picture for each way it can stand", () => {
    expect([0, 1, 2, 3].map((state) => gitIcon(0, state))).toEqual([
      "pull-request",
      "draft",
      "merged",
      "closed",
    ]);
    expect([gitIcon(1, 0), gitIcon(2, 2)]).toEqual(["branch", "commit"]);
  });
});
