/**
 * A link to an attached file shows the file's icon before its name and its size after. Both are
 * only drawn: the stored text stays a plain link.
 */

import { type Editor, Extension } from "@tiptap/core";
import { Plugin } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { useRecords } from "@/api/records";
import { FileIcon, fileSize } from "@/features/files/file-preview";
import { fileKind } from "@/features/files/kind";
import { fileHref, parseFileLink } from "@/features/files/links";
import { isImage } from "@/features/files/types";
import { useWorkspace } from "@/features/workspace/context";

export const FileLinks = Extension.create({
  name: "fileLinks",
  addProseMirrorPlugins() {
    return [
      new Plugin({
        props: {
          decorations({ doc }) {
            const marks: Decoration[] = [];
            doc.descendants((node, position, parent, index) => {
              const link = node.marks.find((mark) => mark.type.name === "link");
              const file = parseFileLink(link?.attrs.href as string | undefined);
              if (!link || !file) return;
              const slot = (part: "icon" | "size", at: number, side: number) =>
                Decoration.widget(
                  at,
                  () => {
                    const span = document.createElement("span");
                    span.dataset.file = file.id;
                    span.dataset.part = part;
                    span.dataset.name = node.text ?? "";
                    return span;
                  },
                  // Inside the link, so that the whole chip opens the file.
                  { side, marks: [link], key: `${part}:${file.id}`, ignoreSelection: true },
                );
              // A name partly in bold is still one link.
              const same = (i: number) =>
                i >= 0 &&
                i < (parent?.childCount ?? 0) &&
                link.isInSet(parent?.child(i).marks ?? []);
              if (!same(index - 1)) marks.push(slot("icon", position, -1));
              if (!same(index + 1)) marks.push(slot("size", position + node.nodeSize, -1));
            });
            return DecorationSet.create(doc, marks);
          },
        },
      }),
    ];
  },
});

function FileMark({ id, part, name }: { id: string; part: string; name: string }) {
  const { id: ws } = useWorkspace();
  const file = useRecords("attachment", { field: "id", value: id }).data?.[0];
  if (part === "size")
    return file ? <span className="file-size">{fileSize(file.size)}</span> : null;
  // A picture linked by its name, not placed as an image: a small one stands for the icon.
  if (file && isImage(file.content_type))
    return <img src={fileHref(ws, file.id)} alt="" loading="lazy" className="file-thumb" />;
  return <FileIcon kind={fileKind(file?.filename ?? name, file?.content_type ?? "")} />;
}

/** Fills the places the links left, inside the app so that it can ask for each file. */
export function FileMarks({ editor }: { editor: Editor }) {
  const [slots, setSlots] = useState<HTMLElement[]>([]);
  useEffect(() => {
    const look = () => {
      // Not on the page yet, or no longer: it has no element to look in.
      if (editor.isDestroyed) return;
      const found = [...editor.view.dom.querySelectorAll<HTMLElement>("[data-file]")];
      setSlots((old) =>
        old.length === found.length && old.every((slot, i) => slot === found[i]) ? old : found,
      );
    };
    look();
    editor.on("mount", look).on("create", look).on("transaction", look);
    return () => {
      editor.off("mount", look).off("create", look).off("transaction", look);
    };
  }, [editor]);
  return slots.map((slot, i) =>
    createPortal(
      <FileMark
        id={slot.dataset.file ?? ""}
        part={slot.dataset.part ?? ""}
        name={slot.dataset.name ?? ""}
      />,
      slot,
      `${i}:${slot.dataset.part}:${slot.dataset.file}`,
    ),
  );
}
