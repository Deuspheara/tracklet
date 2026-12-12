/**
 * A stand-in for the model behind the built-in agent, for the website's videos
 * (`site-film.ts`). It answers on this machine with a fixed script, so nothing is sent out and
 * nothing is paid for. Everything the agent then does is the server's own work: it files the
 * issue, and it holds the delete until somebody approves it.
 */
import { createServer } from "node:http";

type Block = { type: string; [key: string]: unknown };
type Message = { role: string; content: string | Block[] };

export function standInModel(port: number, doomed: () => string, delay = 0) {
  const server = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => {
      body += chunk;
    });
    request.on("end", () => {
      const asked = JSON.parse(body) as { messages: Message[]; tools?: unknown[] };
      const results = asked.messages
        .flatMap((m) => (Array.isArray(m.content) ? m.content : []))
        .filter((block) => block.type === "tool_result");
      const content = answer(results, asked.tools?.length ?? 0, doomed());
      setTimeout(() => {
        response.writeHead(200, { "content-type": "application/json" });
        response.end(
          JSON.stringify({
            content,
            model: "stand-in",
            stop_reason: content.some((b) => b.type === "tool_use") ? "tool_use" : "end_turn",
            usage: { input_tokens: 1, output_tokens: 1 },
          }),
        );
      }, delay);
    });
  });
  server.listen(port, "127.0.0.1");
  return server;
}

function answer(results: Block[], tools: number, doomed: string): Block[] {
  if (!tools) return [{ type: "text", text: "Export timeouts" }];
  const use = (id: string, name: string, input: unknown) => [{ type: "tool_use", id, name, input }];
  if (results.length === 0) {
    return use("film_1", "create_issue", {
      team: "ENG",
      title: "Export times out on large boards",
      priority: 2,
    });
  }
  if (results.length === 1) return use("film_2", "delete_issue", { issue: doomed });
  return [{ type: "text", text: `Filed the export bug and deleted ${doomed}.` }];
}
