/**
 * The agent's words. Their source repeats text other people wrote, so nothing in them is loaded
 * by itself: no picture, no raw HTML, and a link opens only when pressed.
 */
import { Link } from "@tanstack/react-router";
import { memo, useMemo } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { useWorkspace } from "@/features/workspace/context";
import { ISSUE_HREF, linkIssues } from "./link-issues";

export const Markdown = memo(function Markdown({ text }: { text: string }) {
  const { slug, directory } = useWorkspace();
  const keys = useMemo(() => directory.teams.map((t) => t.key), [directory.teams]);
  const components = useMemo<Components>(
    () => ({
      a: ({ href, children }) =>
        href?.startsWith(ISSUE_HREF) ? (
          <Link
            to="/$slug/issue/$identifier"
            params={{ slug, identifier: href.slice(ISSUE_HREF.length) }}
            className="rounded bg-control px-1 py-px font-medium text-link tabular-nums no-underline hover:bg-control-hover hover:underline"
          >
            {children}
          </Link>
        ) : (
          // Where it leads is said on hover: the words of a link prove nothing.
          <a href={href} title={href} target="_blank" rel="noopener noreferrer">
            {children}
          </a>
        ),
      table: ({ children }) => (
        <div className="md-table">
          <table>{children}</table>
        </div>
      ),
    }),
    [slug],
  );
  return (
    <div className="md">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        disallowedElements={["img"]}
        components={components}
      >
        {linkIssues(text, keys)}
      </ReactMarkdown>
    </div>
  );
});
