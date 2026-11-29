/**
 * A relay in front of the app that can cut the event stream, as a dropped network does: the
 * browser reconnects by itself and says the last event it heard.
 */
import { createServer, request, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";

export async function relay(target: string) {
  const to = new URL(target);
  const streams = new Set<ServerResponse>();
  let refusing = false;
  /** The `Last-Event-ID` of each stream asked for. */
  const resumedFrom: (string | undefined)[] = [];
  const server = createServer((incoming, answer) => {
    const stream = incoming.url?.endsWith("/events") ?? false;
    if (stream) {
      if (refusing) return void answer.destroy();
      resumedFrom.push(incoming.headers["last-event-id"] as string | undefined);
      streams.add(answer);
    }
    const onward = request(
      {
        host: to.hostname,
        port: to.port,
        path: incoming.url,
        method: incoming.method,
        headers: incoming.headers,
      },
      (response) => {
        answer.writeHead(response.statusCode ?? 502, response.headers);
        response.pipe(answer);
      },
    );
    onward.on("error", () => answer.destroy());
    answer.on("close", () => {
      streams.delete(answer);
      onward.destroy();
    });
    incoming.pipe(onward);
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  return {
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    resumedFrom,
    /** Cut the open streams and refuse new ones until `restore`. */
    cut() {
      refusing = true;
      for (const stream of streams) stream.destroy();
    },
    restore() {
      refusing = false;
    },
    close: () =>
      new Promise<void>((resolve) => {
        server.closeAllConnections();
        server.close(() => resolve());
      }),
  };
}
