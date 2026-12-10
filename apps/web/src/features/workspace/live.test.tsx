import { QueryClientProvider } from "@tanstack/react-query";
import { renderHook } from "@testing-library/react";
import { HttpResponse, http } from "msw";
import type { ReactNode } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { useLiveUpdates } from "./live";

let source: Stream;

class Stream {
  static readonly CLOSED = 2;
  readyState = 0;
  onerror: (() => void) | null = null;
  constructor() {
    source = this;
  }
  addEventListener() {}
  close() {}
}

afterEach(() => vi.unstubAllGlobals());

test("asks who is signed in once the browser gives the stream up, not while it retries", async () => {
  vi.stubGlobal("EventSource", Stream);
  const asked = vi.fn();
  server.use(
    http.get(api("/session"), () => {
      asked();
      return HttpResponse.json({ error: "signed out" }, { status: 401 });
    }),
  );
  const client = testClient();
  renderHook(() => useLiveUpdates("w1"), {
    wrapper: ({ children }: { children: ReactNode }) => (
      <QueryClientProvider client={client}>{children}</QueryClientProvider>
    ),
  });

  source.onerror?.();
  expect(asked).not.toHaveBeenCalled();

  source.readyState = Stream.CLOSED;
  source.onerror?.();
  await vi.waitFor(() => expect(asked).toHaveBeenCalled());
});
