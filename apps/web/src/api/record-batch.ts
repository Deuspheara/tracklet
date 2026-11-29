/**
 * Listings of records asked for at the same moment go to the server as one request; each is
 * still a query of its own, with its own place in the cache and its own point of the log.
 */
import { reflect, reflectedBy } from "./freshness";
import { listManyRecords, listRecords, type Records } from "./generated";

/** As many listings as the server answers in one request. */
const AT_MOST = 20;

export interface Wanted {
  model: string;
  /** Only the rows whose `field` is, or lists, `value`. */
  filter?: { field: string; value: string };
}

interface Asked extends Wanted {
  resolve: (records: Records) => void;
  reject: (reason: unknown) => void;
}

/** What waits to be sent, by workspace. */
const waiting = new Map<string, Asked[]>();

export function readRecords(ws: string, wanted: Wanted): Promise<Records> {
  return new Promise((resolve, reject) => {
    let asked = waiting.get(ws);
    if (!asked) {
      asked = [];
      waiting.set(ws, asked);
      // After the screen has asked for all it shows, and the changes heard have named theirs.
      setTimeout(() => send(ws));
    }
    asked.push({ ...wanted, resolve, reject });
  });
}

function send(ws: string) {
  const asked = waiting.get(ws) ?? [];
  waiting.delete(ws);
  for (let from = 0; from < asked.length; from += AT_MOST) {
    void ask(ws, asked.slice(from, from + AT_MOST));
  }
}

const written = ({ model, filter }: Wanted) =>
  filter ? `${model}:${filter.field}:${filter.value}` : model;

async function ask(ws: string, asked: Asked[]) {
  try {
    const [first] = asked;
    if (asked.length === 1 && first) {
      const { data } = await listRecords({
        path: { ws, model: first.model },
        query: first.filter,
        throwOnError: true,
      });
      first.resolve(data);
      return;
    }
    const { data } = await listManyRecords({
      path: { ws },
      query: { of: asked.map(written).join(",") },
      throwOnError: true,
    });
    const at = reflectedBy(data);
    for (const [index, { resolve, reject }] of asked.entries()) {
      const listing = data.listings[index];
      if (!listing) {
        reject(new Error("a listing was not answered"));
        continue;
      }
      if (at !== undefined) reflect(listing, at);
      resolve(listing);
    }
  } catch (error) {
    for (const { reject } of asked) reject(error);
  }
}
