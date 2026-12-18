/**
 * Rich text, edited or only read. It holds its own document: `content` is taken at the start and
 * again whenever `revision` changes. Markdown shortcuts (`# `, `- `, `[ ] `, `**x**`) work as on
 * the desktop.
 */
import { useQueryClient } from "@tanstack/react-query";
import { CodeBlock } from "@tiptap/extension-code-block";
import { EditorContent, ReactNodeViewRenderer, useEditor } from "@tiptap/react";
import { type RefObject, useEffect, useEffectEvent, useImperativeHandle, useRef } from "react";
import type { Line } from "@/api/generated";
import { fileHref, parseFileLink } from "@/features/files/links";
import { useWorkspace } from "@/features/workspace/context";
import { CodeView } from "./code-view";
import { docToLines, linesToDoc } from "./document";
import { editorExtensions } from "./extensions";
import { FileLinks, FileMarks } from "./file-marks";
import { ImageView } from "./image-view";
import { ImageLine } from "./nodes";
import { TableTools } from "./table-tools";
import { attach, type Writing, writingExtensions } from "./writing";

const shownImage = ImageLine.extend({ addNodeView: () => ReactNodeViewRenderer(ImageView) });
const shownCode = CodeBlock.extend({ addNodeView: () => ReactNodeViewRenderer(CodeView) });

export interface RichTextEditorProps {
  content: Line[];
  /** Change it to replace the text with `content`. */
  revision?: string | number;
  editable?: boolean;
  placeholder?: string;
  /** The accessible name of the text box. */
  label?: string;
  className?: string;
  autoFocus?: boolean;
  /** The document was loaded, as the editor will report it while nobody has changed it. */
  onLoad?: (lines: Line[]) => void;
  onChange?: (lines: Line[]) => void;
  onBlur?: () => void;
  /** ⌘↵ or Ctrl-↵. */
  onSubmit?: () => void;
  /** Attaches pasted, dropped and chosen files; without it the text takes none. */
  onFiles?: Writing["onFiles"];
  /** Filled with what attaches files at the cursor, for a button outside the text. */
  addFiles?: RefObject<((files: File[]) => void) | null>;
  /** The words now selected, and how many characters come before them; empty when none are. */
  onSelect?: (words: string, offset: number) => void;
}

export function RichTextEditor({
  content,
  revision = 0,
  editable = true,
  placeholder,
  label,
  className,
  autoFocus = false,
  onLoad,
  onChange,
  onBlur,
  onSubmit,
  onFiles,
  addFiles,
  onSelect,
}: RichTextEditorProps) {
  const workspace = useWorkspace();
  const client = useQueryClient();
  // The editor is made once; what it calls is looked up when it calls.
  const latest = useRef({ onSubmit, workspace, client, onFiles });
  useEffect(() => {
    latest.current = { onSubmit, workspace, client, onFiles };
  });
  const writing = () => latest.current;
  /** Whether the files were taken. */
  const take = (files: FileList | undefined, at?: number) => {
    if (!editor || !latest.current.onFiles || !files?.length) return false;
    void attach(editor, writing(), [...files], at);
    return true;
  };
  const editor = useEditor({
    extensions: [
      ...editorExtensions({
        placeholder,
        reading: !editable,
        imageLine: shownImage,
        codeBlock: shownCode,
      }),
      FileLinks,
      ...(editable ? writingExtensions(writing) : []),
    ],
    content: linesToDoc(content),
    editable,
    autofocus: autoFocus ? "end" : false,
    editorProps: {
      attributes: {
        class: `rich-text ${className ?? ""}`,
        ...(editable && { role: "textbox", "aria-multiline": "true" }),
        ...(label && { "aria-label": label }),
      },
      handleKeyDown: (_view, event) => {
        const submit = latest.current.onSubmit;
        if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey) || !submit) return false;
        submit();
        return true;
      },
      // Copying from some programs brings a picture along with the words; the words win.
      handlePaste: (_view, event) =>
        !event.clipboardData?.getData("text/plain") && take(event.clipboardData?.files),
      handleDrop: (view, event) => {
        const at = view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
        const taken = take(event.dataTransfer?.files, at);
        if (taken) event.preventDefault();
        return taken;
      },
      handleDOMEvents: {
        // A link to an attached file is not an address the browser knows.
        click: (_view, event) => {
          const anchor = (event.target as Element).closest('a[href^="attachment:"]');
          const file = parseFileLink(anchor?.getAttribute("href"));
          if (!file) return false;
          event.preventDefault();
          window.open(fileHref(latest.current.workspace.id, file.id), "_blank", "noopener");
          return true;
        },
      },
    },
    onUpdate: ({ editor }) => onChange?.(docToLines(editor.getJSON())),
    onBlur: () => onBlur?.(),
    onSelectionUpdate: ({ editor }) => {
      const { from, to } = editor.state.selection;
      const text = editor.state.doc;
      onSelect?.(text.textBetween(from, to, "\n"), text.textBetween(0, from, "\n").length);
    },
  });

  useImperativeHandle(addFiles, () => (files: File[]) => {
    if (editor) void attach(editor, writing(), files);
  });

  const loaded = useEffectEvent(() => {
    if (editor) onLoad?.(docToLines(editor.getJSON()));
  });
  const replace = useEffectEvent(() => {
    editor?.commands.setContent(linesToDoc(content), { emitUpdate: false });
  });
  const shown = useRef(revision);
  useEffect(() => {
    if (!editor) return;
    if (shown.current !== revision) {
      shown.current = revision;
      replace();
    }
    loaded();
  }, [editor, revision]);

  return (
    <>
      <EditorContent editor={editor} />
      {editor && <FileMarks editor={editor} />}
      {editable && editor && <TableTools editor={editor} />}
    </>
  );
}
