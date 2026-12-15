import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { SIDEBAR_DEFAULT, storedWidth, useSidebarOpen } from "./sidebar-width";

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

describe("whether the sidebar is open", () => {
  beforeEach(() => localStorage.clear());
  it("is open until folded, then stays as left", () => {
    const first = renderHook(() => useSidebarOpen());
    expect(first.result.current[0]).toBe(true);
    act(() => first.result.current[1]());
    expect(first.result.current[0]).toBe(false);
    expect(renderHook(() => useSidebarOpen()).result.current[0]).toBe(false);
    act(() => first.result.current[1]());
    expect(renderHook(() => useSidebarOpen()).result.current[0]).toBe(true);
  });
});
