import { describe, expect, it } from "vitest";
import type { Line } from "@/api/generated";
import { iconProvider, MAX_CARDS, mayPreview, previewLinks } from "./links";

const para = (...spans: Line["spans"] & object): Line => ({ kind: "paragraph", spans });

describe("previewLinks", () => {
  it("keeps the links of each allow-listed provider, once, in order", () => {
    const lines = [
      para({ text: "maquette", link: "https://www.figma.com/design/abc/Checkout#n=1" }),
      para({ text: "voir https://youtu.be/dQw4w9WgXcQ, puis https://vimeo.com/76979871." }),
      para({ text: "https://www.loom.com/share/0281766fa2d04bb7" }),
      para({ text: "tableau", link: "https://miro.com/app/board/uXjVOOhH2xA=/" }),
      para({ text: "encore", link: "https://www.figma.com/design/abc/Checkout" }),
    ];
    expect(previewLinks(lines)).toEqual([
      "https://www.figma.com/design/abc/Checkout",
      "https://youtu.be/dQw4w9WgXcQ",
      "https://vimeo.com/76979871",
      "https://www.loom.com/share/0281766fa2d04bb7",
    ]);
  });

  it("asks about no other link, nor code", () => {
    const lines: Line[] = [
      para({ text: "doc", link: "https://docs.google.com/document/d/1" }),
      para({ text: "https://figma.com.evil.test/file/a/b https://example.org" }),
      para({ text: "https://vimeo.com/1", code: true }),
      { kind: "code", spans: [{ text: "https://youtu.be/x" }] },
      para({ text: "x", link: "https://user:pw@www.youtube.com/watch?v=1" }),
      para({ text: "x", link: "https://www.youtube.com:8443/watch?v=1" }),
    ];
    expect(previewLinks(lines)).toEqual([]);
  });

  it("stops at a few cards", () => {
    const lines = Array.from({ length: 9 }, (_, i) => para({ text: `https://vimeo.com/${i + 1}` }));
    expect(previewLinks(lines)).toHaveLength(MAX_CARDS);
  });
});

describe("mayPreview and iconProvider", () => {
  it("tell the asked providers from the icon-only ones", () => {
    expect(mayPreview("http://www.youtube.com/watch?v=x")).toBe(true);
    expect(mayPreview("ftp://vimeo.com/1")).toBe(false);
    expect(iconProvider("https://docs.google.com/spreadsheets/d/1")).toBe("google-docs");
    expect(iconProvider("https://acme.notion.site/Page-1")).toBe("notion");
    expect(iconProvider("https://www.dropbox.com/s/abc/plan.pdf")).toBe("dropbox");
    expect(iconProvider("https://www.figma.com/design/a/b")).toBeNull();
  });
});
