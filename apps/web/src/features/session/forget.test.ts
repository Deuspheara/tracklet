import { afterEach, expect, test, vi } from "vitest";
import { record, takeBack } from "@/features/undo/store";
import { announceSignOut, forgetPerson, onSignOutElsewhere } from "./forget";

afterEach(() => localStorage.clear());

const keys = [
  "tracklet.theme",
  "tracklet.sidebar",
  "tracklet.sidebar.folded",
  "tracklet.recent-searches",
  "tracklet.favorites:w1",
  "tracklet.display:/acme/my-issues",
  "tracklet.inbox-rule",
  "tracklet.invitation",
  "someone-else",
];
const fill = () => {
  for (const key of keys) localStorage.setItem(key, "x");
};

test("keeps only how the device looks, and what is not the app's", () => {
  fill();
  forgetPerson();
  expect(Object.keys(localStorage).sort()).toEqual([
    "someone-else",
    "tracklet.sidebar",
    "tracklet.theme",
  ]);
});

test("can keep an invitation that waits for another address", () => {
  fill();
  forgetPerson({ keepInvitation: true });
  expect(localStorage.getItem("tracklet.invitation")).toBe("x");
  expect(localStorage.getItem("tracklet.recent-searches")).toBeNull();
});

test("forgets what could be undone", () => {
  record("w1", { kind: "archive", what: "TRK-1", ids: ["i1"] });
  forgetPerson();
  expect(takeBack("w1")).toBeUndefined();
});

test("tells the other tabs, until they stop listening", async () => {
  const heard = vi.fn();
  const stop = onSignOutElsewhere(heard);
  announceSignOut();
  await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1));
  stop();
});
