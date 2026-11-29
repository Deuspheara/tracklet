import { describe, expect, it } from "vitest";
import { neighbours } from "./siblings";

describe("neighbours", () => {
  it("are those on either side, with the place in the list", () => {
    expect(neighbours(["a", "b", "c"], "b")).toEqual({ previous: "a", next: "c", at: 2, of: 3 });
    expect(neighbours(["a", "b"], "a")).toEqual({ previous: undefined, next: "b", at: 1, of: 2 });
    expect(neighbours(["a"], "z")).toBeNull();
  });
});
