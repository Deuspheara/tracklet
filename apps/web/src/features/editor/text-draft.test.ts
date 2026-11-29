import { describe, expect, test } from "vitest";
import type { Description, Line } from "@/api/generated";
import * as drafts from "./text-draft";

const text = (value: string): Line[] => [{ kind: "paragraph", spans: [{ text: value }] }];
const described = (value: string, version: string): Description => ({
  lines: text(value),
  version,
});
const opened = () => drafts.loaded(drafts.openDraft(described("a", "v1")), text("a"));

describe("saving a description", () => {
  test("loading is not an edit", () => {
    expect(drafts.isDirty(opened())).toBe(false);
    expect(drafts.isDirty(drafts.edited(opened(), text("ab")))).toBe(true);
    expect(drafts.isDirty(drafts.edited(opened(), text("a")))).toBe(false);
  });

  test("a newer text replaces an untouched one", () => {
    const next = drafts.received(opened(), described("theirs", "v2"));
    expect(next.base).toBe("v2");
    expect(next.revision).toBe(1);
    expect(next.shown).toEqual(text("theirs"));
  });

  test("unsaved edits are not replaced", () => {
    const mine = drafts.edited(opened(), text("mine"));
    expect(drafts.received(mine, described("theirs", "v2"))).toBe(mine);
  });

  test("what was typed while saving stays unsaved", () => {
    const typed = drafts.edited(opened(), text("abc"));
    const done = drafts.saved(typed, text("ab"), "v2");
    expect(done.base).toBe("v2");
    expect(drafts.isDirty(done)).toBe(true);
    // The save's own echo from the server changes nothing.
    expect(drafts.received(done, described("ab", "v2"))).toBe(done);
  });

  test("after a refusal, mine is saved over theirs only when chosen", () => {
    const stuck = drafts.refused(drafts.edited(opened(), text("mine")), described("theirs", "v2"));
    expect(stuck.base).toBe("v1");
    const kept = drafts.keepMine(stuck);
    expect(kept.base).toBe("v2");
    expect(kept.conflict).toBeNull();
    expect(drafts.isDirty(kept)).toBe(true);
    const theirs = drafts.adopt(stuck, stuck.conflict as Description);
    expect(theirs.shown).toEqual(text("theirs"));
    expect(drafts.isDirty(theirs)).toBe(false);
  });
});
