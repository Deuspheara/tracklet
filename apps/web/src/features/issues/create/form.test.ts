import { expect, test } from "vitest";
import { directory, ids } from "@/test/fixtures";
import { defaultState, initialForm, newIssueSchema, toRequest } from "./form";

test("a new issue starts in the todo status of the person's team", () => {
  const form = initialForm(directory, {});
  expect(form.teamId).toBe(ids.team);
  expect(form.stateId).toBe(ids.todo);
  expect(defaultState(directory, "unknown")).toBe("");
});

test("what the screen asked for wins", () => {
  const form = initialForm(directory, { stateId: ids.progress, projectId: ids.project });
  expect(form).toMatchObject({ stateId: ids.progress, projectId: ids.project });
});

test("a blank title is refused and a good one is trimmed", () => {
  const form = { ...initialForm(directory, {}), title: "   " };
  expect(newIssueSchema.safeParse(form).success).toBe(false);
  const request = toRequest({ ...form, title: " Fix " }, [], { parentId: ids.issue });
  expect(request).toMatchObject({ title: "Fix", parent_id: ids.issue });
});
