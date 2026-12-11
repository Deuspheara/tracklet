/** The `/` menu: turn the line into a kind of block, or put something in. */

import type { ChainedCommands } from "@tiptap/core";
import { t } from "@/i18n";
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
  block("text", t("editor.block.text"), (c) => c.setParagraph()),
  block("h1", t("editor.block.h1"), (c) => c.setHeading({ level: 1 })),
  block("h2", t("editor.block.h2"), (c) => c.setHeading({ level: 2 })),
  block("h3", t("editor.block.h3"), (c) => c.setHeading({ level: 3 })),
  block("bullet", t("editor.block.bullet"), (c) => c.toggleBulletList()),
  block("numbered", t("editor.block.numbered"), (c) => c.toggleOrderedList()),
  block("todo", t("editor.block.todo"), (c) => c.toggleTaskList()),
  block("quote", t("editor.block.quote"), (c) => c.toggleBlockquote()),
  block("code", t("editor.block.code"), (c) => c.setCodeBlock()),
  block("diagram", t("editor.block.diagram"), (c) => c.setCodeBlock({ language: "mermaid" })),
  block("table", t("editor.block.table"), (c) =>
    c.insertTable({ rows: 3, cols: 3, withHeaderRow: true }),
  ),
  block("divider", t("editor.block.divider"), (c) => c.setHorizontalRule()),
  block("toggle", t("editor.block.toggle"), (c) =>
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
