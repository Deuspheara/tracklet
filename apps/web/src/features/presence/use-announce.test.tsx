import { renderHook } from "@testing-library/react";
import { HttpResponse, http } from "msw";
import { expect, test, vi } from "vitest";
import { api, server } from "@/test/server";
import { listening } from "./store";
import { useAnnounce } from "./use-announce";

vi.mock("@/features/workspace/context", () => ({ useWorkspace: () => ({ id: "w1" }) }));

test("says where one is once the others' answers can be heard", async () => {
  const said: unknown[] = [];
  server.use(
    http.post(api("/workspaces/w1/presence"), async ({ request }) => {
      said.push(await request.json());
      return new HttpResponse(null, { status: 204 });
    }),
  );
  const { unmount } = renderHook(() => useAnnounce("i1"));
  await new Promise((done) => setTimeout(done, 50));
  expect(said).toEqual([]);

  listening("w1", true);
  await vi.waitFor(() => expect(said).toEqual([{ issue_id: "i1", typing: false }]));

  unmount();
  await vi.waitFor(() => expect(said.at(-1)).toEqual({ issue_id: null, typing: false }));
  listening("w1", false);
});
