import { renderHook, waitFor } from "@testing-library/react";
import { HttpResponse, http } from "msw";
import type { ReactNode } from "react";
import { expect, test } from "vitest";
import type { IssueDetail } from "@/api/generated";
import { getIssueQueryKey } from "@/api/generated/@tanstack/react-query.gen";
import { ids, issue } from "@/test/fixtures";
import { InWorkspace, testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { useUpdateIssue } from "./mutations";
import { inverse, patchCached } from "./patch";

test("a change shows at once and is undone when the server refuses it", async () => {
  let answer = () => {};
  const held = new Promise<void>((resolve) => {
    answer = resolve;
  });
  server.use(
    http.patch(api(`/workspaces/${ids.ws}/issues/${ids.issue}`), async () => {
      await held;
      return HttpResponse.json({ error: "state belongs to a different team" }, { status: 422 });
    }),
  );
  const client = testClient();
  const key = getIssueQueryKey({ path: { ws: ids.ws, issue: "ENG-1" } });
  client.setQueryData(key, { issue: issue(), children: [] } as unknown as IssueDetail);
  const priority = () => client.getQueryData<IssueDetail>(key)?.issue.priority;

  const { result } = renderHook(() => useUpdateIssue(), {
    wrapper: ({ children }: { children: ReactNode }) => (
      <InWorkspace client={client}>{children}</InWorkspace>
    ),
  });
  result.current(ids.issue, { priority: 1 });
  await waitFor(() => expect(priority()).toBe(1));
  answer();
  await waitFor(() => expect(priority()).toBe(0));
});

test("a cached search result is patched like the lists", () => {
  const search = { items: [issue()], groups: [], total: 1 };
  expect(patchCached(search, ids.issue, { priority: 2 }).items[0]?.priority).toBe(2);
});

test("what a change would take to put back is what stood before", () => {
  expect(inverse(issue(), { priority: 1, assignee_id: ids.ws, due_on: null })).toEqual({
    priority: 0,
    assignee_id: null,
    due_on: null,
  });
});
