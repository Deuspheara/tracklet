import { afterEach, expect, test, vi } from "vitest";
import { configureApi } from "./client";
import { reflectedBy } from "./freshness";
import { readRecords } from "./record-batch";

/** Answers every request and keeps the addresses asked. */
function serve(answer: (url: URL) => unknown, status = 200) {
  const asked: URL[] = [];
  vi.stubGlobal("fetch", async (request: Request) => {
    const url = new URL(request.url);
    asked.push(url);
    return new Response(JSON.stringify(answer(url)), {
      status,
      headers: { "content-type": "application/json", "x-tracklet-cursor": "7" },
    });
  });
  configureApi("http://tracklet.test");
  return asked;
}

const rows = (of: string) => ({ rows: [{ id: of }] });

afterEach(() => vi.unstubAllGlobals());

test("listings asked for together are one request, and each knows its point", async () => {
  const asked = serve((url) => ({
    listings: (url.searchParams.get("of") ?? "").split(",").map(rows),
  }));
  const [labels, cycles] = await Promise.all([
    readRecords("w", { model: "label" }),
    readRecords("w", { model: "cycle", filter: { field: "team_id", value: "t" } }),
  ]);
  expect(asked.map((u) => u.pathname)).toEqual(["/api/web/workspaces/w/records"]);
  expect(asked[0]?.searchParams.get("of")).toBe("label,cycle:team_id:t");
  expect(labels).toEqual(rows("label"));
  expect(cycles).toEqual(rows("cycle:team_id:t"));
  expect([reflectedBy(labels), reflectedBy(cycles)]).toEqual([7, 7]);
});

test("a listing alone is asked as itself", async () => {
  const asked = serve(() => rows("label"));
  const labels = await readRecords("w", { model: "label" });
  expect(asked.map((u) => u.pathname)).toEqual(["/api/web/workspaces/w/records/label"]);
  expect(reflectedBy(labels)).toBe(7);
});

test("more than one request holds goes in several, and a refusal reaches each", async () => {
  const asked = serve(() => ({ error: "no records `x`" }), 404);
  const all = Array.from({ length: 22 }, () => readRecords("w", { model: "x" }));
  const settled = await Promise.allSettled(all);
  expect(asked).toHaveLength(2);
  expect(settled.every((s) => s.status === "rejected")).toBe(true);
});
