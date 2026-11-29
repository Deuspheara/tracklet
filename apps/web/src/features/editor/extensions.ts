/**
 * What the editor can hold: exactly the blocks and marks the stored text has (`document`). No
 * underline or colours: there is no place to keep them.
 */
import { CodeBlock } from "@tiptap/extension-code-block";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { TableKit } from "@tiptap/extension-table";
import { Placeholder } from "@tiptap/extensions";
import StarterKit from "@tiptap/starter-kit";
import { Folding } from "./folding";
import { ImageLine, Mention, ToggleDetail, ToggleSummary } from "./nodes";

/** Schemes a link may use. `attachment:` names an attached file. */
const OWN_SCHEMES = ["attachment:"];

export function editorExtensions({
  placeholder = "",
  reading = false,
  /** How an image line is drawn; the tests do without. */
  imageLine = ImageLine,
  /** How a code block is drawn. */
  codeBlock = CodeBlock,
} = {}) {
  return [
    StarterKit.configure({
      underline: false,
      // It would add a line to every text ending in a list or a code block.
      trailingNode: false,
      heading: { levels: [1, 2, 3] },
      codeBlock: false,
      link: {
        // While writing, a click places the cursor.
        openOnClick: reading,
        autolink: true,
        protocols: ["attachment"],
        isAllowedUri: (url, context) =>
          OWN_SCHEMES.some((s) => url.startsWith(s)) || context.defaultValidate(url),
      },
    }),
    TaskList,
    TaskItem.configure({ nested: true }),
    TableKit.configure({ table: { resizable: false } }),
    ToggleSummary,
    ToggleDetail,
    codeBlock,
    imageLine,
    Mention,
    Folding,
    Placeholder.configure({ placeholder }),
  ];
}
