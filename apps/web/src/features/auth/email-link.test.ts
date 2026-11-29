import { afterEach, expect, test } from "vitest";
import { keptInvitation, parseEmailLink, takeEmailLink } from "./email-link";

afterEach(() => {
  localStorage.clear();
  sessionStorage.clear();
});

test("only the server's three kinds of link are read", () => {
  expect(parseEmailLink("#/auth/ml_abc")).toEqual({ kind: "auth", token: "ml_abc" });
  expect(parseEmailLink("#/invite/inv_abc")).toEqual({ kind: "invite", token: "inv_abc" });
  expect(parseEmailLink("#/issue/ENG-12")).toEqual({ kind: "issue", identifier: "ENG-12" });
  for (const bad of ["", "#heading", "#/auth/inv_x", "#/invite/x", "#/issue/../x", "#/other/y"]) {
    expect(parseEmailLink(bad), bad).toBeNull();
  }
});

test("an invitation is kept for an hour", () => {
  expect(takeEmailLink({ kind: "invite", token: "inv_a" }, 1000)).toBe("invite");
  expect(keptInvitation(1000 + 59 * 60_000)).toBe("inv_a");
  expect(keptInvitation(1000 + 61 * 60_000)).toBeNull();
});
