import { fireEvent, render, screen } from "@testing-library/react";
import { HttpResponse, http } from "msw";
import { describe, expect, it, vi } from "vitest";
import type { Line, Preview } from "@/api/generated";
import { ids } from "@/test/fixtures";
import { InWorkspace, testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { LinkPreviews } from "./link-preview-card";

const LINKS: [string, Preview][] = [
  [
    "https://www.figma.com/design/abc/Panier",
    {
      id: "p1",
      provider: "figma",
      provider_name: "Figma",
      kind: "design",
      title: "Panier",
      author: "Camille",
      has_thumbnail: true,
    },
  ],
  [
    "https://www.loom.com/share/0281766fa2d04bb7",
    {
      id: "p2",
      provider: "loom",
      provider_name: "Loom",
      kind: "video",
      title: "Démo du paiement",
      has_thumbnail: true,
    },
  ],
  [
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    {
      id: "p3",
      provider: "youtube",
      provider_name: "YouTube",
      kind: "video",
      title: "Atelier",
      has_thumbnail: true,
    },
  ],
  [
    "https://vimeo.com/76979871",
    {
      id: "p4",
      provider: "vimeo",
      provider_name: "Vimeo",
      kind: "video",
      title: "Bande-annonce",
      has_thumbnail: false,
    },
  ],
];
const MIRO: [string, Preview] = [
  "https://miro.com/app/board/uXjVOOhH2xA=/",
  {
    id: "p5",
    provider: "miro",
    provider_name: "Miro",
    kind: "board",
    title: "Rétro",
    has_thumbnail: true,
  },
];

const text = (...links: string[]): Line[] =>
  links.map((link) => ({ kind: "paragraph", spans: [{ text: "voir", link }] }));

/** A stand-in for the server's preview route: what it says of each link, and what was asked. */
function standIn(answers: Map<string, Preview | null | "fail">) {
  const asked: string[] = [];
  server.use(
    http.get(api(`/workspaces/${ids.ws}/link-preview`), ({ request }) => {
      const url = new URL(request.url).searchParams.get("url") ?? "";
      asked.push(url);
      const answer = answers.get(url);
      if (answer === "fail") return HttpResponse.json({ message: "bad gateway" }, { status: 502 });
      return HttpResponse.json({ preview: answer ?? null });
    }),
  );
  return asked;
}

const show = (lines: Line[], client = testClient()) =>
  render(
    <InWorkspace client={client}>
      <LinkPreviews lines={lines} />
    </InWorkspace>,
  );

describe("LinkPreviews", () => {
  it("shows a card for each allow-listed provider, its thumbnail through the server", async () => {
    standIn(new Map([...LINKS]));
    show(text(...LINKS.map(([link]) => link)));
    for (const [link, preview] of LINKS) {
      const card = await screen.findByRole("link", { name: new RegExp(preview.title ?? "") });
      expect(card).toHaveAttribute("href", link);
      expect(card).toHaveAttribute("target", "_blank");
      expect(card).toHaveTextContent(preview.provider_name);
      const img = card.querySelector("img");
      if (preview.has_thumbnail) {
        expect(img).toHaveAttribute(
          "src",
          `/api/web/workspaces/${ids.ws}/link-previews/${preview.id}/thumbnail`,
        );
      } else {
        expect(img).toBeNull();
      }
    }
    expect(screen.getByText("Camille", { exact: false })).toBeVisible();
  });

  it("shows Miro too, and asks about each link once however often it is written", async () => {
    const asked = standIn(new Map([MIRO]));
    const client = testClient();
    const { unmount } = show(text(MIRO[0], MIRO[0], "https://example.org/x"), client);
    await screen.findByRole("link", { name: /Rétro/ });
    unmount();
    show(text(MIRO[0]), client);
    await screen.findByRole("link", { name: /Rétro/ });
    expect(asked).toEqual([MIRO[0]]);
  });

  it("leaves the plain link when previews are off or the server fails", async () => {
    const off = "https://vimeo.com/1";
    const failing = "https://vimeo.com/2";
    const asked = standIn(
      new Map<string, Preview | null | "fail">([
        [off, null],
        [failing, "fail"],
      ]),
    );
    const { container } = show(text(off, failing));
    await vi.waitFor(() => expect(asked).toHaveLength(2));
    expect(screen.queryByRole("link")).toBeNull();
    expect(container.querySelector("a")).toBeNull();
  });

  it("falls back to the provider glyph when the thumbnail does not load", async () => {
    const [link, preview] = LINKS[0] as [string, Preview];
    standIn(new Map([[link, preview]]));
    show(text(link));
    const card = await screen.findByRole("link", { name: /Panier/ });
    fireEvent.error(card.querySelector("img") as HTMLImageElement);
    expect(card.querySelector("img")).toBeNull();
    expect(card.querySelector("svg")).not.toBeNull();
  });

  it("asks nothing for icon-only providers or other links", () => {
    const asked = standIn(new Map());
    const { container } = show(
      text(
        "https://docs.google.com/document/d/1",
        "https://www.notion.so/a",
        "https://example.org",
      ),
    );
    expect(container).toBeEmptyDOMElement();
    expect(asked).toEqual([]);
  });
});
