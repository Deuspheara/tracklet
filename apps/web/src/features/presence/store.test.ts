import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { hear, onArrival, TTL_MS, TYPING_MS, viewersOf } from "./store";

describe("presence", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  const at = (issue: string | null, typing = false, user = "ada") =>
    hear("w", { user_id: user, issue_id: issue, typing });

  it("follows one person from issue to issue until they leave", () => {
    at("one", true);
    expect(viewersOf("w", "one")).toEqual([{ userId: "ada", typing: true }]);
    at("two");
    expect(viewersOf("w", "one")).toEqual([]);
    expect(viewersOf("w", "two")).toHaveLength(1);
    at(null);
    expect(viewersOf("w", "two")).toEqual([]);
  });

  it("forgets whoever falls silent", () => {
    at("one");
    vi.advanceTimersByTime(TTL_MS - 1);
    at("one");
    vi.advanceTimersByTime(TTL_MS - 1);
    expect(viewersOf("w", "one")).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(viewersOf("w", "one")).toEqual([]);
  });

  it("stops saying someone types before it forgets them", () => {
    at("one", true);
    vi.advanceTimersByTime(TYPING_MS);
    expect(viewersOf("w", "one")).toEqual([{ userId: "ada", typing: false }]);
    at(null);
  });

  it("says when someone arrives, once", () => {
    const seen: string[] = [];
    const stop = onArrival((_, issue) => seen.push(issue));
    at("one");
    at("one", true);
    at("two");
    at(null);
    at("two");
    expect(seen).toEqual(["one", "two", "two"]);
    stop();
    at(null);
  });

  it("gives the same list until something changes", () => {
    at("one");
    expect(viewersOf("w", "one")).toBe(viewersOf("w", "one"));
    expect(viewersOf("other", "one")).toBe(viewersOf("w", "none"));
    at(null);
  });
});
