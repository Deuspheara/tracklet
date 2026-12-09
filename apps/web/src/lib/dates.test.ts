import { expect, test } from "vitest";
import { formatDate } from "./dates";

const now = new Date(2026, 4, 1).getTime();

test("a moment is shown on the reader's own day, early or late", () => {
  expect(formatDate(new Date(2026, 4, 14, 0, 30).getTime(), now)).toBe("May 14");
  expect(formatDate(new Date(2026, 4, 14, 23, 30).getTime(), now)).toBe("May 14");
});
