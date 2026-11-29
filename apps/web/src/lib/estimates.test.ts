import { describe, expect, it } from "vitest";
import { estimateChoices, estimateLabel, FIBONACCI, TSHIRT } from "./estimates";

describe("estimates", () => {
  it("offers and names the values of each scale", () => {
    expect(estimateChoices(FIBONACCI)).toContain(13);
    expect(estimateChoices(TSHIRT)).toEqual([1, 2, 3, 4, 5]);
    expect(estimateLabel(4, TSHIRT)).toBe("L");
    expect(estimateLabel(1, FIBONACCI)).toBe("1 point");
    expect(estimateLabel(8, FIBONACCI)).toBe("8 points");
  });
});
