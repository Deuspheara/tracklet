/** A menu that opens when `char` is typed and replaces what was typed with the chosen item. */
import { type Editor, Extension, type Range } from "@tiptap/core";
import { PluginKey } from "@tiptap/pm/state";
import { ReactRenderer } from "@tiptap/react";
import { Suggestion, type SuggestionProps } from "@tiptap/suggestion";
import { type MenuHandle, type MenuItem, SuggestionList } from "./menu";

export interface Command extends MenuItem {
  /** `range` covers the typed character and the words after it. */
  run: (editor: Editor, range: Range) => void;
}

export function suggestion({
  name,
  char,
  items,
}: {
  name: string;
  char: string;
  items: (query: string) => Command[] | Promise<Command[]>;
}) {
  return Extension.create({
    name,
    addProseMirrorPlugins() {
      return [
        Suggestion<Command, Command>({
          editor: this.editor,
          pluginKey: new PluginKey(name),
          char,
          items: ({ query }) => items(query),
          command: ({ editor, range, props }) => props.run(editor, range),
          // Not in code, where the character means itself.
          allow: ({ editor }) => !editor.isActive("codeBlock"),
          render: menu,
        }),
      ];
    },
  });
}

function menu() {
  let list: ReactRenderer<MenuHandle> | undefined;
  let unmount: (() => void) | undefined;
  const shown = (props: SuggestionProps<Command, Command>) => ({
    items: props.items,
    choose: props.command,
  });
  return {
    onStart: (props: SuggestionProps<Command, Command>) => {
      list = new ReactRenderer(SuggestionList<Command>, {
        editor: props.editor,
        props: shown(props),
        className: "z-50",
      });
      unmount = props.mount(list.element);
      // Inside a dialog the menu belongs to it, or choosing would count as clicking outside.
      props.editor.view.dom.closest('[role="dialog"]')?.appendChild(list.element);
    },
    onUpdate: (props: SuggestionProps<Command, Command>) => list?.updateProps(shown(props)),
    onKeyDown: ({ event }: { event: KeyboardEvent }) => {
      // Escape closes the menu only, not the dialog or the box around the text.
      if (event.key === "Escape") event.stopPropagation();
      return list?.ref?.onKey(event.key) ?? false;
    },
    onExit: () => {
      unmount?.();
      list?.element.remove();
      list?.destroy();
      list = undefined;
    },
  };
}
