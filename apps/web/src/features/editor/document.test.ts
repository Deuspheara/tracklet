import { Editor } from "@tiptap/core";
import { describe, expect, test } from "vitest";
import type { Line, LineKind, Span } from "@/api/generated";
import { docToLines, isBlank, linesToDoc, sameLines } from "./document";
import { editorExtensions } from "./extensions";

const line = (kind: LineKind, text = "", extra: Partial<Line> = {}): Line => ({
  kind,
  spans: text ? [{ text }] : [],
  ...extra,
});

/** Through a real editor, so the schema has its say about the document. */
function through(lines: Line[]): Line[] {
  const editor = new Editor({ extensions: editorExtensions(), content: linesToDoc(lines) });
  const back = docToLines(editor.getJSON());
  editor.destroy();
  return back;
}

const expectKept = (lines: Line[]) => {
  const back = through(lines);
  expect(back).toEqual(expect.any(Array));
  expect(sameLines(back, lines), JSON.stringify(back, null, 1)).toBe(true);
};

describe("a stored text survives the editor", () => {
  test("every kind of line", () => {
    expectKept([
      line("heading1", "One"),
      line("heading2", "Two"),
      line("heading3", "Three"),
      line("paragraph", "# not a heading, > not a quote"),
      line("paragraph"),
      line("bullet", "a"),
      line("bullet", "nested", { indent: 1 }),
      line("numbered", "then numbered", { indent: 1 }),
      line("bullet", "back"),
      line("numbered", "one"),
      line("todo", "open"),
      line("done", "ticked"),
      line("quote", "said"),
      line("quote", "twice"),
      line("code", "let a = 1;"),
      line("code"),
      line("code", "  indented"),
      line("divider"),
      line("diagram", "graph TD; A-->B"),
      line("table", "a\tb"),
      line("table", "1\t"),
      line("toggle", "More"),
      line("detail", "inside"),
      line("image", "A picture", {
        spans: [{ text: "A picture", link: "attachment:00000000-0000-0000-0000-000000000001" }],
      }),
      line("paragraph", "end"),
    ]);
  });

  test("styles, links and mentions", () => {
    const spans: Span[] = [
      { text: "plain " },
      { text: "both", bold: true, italic: true },
      { text: "gone", strike: true },
      { text: "x()", code: true },
      { text: "docs", link: "https://example.test/a?b=1" },
      { text: "@Ada", mention: "u:00000000-0000-0000-0000-000000000007" },
    ];
    expectKept([{ kind: "paragraph", spans }]);
    expectKept([{ kind: "table", spans: [{ text: "a\t" }, { text: "b", bold: true }] }]);
  });

  test("texts ending in a block", () => {
    for (const kind of ["bullet", "todo", "code", "quote", "table"] as const) {
      expectKept([line("paragraph", "a"), line(kind, "b")]);
    }
    expectKept([line("paragraph", "a"), line("divider")]);
  });

  test("an empty text", () => {
    expect(through([])).toEqual([]);
  });
});

test("a link that would run script is dropped", () => {
  const editor = new Editor({ extensions: editorExtensions() });
  editor.commands.setContent('<p><a href="javascript:alert(1)">x</a></p>');
  expect(docToLines(editor.getJSON())).toEqual([{ kind: "paragraph", spans: [{ text: "x" }] }]);
  editor.destroy();
});

test("a break inside a paragraph starts a new line", () => {
  const editor = new Editor({ extensions: editorExtensions() });
  editor.commands.setContent("<p>one<br>two</p>");
  expect(docToLines(editor.getJSON()).map((l) => l.spans?.[0]?.text)).toEqual(["one", "two"]);
  editor.destroy();
});

test("blank and sameness", () => {
  expect(isBlank([line("paragraph", "  "), line("divider")])).toBe(true);
  expect(isBlank([line("paragraph", "x")])).toBe(false);
  expect(sameLines([line("paragraph", "x")], [{ ...line("paragraph", "x"), indent: 0 }])).toBe(
    true,
  );
  expect(sameLines([line("paragraph", "x")], [line("quote", "x")])).toBe(false);
});
