/**
 * How lines are shown, beyond what they say: a collapsible section folds away what is under it,
 * and a line that is only a web address is a card. Nothing here changes the stored text.
 */
import { Extension } from "@tiptap/core";
import type { Node } from "@tiptap/pm/model";
import { Plugin } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { DETAIL, TOGGLE } from "./document";
import { linkSite } from "./link-card";

/** Room at the start of a summary that its arrow takes. */
const ARROW_PX = 20;

function decorate(doc: Node): DecorationSet {
  const found: Decoration[] = [];
  let folded = false;
  doc.forEach((node, at) => {
    const end = at + node.nodeSize;
    if (node.type.name === TOGGLE) folded = node.attrs.folded === true;
    else if (node.type.name !== DETAIL) folded = false;
    else if (folded) found.push(Decoration.node(at, end, { class: "folded-away" }));
    const site = node.type.name === "paragraph" ? linkSite(node.textContent) : null;
    if (site) {
      found.push(Decoration.node(at, end, { class: "link-card", "data-site": site }));
    }
  });
  return DecorationSet.create(doc, found);
}

export const Folding = Extension.create({
  name: "folding",
  addProseMirrorPlugins() {
    const editor = this.editor;
    return [
      new Plugin({
        props: {
          decorations: (state) => decorate(state.doc),
          handleDOMEvents: {
            // Each press counts, however quickly they follow one another.
            mousedown: (view, event) => {
              const summary = (event.target as Element).closest?.(".toggle-summary");
              if (!summary || event.button !== 0) return false;
              const box = summary.getBoundingClientRect();
              // While writing, only the arrow folds; elsewhere the click places the cursor.
              if (editor.isEditable && event.clientX - box.left > ARROW_PX) return false;
              const at = view.posAtDOM(summary, 0) - 1;
              const node = view.state.doc.nodeAt(at);
              if (node?.type.name !== TOGGLE) return false;
              event.preventDefault();
              view.dispatch(view.state.tr.setNodeAttribute(at, "folded", !node.attrs.folded));
              return true;
            },
          },
        },
      }),
    ];
  },
});
