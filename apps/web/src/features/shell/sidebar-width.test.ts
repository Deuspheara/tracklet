import { beforeEach, describe, expect, it } from "vitest";
import { SIDEBAR_DEFAULT, storedWidth } from "./sidebar-width";

describe("the sidebar's width", () => {
  beforeEach(() => localStorage.clear());
  it("is the default until chosen, and stays within its limits", () => {
    expect(storedWidth()).toBe(SIDEBAR_DEFAULT);
    localStorage.setItem("tracklet.sidebar", "9000");
    expect(storedWidth()).toBe(360);
    localStorage.setItem("tracklet.sidebar", "nonsense");
    expect(storedWidth()).toBe(SIDEBAR_DEFAULT);
  });
});
