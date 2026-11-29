/** The `/` menu: turn the line into a kind of block, or put something in. */
import type { ChainedCommands } from "@tiptap/core";
import { DETAIL, TOGGLE } from "../document";
import type { Command } from "./extension";

const block = (id: string, label: string, apply: (c: ChainedCommands) => ChainedCommands) => ({
  id,
  label,
  run: ((editor, range) => {
    apply(editor.chain().focus().deleteRange(range)).run();
  }) satisfies Command["run"],
});

const BLOCKS: Command[] = [
  block("text", "Text", (c) => c.setParagraph()),
  block("h1", "Heading 1", (c) => c.setHeading({ level: 1 })),
  block("h2", "Heading 2", (c) => c.setHeading({ level: 2 })),
  block("h3", "Heading 3", (c) => c.setHeading({ level: 3 })),
  block("bullet", "Bulleted list", (c) => c.toggleBulletList()),
  block("numbered", "Numbered list", (c) => c.toggleOrderedList()),
  block("todo", "Checklist", (c) => c.toggleTaskList()),
  block("quote", "Quote", (c) => c.toggleBlockquote()),
  block("code", "Code block", (c) => c.setCodeBlock()),
  block("diagram", "Mermaid diagram", (c) => c.setCodeBlock({ language: "mermaid" })),
  block("table", "Table", (c) => c.insertTable({ rows: 3, cols: 3, withHeaderRow: true })),
  block("divider", "Divider", (c) => c.setHorizontalRule()),
  block("toggle", "Collapsible section", (c) =>
    c.insertContent([{ type: TOGGLE }, { type: DETAIL }]),
  ),
];

/** The blocks whose name holds every word typed, followed by the others offered. */
export function blockCommands(query: string, others: Command[] = []): Command[] {
  const words = query.toLowerCase().split(/\s+/);
  return [...BLOCKS, ...others].filter((b) =>
    words.every((w) => b.label.toLowerCase().includes(w)),
  );
}
