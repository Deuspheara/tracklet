/** The blocks and the mark the stock editor lacks: collapsible lines, images and mentions. */
import { Mark, mergeAttributes, Node } from "@tiptap/core";
import { DETAIL, IMAGE, TOGGLE } from "./document";

const textLine = (name: string, className: string) =>
  Node.create({
    name,
    group: "block",
    content: "inline*",
    defining: true,
    parseHTML: () => [{ tag: `p[data-line="${name}"]` }],
    renderHTML: ({ HTMLAttributes }) => [
      "p",
      mergeAttributes(HTMLAttributes, { "data-line": name, class: className }),
      0,
    ],
  });

export const ToggleSummary = textLine(TOGGLE, "toggle-summary").extend({
  // Whether it is folded is how it is looked at, not part of the text.
  addAttributes: () => ({
    folded: {
      default: false,
      parseHTML: () => false,
      renderHTML: ({ folded }) => (folded ? { "data-folded": "true" } : {}),
    },
  }),
});
export const ToggleDetail = textLine(DETAIL, "toggle-detail");

/** An image of an attached file, shown as its description. */
export const ImageLine = textLine(IMAGE, "image-line").extend({
  addAttributes: () => ({
    src: {
      default: null,
      parseHTML: (element) => element.getAttribute("data-src"),
      renderHTML: ({ src }) => (src ? { "data-src": src } : {}),
    },
  }),
});

export const Mention = Mark.create({
  name: "mention",
  inclusive: false,
  excludes: "link",
  addAttributes: () => ({
    target: {
      default: null,
      parseHTML: (element) => element.getAttribute("data-mention"),
      renderHTML: ({ target }) => ({ "data-mention": target as string }),
    },
  }),
  parseHTML: () => [{ tag: "span[data-mention]" }],
  renderHTML: ({ HTMLAttributes }) => [
    "span",
    mergeAttributes(HTMLAttributes, { class: "mention" }),
    0,
  ],
});
