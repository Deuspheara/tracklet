import { afterEach, describe, expect, it, vi } from "vitest";
import { formOf, TOUCH_QUERY } from "./form";
import { startForm } from "./use-form";

/** What a device reports, as the media queries the rule reads. */
const device = (width: number, pointer: "fine" | "coarse") => ({
  phone: width <= 767,
  touch: pointer === "coarse",
});

describe("formOf", () => {
  it.each([
    ["a 1440 desktop", 1440, "fine", "desktop"],
    ["a 1366 Chromebook with a touchscreen", 1366, "fine", "desktop"],
    ["a 390 phone", 390, "coarse", "phone"],
    ["a phone-sized desktop window", 600, "fine", "phone"],
    ["a 13 inch iPad in landscape", 1376, "coarse", "tablet"],
    ["an Android tablet in portrait", 800, "coarse", "tablet"],
    ["an iPad mini in portrait", 768, "coarse", "tablet"],
  ] as const)("calls %s a %s", (_, width, pointer, form) => {
    expect(formOf(device(width, pointer))).toBe(form);
  });
});

describe("startForm", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("marks the page and follows the device", () => {
    let touch = false;
    let changed = () => {};
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === TOUCH_QUERY && touch,
      addEventListener: (_: string, listener: () => void) => {
        changed = listener;
      },
      removeEventListener: () => {},
    }));
    const root = document.createElement("html");
    const stop = startForm(root);
    expect(root.dataset.form).toBe("desktop");
    touch = true;
    changed();
    expect(root.dataset.form).toBe("tablet");
    stop();
  });
});
