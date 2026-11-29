/** What an attached file becomes inside a text: an image line, or a line linking to it. Pure. */
import type { JSONContent } from "@tiptap/core";
import { fileLink } from "@/features/files/links";
import { isImage } from "@/features/files/types";
import type { Uploaded } from "@/features/files/upload";
import { IMAGE } from "./document";

export function fileNodes(files: Uploaded[]): JSONContent[] {
  return files.map((file) => {
    const link = fileLink(file.id);
    return isImage(file.contentType)
      ? { type: IMAGE, attrs: { src: link }, content: [{ type: "text", text: file.filename }] }
      : {
          type: "paragraph",
          content: [
            { type: "text", text: file.filename, marks: [{ type: "link", attrs: { href: link } }] },
          ],
        };
  });
}
