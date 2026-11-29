/**
 * The two directions between the stored text (a list of lines, each with a block kind) and the
 * editor's document (a tree of nodes). Pure, and lossless: every kind has a node, so what the
 * desktop wrote comes back as it was unless someone edits it.
 */
import type { JSONContent } from "@tiptap/core";
import type { Line, LineKind, Span } from "@/api/generated";

/** Node names this app adds to the editor (see `nodes.ts`). */
export const TOGGLE = "toggleSummary";
export const DETAIL = "toggleDetail";
export const IMAGE = "imageLine";

const HEADINGS: LineKind[] = ["heading1", "heading2", "heading3"];
const CELL = "\t";

// ---------- lines to document ----------

function textNode(span: Span): JSONContent {
  const marks: NonNullable<JSONContent["marks"]> = [];
  if (span.bold) marks.push({ type: "bold" });
  if (span.italic) marks.push({ type: "italic" });
  if (span.strike) marks.push({ type: "strike" });
  if (span.code) marks.push({ type: "code" });
  if (span.link) marks.push({ type: "link", attrs: { href: span.link } });
  if (span.mention) marks.push({ type: "mention", attrs: { target: span.mention } });
  return marks.length
    ? { type: "text", text: span.text, marks }
    : { type: "text", text: span.text };
}

const inline = (spans: Span[] = []) => spans.filter((s) => s.text !== "").map(textNode);

const block = (type: string, spans?: Span[], attrs?: Record<string, unknown>): JSONContent => ({
  type,
  ...(attrs && { attrs }),
  content: inline(spans),
});

const listType = (kind: LineKind) => {
  if (kind === "bullet") return "bulletList";
  if (kind === "numbered") return "orderedList";
  if (kind === "todo" || kind === "done") return "taskList";
  return null;
};

/** Nested lists from flat items; a deeper item hangs under the one before it. */
function lists(items: Line[]): JSONContent[] {
  const roots: JSONContent[] = [];
  /** The open list at each depth. */
  const open: JSONContent[] = [];
  for (const line of items) {
    const type = listType(line.kind) as string;
    const depth = Math.min(line.indent ?? 0, open.length);
    open.length = depth + 1;
    let list = open[depth];
    if (!list || list.type !== type) {
      list = { type, content: [] };
      open[depth] = list;
      const parent = depth === 0 ? null : open[depth - 1]?.content?.at(-1);
      if (parent) parent.content?.push(list);
      else roots.push(list);
    }
    list.content?.push({
      type: type === "taskList" ? "taskItem" : "listItem",
      ...(type === "taskList" && { attrs: { checked: line.kind === "done" } }),
      content: [block("paragraph", line.spans)],
    });
  }
  return roots;
}

/** The spans of each cell of a table row. */
function cells(spans: Span[] = []): Span[][] {
  const found: Span[][] = [[]];
  for (const span of spans) {
    span.text.split(CELL).forEach((text, i) => {
      if (i > 0) found.push([]);
      if (text !== "") found.at(-1)?.push({ ...span, text });
    });
  }
  return found;
}

function table(rows: Line[]): JSONContent {
  const split = rows.map((r) => cells(r.spans));
  const width = Math.max(...split.map((r) => r.length));
  return {
    type: "table",
    content: split.map((row, r) => ({
      type: "tableRow",
      content: Array.from({ length: width }, (_, c) => ({
        type: r === 0 ? "tableHeader" : "tableCell",
        content: [block("paragraph", row[c])],
      })),
    })),
  };
}

const plainText = (line: Line) => (line.spans ?? []).map((s) => s.text).join("");

export function linesToDoc(lines: Line[]): JSONContent {
  const content: JSONContent[] = [];
  let at = 0;
  /** The run of lines from here that `same` accepts. */
  const run = (same: (line: Line) => boolean) => {
    const start = at;
    while (at < lines.length && same(lines[at] as Line)) at++;
    return lines.slice(start, at);
  };

  while (at < lines.length) {
    const line = lines[at] as Line;
    const heading = HEADINGS.indexOf(line.kind);
    if (listType(line.kind)) {
      content.push(...lists(run((l) => listType(l.kind) !== null)));
    } else if (line.kind === "quote") {
      const quoted = run((l) => l.kind === "quote");
      content.push({ type: "blockquote", content: quoted.map((l) => block("paragraph", l.spans)) });
    } else if (line.kind === "code" || line.kind === "diagram") {
      const text = run((l) => l.kind === line.kind)
        .map(plainText)
        .join("\n");
      content.push({
        type: "codeBlock",
        attrs: { language: line.kind === "diagram" ? "mermaid" : null },
        content: text ? [{ type: "text", text }] : [],
      });
    } else if (line.kind === "table") {
      content.push(table(run((l) => l.kind === "table")));
    } else {
      at++;
      if (heading >= 0) content.push(block("heading", line.spans, { level: heading + 1 }));
      else if (line.kind === "divider") content.push({ type: "horizontalRule" });
      else if (line.kind === "toggle") content.push(block(TOGGLE, line.spans));
      else if (line.kind === "detail") content.push(block(DETAIL, line.spans));
      else if (line.kind === "image") {
        const src = line.spans?.find((s) => s.link)?.link ?? null;
        const text = (line.spans ?? []).map(({ link: _, ...span }) => span);
        content.push(block(IMAGE, text, { src }));
      } else content.push(block("paragraph", line.spans));
    }
  }
  return { type: "doc", content: content.length ? content : [{ type: "paragraph" }] };
}

// ---------- document to lines ----------

function span(node: JSONContent): Span {
  const result: Span = { text: node.text ?? "" };
  for (const mark of node.marks ?? []) {
    if (mark.type === "bold") result.bold = true;
    else if (mark.type === "italic") result.italic = true;
    else if (mark.type === "strike") result.strike = true;
    else if (mark.type === "code") result.code = true;
    else if (mark.type === "link") result.link = mark.attrs?.href as string;
    else if (mark.type === "mention") result.mention = mark.attrs?.target as string;
  }
  return result;
}

/** The spans of a text block, one list per hard line (Shift-Enter makes a new one). */
function broken(node: JSONContent): Span[][] {
  const found: Span[][] = [[]];
  for (const child of node.content ?? []) {
    if (child.type === "hardBreak") found.push([]);
    else if (child.text) found.at(-1)?.push(span(child));
  }
  return found;
}

const line = (kind: LineKind, spans: Span[], indent = 0): Line => ({
  kind,
  ...(indent > 0 && { indent }),
  spans,
});

const textLines = (node: JSONContent, kind: LineKind, indent = 0) =>
  broken(node).map((spans) => line(kind, spans, indent));

function listLines(list: JSONContent, depth: number): Line[] {
  return (list.content ?? []).flatMap((item) => {
    let kind: LineKind = list.type === "orderedList" ? "numbered" : "bullet";
    if (list.type === "taskList") kind = item.attrs?.checked ? "done" : "todo";
    return (item.content ?? []).flatMap((child) =>
      child.type?.endsWith("List") ? listLines(child, depth + 1) : textLines(child, kind, depth),
    );
  });
}

/** The text blocks inside `node`, however deep. */
const textBlocks = (node: JSONContent): JSONContent[] =>
  node.content?.some((c) => c.content && c.type !== "text")
    ? node.content.flatMap(textBlocks)
    : [node];

function tableLines(node: JSONContent): Line[] {
  return (node.content ?? []).map((row) => {
    const spans = (row.content ?? []).flatMap((cell, i) => {
      // Several paragraphs of a cell read as one, since a cell holds one line.
      const inside = textBlocks(cell).flatMap((b, n) => {
        const text = broken(b).flat();
        return n > 0 && text.length ? [{ text: " " }, ...text] : text;
      });
      return i > 0 ? [{ text: CELL }, ...inside] : inside;
    });
    return line("table", merged(spans));
  });
}

const style = ({ text: _, ...marks }: Span) => JSON.stringify(marks, Object.keys(marks).sort());

/** Neighbours styled alike become one span, as the server sends them. */
function merged(spans: Span[]): Span[] {
  return spans.reduce<Span[]>((all, next) => {
    const last = all.at(-1);
    if (last && style(last) === style(next))
      all[all.length - 1] = { ...last, text: last.text + next.text };
    else all.push(next);
    return all;
  }, []);
}

function nodeLines(node: JSONContent): Line[] {
  switch (node.type) {
    case "heading": {
      const [first, ...rest] = broken(node);
      const kind = HEADINGS[(node.attrs?.level as number) - 1] ?? "heading3";
      return [line(kind, first ?? []), ...rest.map((spans) => line("paragraph", spans))];
    }
    case "bulletList":
    case "orderedList":
    case "taskList":
      return listLines(node, 0);
    case "blockquote":
      return textBlocks(node).flatMap((b) => textLines(b, "quote"));
    case "codeBlock": {
      const kind: LineKind = node.attrs?.language === "mermaid" ? "diagram" : "code";
      const text = (node.content ?? []).map((c) => c.text ?? "").join("");
      return text.split("\n").map((t) => line(kind, t ? [{ text: t }] : []));
    }
    case "horizontalRule":
      return [line("divider", [])];
    case "table":
      return tableLines(node);
    case TOGGLE:
      return textLines(node, "toggle");
    case DETAIL:
      return textLines(node, "detail");
    case IMAGE: {
      const src = node.attrs?.src as string | null;
      return broken(node).map((spans) =>
        line("image", src ? spans.map((s) => ({ ...s, link: src })) : spans),
      );
    }
    default:
      return textLines(node, "paragraph");
  }
}

export function docToLines(doc: JSONContent): Line[] {
  const lines = (doc.content ?? []).flatMap(nodeLines);
  const [only] = lines;
  const empty = lines.length === 1 && only?.kind === "paragraph" && !only.spans?.length;
  return empty ? [] : lines;
}

/** Whether two texts are the same, however their JSON is spelled. */
export const sameLines = (a: Line[], b: Line[]) => canonical(a) === canonical(b);

const canonical = (lines: Line[]) =>
  JSON.stringify(
    lines.map((l) => [l.kind, l.indent ?? 0, (l.spans ?? []).map((s) => [s.text, style(s)])]),
  );

/** Whether a text says anything. */
export const isBlank = (lines: Line[]) =>
  lines.every((l) => (l.spans ?? []).every((s) => s.text.trim() === ""));

/** Typed text as lines, one paragraph each; nothing for text that says nothing. */
export const plainLines = (text: string): Line[] =>
  text.trim()
    ? text
        .trimEnd()
        .split("\n")
        .map((t) => line("paragraph", t ? [{ text: t }] : []))
    : [];
