import { describe, expect, it } from "vitest";
import shared from "../../../../../crates/telemetry/tests/scrub_cases.json";
import { MAX_CHARS, scrub } from "./scrub";

describe("scrub, by the cases every reporter shares", () => {
  it("keeps to the shared length", () => {
    expect(MAX_CHARS).toBe(shared.max_chars);
  });

  for (const c of shared.cases) {
    it(c.name, () => {
      expect(scrub(c.input)).toBe(c.output);
    });
  }
});
