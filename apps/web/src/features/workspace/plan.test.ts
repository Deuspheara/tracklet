import { expect, test } from "vitest";
import { type Change, changeOf, type Held, merge, plan } from "./invalidation";

/** Someone renamed the issue `a`. */
const renamed: Change = changeOf({
  models: ["issue", "issue_activity", "issue_history"],
  changed: { issue: ["a"], issue_activity: ["act"], issue_history: ["h"] },
  removed: {},
  issues: ["a"],
  fields: { a: ["title"] },
  cursor: 5,
  resync: false,
});
const moved: Change = { ...renamed, fields: { a: ["state_id"] } };

const list = (query: Held["query"], ids = ["a", "b"]): Held => ({
  id: "listIssues",
  query,
  data: { pages: [{ items: ids.map((id) => ({ id })) }], pageParams: [null] },
});

test("a renamed issue is read once into the lists that show it", () => {
  expect(plan(list({}), renamed)).toEqual({ patch: ["a"] });
  expect(plan(list({}, ["b"]), renamed)).toBe("keep");
  const search = { id: "listIssues", data: { items: [{ id: "a" }] } } as const;
  expect(plan(search, renamed)).toEqual({ patch: ["a"] });
});

test("a list is read again when words can move an issue in it", () => {
  const display = (ordering: string) => ({ display: JSON.stringify({ ordering }) });
  expect(plan(list({ q: "old" }), renamed)).toBe("refetch");
  expect(plan(list(display("Updated")), renamed)).toBe("refetch");
  expect(plan(list(display("Title")), renamed)).toBe("refetch");
  expect(plan(list(display("Priority")), renamed)).toEqual({ patch: ["a"] });
  const titled = { clauses: [{ f: "title", o: "is", v: [{ t: "x" }] }] };
  expect(plan(list({ filter: JSON.stringify(titled) }), renamed)).toBe("refetch");
});

test("a changed property, a new issue and an unnamed change read lists again", () => {
  expect(plan(list({}), moved)).toBe("refetch");
  expect(plan(list({}), { ...renamed, fields: {} })).toBe("refetch");
  expect(plan(list({}), { ...renamed, unnamed: ["issue"] })).toBe("refetch");
  expect(plan(list({}), { ...renamed, removed: { issue: ["b"] } })).toBe("refetch");
  expect(plan(list({}), { ...renamed, models: ["label"], issues: null })).toBe("refetch");
});

test("only the page of a touched issue is read again, and an inbox that names it", () => {
  const page = (id: string, parent?: string): Held => ({
    id: "getIssue",
    data: { issue: { id }, parent: parent && { id: parent }, children: [], relations: [] },
  });
  for (const change of [renamed, moved]) {
    expect(plan(page("a"), change)).toBe("refetch");
    expect(plan(page("child", "a"), change)).toBe("refetch");
    expect(plan(page("z"), change)).toBe("keep");
    expect(
      plan({ id: "getInbox", data: { items: [{ id: "n", issue: { id: "z" } }] } }, change),
    ).toBe("keep");
  }
  // Not knowing which pages show it, every page is read again.
  expect(plan(page("z"), { ...moved, issues: null })).toBe("refetch");
});

test("counts stand when only words changed", () => {
  for (const id of ["listProjects", "listCycles", "getProgress"] as const) {
    expect(plan({ id, data: [] }, renamed)).toBe("keep");
    expect(plan({ id, data: [] }, moved)).toBe("refetch");
  }
  expect(plan({ id: "listRecords", model: "issue", data: {} }, renamed)).toBe("refetch");
  expect(plan({ id: "listRecords", model: "label", data: {} }, renamed)).toBe("keep");
});

test("changes heard together are one, and keep only what both could name", () => {
  const again = merge(renamed, { ...renamed, fields: { a: ["description"] } });
  expect(again.fields).toEqual({ a: ["title", "description"] });
  expect(again.issues).toEqual(["a"]);
  // One of them made the issue: nothing can be said of its fields.
  const made = merge({ ...renamed, fields: {} }, renamed);
  expect(made.fields).toEqual({});
  expect(plan(list({}), made)).toBe("refetch");
  expect(merge(renamed, { ...renamed, issues: null }).issues).toBeNull();
});

test("the frame's counts are read again only when one of them may have moved", () => {
  const shell: Held = { id: "getShell", data: { unread: 0 } };
  // Neither new words nor a new status brings an issue to a queue or takes it away.
  expect(plan(shell, renamed)).toBe("keep");
  expect(plan(shell, moved)).toBe("keep");
  for (const change of [
    { ...moved, fields: { a: ["team_id"] } },
    { ...moved, fields: { a: ["archived_at"] } },
    { ...moved, fields: {} },
    { ...moved, unnamed: ["issue"] },
    { ...moved, removed: { issue: ["b"] } },
    { ...moved, models: ["issue", "notification"] },
    { ...moved, models: ["view"] },
  ]) {
    expect(plan(shell, change)).toBe("refetch");
  }
  expect(plan(shell, { ...moved, models: ["label"] })).toBe("keep");
});

test("a branch set on an issue reads again only that issue's page (TRK-208)", () => {
  const branched: Change = changeOf({
    models: ["issue_workspace"],
    changed: { issue_workspace: ["w"] },
    removed: {},
    issues: ["a"],
    fields: {},
    cursor: 6,
    resync: false,
  });
  const page = (id: string): Held => ({
    id: "getIssue",
    data: { issue: { id }, children: [], relations: [] },
  });
  expect(plan(page("a"), branched)).toBe("refetch");
  expect(plan(page("z"), branched)).toBe("keep");
  expect(plan(list({}), branched)).toBe("keep");
});

test("a new version of a description reads again only its issue's page (TRK-209)", () => {
  const edited: Change = changeOf({
    models: ["issue_description_version"],
    changed: { issue_description_version: ["v"] },
    removed: {},
    issues: ["a"],
    fields: {},
    cursor: 7,
    resync: false,
  });
  const page = (id: string): Held => ({
    id: "getIssue",
    data: { issue: { id }, children: [], relations: [] },
  });
  expect(plan(page("a"), edited)).toBe("refetch");
  expect(plan(page("z"), edited)).toBe("keep");
  expect(plan(list({}), edited)).toBe("keep");
});

test("following an issue reads again its page and the lists of what one follows (TRK-194)", () => {
  const followed: Change = changeOf({
    models: ["issue_subscription"],
    changed: { issue_subscription: ["s"] },
    removed: {},
    issues: ["a"],
    fields: {},
    cursor: 8,
    resync: false,
  });
  const page = (id: string): Held => ({
    id: "getIssue",
    data: { issue: { id }, children: [], relations: [] },
  });
  expect(plan(page("a"), followed)).toBe("refetch");
  expect(plan(page("z"), followed)).toBe("keep");
  // My issues, Subscribed, and a list filtered by subscriber can gain or lose an issue.
  expect(plan(list({ subscribed: true }, ["b"]), followed)).toBe("refetch");
  const bySubscriber = { clauses: [{ f: "subscriber", o: "is", v: [{ t: "me" }] }] };
  expect(plan(list({ filter: JSON.stringify(bySubscriber) }, ["b"]), followed)).toBe("refetch");
  // Any other list keeps where its issues stand.
  expect(plan(list({}, ["b"]), followed)).toBe("keep");
});
