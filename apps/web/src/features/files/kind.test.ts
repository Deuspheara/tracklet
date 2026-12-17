import { describe, expect, it } from "vitest";
import { fileKind } from "./kind";

describe("file kind", () => {
  it("trusts the name over a type browsers get wrong", () => {
    expect(fileKind("router.ts", "video/mp2t")).toBe("code");
    expect(fileKind("comptes.csv", "application/vnd.ms-excel")).toBe("sheet");
  });

  it("falls back to the type, then to unknown", () => {
    expect(fileKind("photo", "image/png")).toBe("image");
    expect(fileKind("notes", "Text/Plain; charset=utf-8")).toBe("text");
    expect(fileKind("dump.bin", "application/octet-stream")).toBe("unknown");
  });
});
