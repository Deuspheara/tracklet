/** Rows and columns of the table the cursor is in. */
import type { ChainedCommands, Editor } from "@tiptap/core";
import { useEditorState } from "@tiptap/react";

const ACTIONS: [string, (c: ChainedCommands) => ChainedCommands][] = [
  ["Add row", (c) => c.addRowAfter()],
  ["Add column", (c) => c.addColumnAfter()],
  ["Delete row", (c) => c.deleteRow()],
  ["Delete column", (c) => c.deleteColumn()],
  ["Delete table", (c) => c.deleteTable()],
];

export function TableTools({ editor }: { editor: Editor }) {
  const inTable = useEditorState({
    editor,
    selector: ({ editor }) => editor.isEditable && editor.isFocused && editor.isActive("table"),
  });
  if (!inTable) return null;
  return (
    <div
      role="toolbar"
      aria-label="Table"
      className="sticky bottom-2 z-10 flex w-fit flex-wrap gap-1 rounded-md border border-strong bg-popover p-1 shadow-md"
    >
      {ACTIONS.map(([label, run]) => (
        <button
          key={label}
          type="button"
          // The cursor stays in the table.
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => run(editor.chain().focus()).run()}
          className="rounded px-2 py-1 text-xs text-fg-secondary hover:bg-popover-hover hover:text-fg"
        >
          {label}
        </button>
      ))}
    </div>
  );
}
