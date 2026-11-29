import { describe, expect, it } from "vitest";
import { initialForm } from "@/features/issues/create/form";
import { directory, ids } from "@/test/fixtures";
import { fromDraft, readDraft, toDraft } from "./model";

describe("drafts", () => {
  it("come back as they were saved", () => {
    const form = {
      ...initialForm(directory, {}),
      title: "Later",
      dueOn: 5,
      repeat: { unit: 1, every: 2 },
    };
    expect(fromDraft(directory, readDraft(JSON.stringify(toDraft(form, "text"))))).toEqual(form);
  });

  it("drop what is gone, and read a desktop draft with little in it", () => {
    const form = fromDraft(directory, readDraft('{"team":"gone","assignee":"gone","title":"x"}'));
    expect(form).toMatchObject({ teamId: ids.team, assigneeId: null, title: "x" });
    expect(readDraft("{").title).toBe("");
  });
});
