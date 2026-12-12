import { describe, expect, it } from "vitest";
import { ADMIN, mayDelete, OWNER } from "./roles";

describe("who is offered Delete", () => {
  const member = { user_id: "me", role: 1 };

  it("a member, on what they created", () => {
    expect(mayDelete(member, "me")).toBe(true);
    expect(mayDelete(member, "someone else")).toBe(false);
    expect(mayDelete(member, undefined)).toBe(false);
  });

  it("admins and owners, on anything", () => {
    for (const role of [ADMIN, OWNER]) {
      expect(mayDelete({ user_id: "me", role }, undefined)).toBe(true);
    }
  });
});
