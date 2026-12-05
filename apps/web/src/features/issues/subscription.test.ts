import { expect, test } from "vitest";
import { subscriptionToast } from "./subscription";

test("a change of what you follow is told by the issue, or by how many", () => {
  expect(subscriptionToast([{ identifier: "ENG-12" }], true)).toBe("Subscribed to ENG-12");
  expect(subscriptionToast([{ identifier: "A-1" }, { identifier: "A-2" }], false)).toBe(
    "Unsubscribed from 2 issues",
  );
});
