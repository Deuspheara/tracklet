import { describe, expect, test } from "vitest";
import { endpoint, installLink, snippet, TOOLS } from "./setup";

const URL_ = "https://tracker.test/mcp";

describe("connecting a coding tool", () => {
  test("the address follows the server and the access", () => {
    expect(endpoint("https://tracker.test/", false)).toBe(URL_);
    expect(endpoint("https://tracker.test", true)).toBe("https://tracker.test/mcp/readonly");
  });

  test("every tool gets the address and the key", () => {
    for (const { id } of TOOLS) {
      const { text } = snippet(id, URL_, "agt_k");
      expect(text).toContain(URL_);
      expect(text).toContain("Bearer agt_k");
    }
  });

  test("the install links carry the whole server", () => {
    const cursor = new URL(installLink("cursor", URL_, "k") as string);
    const config = JSON.parse(atob(cursor.searchParams.get("config") as string));
    expect(config).toEqual({ url: URL_, headers: { Authorization: "Bearer k" } });
    const code = installLink("vscode", URL_, "k") as string;
    expect(JSON.parse(decodeURIComponent(code.split("?")[1] as string))).toMatchObject({
      name: "tracklet",
      url: URL_,
    });
    expect(installLink("claude", URL_, "k")).toBeNull();
  });
});
