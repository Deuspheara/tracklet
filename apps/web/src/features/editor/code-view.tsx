/**
 * A code block. One holding a flowchart is drawn: under the code while writing, in its place
 * when only reading.
 */
import { NodeViewContent, NodeViewWrapper, type ReactNodeViewProps } from "@tiptap/react";
import { Diagram, isFlowchart } from "./diagram";

export function CodeView({ node, editor }: ReactNodeViewProps) {
  const source = node.textContent;
  const drawn = node.attrs.language === "mermaid" && isFlowchart(source);
  return (
    <NodeViewWrapper>
      <pre className={drawn && !editor.isEditable ? "sr-only" : undefined}>
        <NodeViewContent<"code"> as="code" />
      </pre>
      {drawn && (
        <div contentEditable={false} className="my-2 overflow-x-auto select-none">
          <Diagram source={source} />
        </div>
      )}
    </NodeViewWrapper>
  );
}
