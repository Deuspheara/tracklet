import type { ErrorEvent } from "@sentry/react";
import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/errors";
import {
  browserContexts,
  HANDLED_RATE,
  type Judge,
  judge,
  kindOf,
  PER_KIND_PER_HOUR,
  type Place,
  prepare,
  Throttle,
} from "./filter";

const CHROME =
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

const place: Place = {
  origin: "https://tracklet.example",
  pattern: "/app/$slug/issue/$identifier",
  userAgent: CHROME,
};

/** A report as the SDK builds it, with everything it could carry. */
function raw(handled: boolean, value = "Cannot read 'title' of ada@example.test"): ErrorEvent {
  return {
    type: undefined,
    event_id: "e1",
    timestamp: 1,
    platform: "javascript",
    level: "error",
    release: "tracklet-web@0.2.0+1764800000",
    environment: "production",
    message: "said by ada@example.test",
    request: {
      url: "https://tracklet.example/app/acme/issue/ENG-12?view=x#link=secret-token",
      headers: { Cookie: "tl_session=abc", "User-Agent": CHROME },
      cookies: { tl_session: "abc" },
      query_string: "view=x",
      data: { title: "Salary review" },
    },
    user: { id: "u1", email: "ada@example.test", ip_address: "203.0.113.7" },
    extra: { draft: "Layoffs list" },
    tags: { workspace: "acme" },
    contexts: { screen: { title: "Salary review" } },
    breadcrumbs: [{ message: "clicked Salary review" }],
    server_name: "laptop",
    debug_meta: { images: [{ type: "sourcemap", code_file: "x.js", debug_id: "d1" }] },
    exception: {
      values: [
        {
          type: "TypeError",
          value,
          mechanism: { type: "onerror", handled, data: { note: "Salary review" } },
          stacktrace: {
            frames: [
              {
                filename: "https://tracklet.example/app/assets/index-AbC.js?v=1#x",
                function: "render",
                lineno: 1,
                colno: 200,
                in_app: true,
                vars: { title: "Salary review" },
                context_line: "const title = 'Salary review'",
              },
            ],
          },
        },
      ],
    },
  };
}

describe("prepare", () => {
  it("keeps only what a report may say", () => {
    const out = prepare(raw(false), place);
    expect(out).toEqual({
      type: undefined,
      event_id: "e1",
      timestamp: 1,
      platform: "javascript",
      level: "error",
      release: "tracklet-web@0.2.0+1764800000",
      environment: "production",
      sdk: undefined,
      transaction: "/app/$slug/issue/$identifier",
      request: { url: "https://tracklet.example/app/$slug/issue/$identifier" },
      contexts: { browser: { name: "Chrome", version: "141" }, os: { name: "macOS" } },
      debug_meta: { images: [{ type: "sourcemap", code_file: "x.js", debug_id: "d1" }] },
      breadcrumbs: [],
      message: "said by [email]",
      exception: {
        values: [
          {
            type: "TypeError",
            value: "Cannot read '[text]' of [email]",
            mechanism: { type: "onerror", handled: false },
            stacktrace: {
              frames: [
                {
                  filename: "https://tracklet.example/app/assets/index-AbC.js",
                  function: "render",
                  lineno: 1,
                  colno: 200,
                  in_app: true,
                },
              ],
            },
          },
        ],
      },
    });
  });

  it("leaves nothing personal anywhere in the report", () => {
    const text = JSON.stringify(prepare(raw(true), place));
    for (const secret of ["ada@", "Salary", "Layoffs", "acme", "ENG-12", "secret-token", "abc"]) {
      expect(text).not.toContain(secret);
    }
  });
});

describe("judge", () => {
  const with_ = (over: Partial<Judge> = {}): Judge => ({
    place: () => place,
    random: () => 0.99,
    now: () => 0,
    throttle: new Throttle(),
    ...over,
  });

  it("sends every unhandled error", () => {
    expect(judge(raw(false), new TypeError("x"), with_())).not.toBeNull();
  });

  it("sends a quarter of handled ones", () => {
    expect(judge(raw(true), new TypeError("x"), with_({ random: () => 0.99 }))).toBeNull();
    expect(
      judge(raw(true), new TypeError("x"), with_({ random: () => HANDLED_RATE - 0.01 })),
    ).not.toBeNull();
  });

  it("never sends refused or failed requests, nor requests given up", () => {
    expect(judge(raw(false), new ApiError("nope", 500, null), with_())).toBeNull();
    expect(judge(raw(false), new ApiError("offline", 0, null), with_())).toBeNull();
    expect(judge(raw(false), new DOMException("gone", "AbortError"), with_())).toBeNull();
  });

  it("sends at most ten of a kind an hour", () => {
    let now = 0;
    const j = with_({ now: () => now });
    const sent = () => judge(raw(false), new TypeError("x"), j) !== null;
    for (let i = 0; i < PER_KIND_PER_HOUR; i++) expect(sent()).toBe(true);
    expect(sent()).toBe(false);
    // Another kind (thrown elsewhere) still goes.
    const elsewhere = raw(false);
    const frame = elsewhere.exception?.values?.[0]?.stacktrace?.frames?.[0];
    if (frame) frame.lineno = 2;
    expect(judge(elsewhere, new TypeError("y"), j)).not.toBeNull();
    now = 60 * 60 * 1000;
    expect(sent()).toBe(true);
  });

  it("tells kinds apart by type and position, not by personal text", () => {
    const a = prepare(raw(false, "for ada@example.test"), place);
    const b = prepare(raw(false, "for bob@example.test"), place);
    expect(kindOf(a)).toBe(kindOf(b));
  });
});

describe("browserContexts", () => {
  it("names browser and system with major versions only", () => {
    const firefox = "Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0";
    const safari =
      "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
    const edge = `${CHROME} Edg/141.0.0.0`;
    expect(browserContexts(firefox)).toEqual({
      browser: { name: "Firefox", version: "146" },
      os: { name: "Linux" },
    });
    expect(browserContexts(safari)).toEqual({
      browser: { name: "Safari", version: "18" },
      os: { name: "iOS" },
    });
    expect(browserContexts(edge)).toMatchObject({ browser: { name: "Edge", version: "141" } });
    expect(browserContexts("curl/8")).toEqual({});
  });
});
