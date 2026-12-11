/** What an editor can do only while writing: the `@` and `/` menus and attaching files. */

import type { QueryClient } from "@tanstack/react-query";
import type { Editor, Range } from "@tiptap/core";
import { Paperclip } from "lucide-react";
import { createElement } from "react";
import { pickFiles } from "@/features/files/types";
import type { Uploaded } from "@/features/files/upload";
import type { Workspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { fileNodes } from "./file-nodes";
import { blockCommands } from "./suggest/blocks";
import { type Command, suggestion } from "./suggest/extension";
import { mentionCommands } from "./suggest/mentions";

export interface Writing {
  workspace: Workspace;
  client: QueryClient;
  /** Given where files can be attached. */
  onFiles?: (files: File[]) => Promise<Uploaded[]>;
}

/** Upload `files` and put them in the text, at `at` or at the cursor. */
export async function attach(editor: Editor, writing: Writing, files: File[], at?: number) {
  const done = (await writing.onFiles?.(files)) ?? [];
  if (!done.length || editor.isDestroyed) return;
  // The text may have changed while the files were on their way.
  const where: number | Range =
    at === undefined ? editor.state.selection : Math.min(at, editor.state.doc.content.size);
  editor.chain().focus().insertContentAt(where, fileNodes(done)).run();
}

/** `context` is asked each time, so the menus see what is current. */
export function writingExtensions(context: () => Writing) {
  const upload: Command = {
    id: "file",
    label: t("editor.file"),
    icon: createElement(Paperclip, { size: 14 }),
    run: (editor, range) => {
      editor.chain().focus().deleteRange(range).run();
      void pickFiles().then((files) => attach(editor, context(), files));
    },
  };
  return [
    suggestion({
      name: "mentions",
      char: "@",
      items: (query) => mentionCommands(query, context().workspace, context().client),
    }),
    suggestion({
      name: "commands",
      char: "/",
      items: (query) => blockCommands(query, context().onFiles ? [upload] : []),
    }),
  ];
}
