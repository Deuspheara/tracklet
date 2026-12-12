/**
 * The one place the generated client is configured. Everything under `generated/` is written by
 * `bun run api`; screens import its query and mutation options, never `fetch`.
 */

import { ApiError } from "./api-error";
import { CURSOR_HEADER, heard, reflect } from "./freshness";
import { client } from "./generated/client.gen";

/** Marks requests as the app's own; the server refuses writes without it. */
export const APP_HEADER = "x-tracklet-web";

export function configureApi(baseUrl: string = window.location.origin) {
  client.setConfig({ baseUrl, headers: { [APP_HEADER]: "1" }, credentials: "same-origin" });
}

client.interceptors.error.use((body, response) => ApiError.from(body, response?.status));

// An answer about a workspace says up to which point of its log it holds (`freshness`).
client.interceptors.response.use((response, _request, options) => {
  const said = response.headers.get(CURSOR_HEADER);
  if (said === null) return response;
  const cursor = Number(said);
  const ws = (options.path as { ws?: string } | undefined)?.ws;
  if (ws) heard(ws, cursor);
  // The options are this request's own: what is parsed from its answer holds that point.
  const before = options.responseTransformer;
  options.responseTransformer = async (data) => {
    const read = before ? await before(data) : data;
    reflect(read, cursor);
    return read;
  };
  return response;
});
