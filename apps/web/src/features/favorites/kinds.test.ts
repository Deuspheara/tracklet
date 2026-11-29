import { beforeEach, describe, expect, it } from "vitest";
import { browserFavorites, fields, forgetBrowserFavorites, listed, starring } from "./kinds";

const row = (id: string, kind: number, target: string, at: number) => ({
  id,
  user_id: "me",
  kind,
  target_id: target,
  label: target,
  created_at: at,
});

describe("favorites", () => {
  beforeEach(() => localStorage.clear());

  it("list in the order added, without the phone's bar", () => {
    const rows = [row("b", 1, "project", 2), row("c", 6, "barred", 0), row("a", 0, "view", 1)];
    expect(listed(rows).map((f) => `${f.kind}:${f.id}`)).toEqual(["view:view", "project:project"]);
  });

  it("find the row that stars a thing, never the bar's", () => {
    const rows = [row("bar", 6, "p", 0)];
    expect(starring(rows, "p")).toBeUndefined();
    expect(starring([...rows, row("star", 1, "p", 1)], "p")?.id).toBe("star");
  });

  it("are written as the server's rows", () => {
    expect(fields("me", { kind: "team", id: "t", label: "Eng" }, 7)).toEqual({
      user_id: "me",
      kind: 5,
      target_id: "t",
      label: "Eng",
      created_at: 7,
    });
  });

  it("read what the browser kept before, until it is forgotten", () => {
    const view = { kind: "view", id: "0199f5a0-0000-7000-8000-000000000001", label: "Mine" };
    localStorage.setItem("tracklet.favorites:a", JSON.stringify([view, { ...view, id: "1" }]));
    expect(browserFavorites("a")).toEqual([view]);
    forgetBrowserFavorites("a");
    expect(browserFavorites("a")).toEqual([]);
    localStorage.setItem("tracklet.favorites:a", "{");
    expect(browserFavorites("a")).toEqual([]);
  });
});
