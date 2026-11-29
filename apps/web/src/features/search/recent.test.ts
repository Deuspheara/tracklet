import { beforeEach, describe, expect, it } from "vitest";
import { recentSearches, rememberSearch } from "./recent";

describe("recent searches", () => {
  beforeEach(() => localStorage.clear());

  it("keep the newest first, each once, and only a few", () => {
    for (const words of ["a", "b", "c", "d", "e", "f", "g", "b"]) rememberSearch(words);
    expect(recentSearches()).toEqual(["b", "g", "f", "e", "d", "c"]);
  });
});
