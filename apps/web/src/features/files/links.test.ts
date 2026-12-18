import { describe, expect, it } from "vitest";
import { fileLink, parseFileLink } from "./links";

const id = "00000000-0000-0000-0000-000000000001";

describe("file links", () => {
  it("keep an image's width", () => {
    expect(parseFileLink(fileLink(id))).toEqual({ id, width: 100 });
    expect(parseFileLink(fileLink(id, 25))).toEqual({ id, width: 25 });
  });

  it("refuse what is not an attached file", () => {
    expect(parseFileLink("attachment:nope")).toBeNull();
    expect(parseFileLink(`attachment:${"-".repeat(36)}`)).toBeNull();
    expect(parseFileLink("https://example.com")).toBeNull();
    expect(parseFileLink(null)).toBeNull();
  });
});
