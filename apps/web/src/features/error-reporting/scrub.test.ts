import type { ErrorEvent } from "@sentry/react";
import { describe, expect, it } from "vitest";
import shared from "../../../../../crates/telemetry/tests/scrub_cases.json";
import { scrubEvent } from "./scrub";

describe("scrubEvent, by the table of cases every reporter runs", () => {
  for (const c of shared.cases) {
    it(c.name, () => {
      expect(scrubEvent(c.event as unknown as ErrorEvent)).toEqual(c.expected);
    });
  }
});
