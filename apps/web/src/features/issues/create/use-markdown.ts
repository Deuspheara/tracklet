/** Turning the markdown that templates and drafts keep into the editor's lines, and back. */
import { useMutation } from "@tanstack/react-query";
import type { Line } from "@/api/generated";
import {
  linesToMarkdownMutation,
  markdownToLinesMutation,
} from "@/api/generated/@tanstack/react-query.gen";

export function useMarkdown() {
  const read = useMutation(markdownToLinesMutation());
  const write = useMutation(linesToMarkdownMutation());
  return {
    toLines: async (markdown: string): Promise<Line[]> =>
      markdown ? (await read.mutateAsync({ body: { markdown } })).lines : [],
    toMarkdown: async (lines: Line[]): Promise<string> =>
      lines.length ? (await write.mutateAsync({ body: { lines } })).markdown : "",
  };
}
