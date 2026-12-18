/** The Mac app signs in through the browser: it sends a challenge, the server answers a code. */

/** 32 bytes in base64url, as the Mac app writes its challenge. */
export const CHALLENGE = /^[A-Za-z0-9_-]{43}$/;

export const appAddress = (code: string) => `tracklet://signin/${encodeURIComponent(code)}`;
