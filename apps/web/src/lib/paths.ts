/**
 * The app may live under a path (`/app/` on the server). The router adds it to its own links;
 * these are for the few places that handle whole addresses.
 */
const BASE = import.meta.env.BASE_URL.replace(/\/$/, "");

/** `/app/acme` for `/acme`. */
export const fullPath = (path: string) => `${BASE}${path}`;

/** `/acme` for `/app/acme`. */
export const appPath = (full: string) =>
  BASE && full.startsWith(`${BASE}/`) ? full.slice(BASE.length) : full;
