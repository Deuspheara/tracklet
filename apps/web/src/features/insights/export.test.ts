import { describe, expect, it } from "vitest";
import { exportHref } from "./export";

describe("the export address", () => {
  it("asks for what the list shows", () => {
    expect(exportHref("w", { team: "t", filter: '{"a":1}', q: undefined })).toBe(
      "/api/web/workspaces/w/export?team=t&filter=%7B%22a%22%3A1%7D",
    );
  });
});
