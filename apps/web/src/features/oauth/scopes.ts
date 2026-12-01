/** What an app asks for, said in words a person can agree to. */

const WORDS: Record<string, string> = {
  read: "Read issues, projects and comments you can see",
  comment: "Comment as you",
  write: "Create and change issues and projects as you",
  webhooks: "Be told when issues, comments or projects change",
};

/** One line per scope, in a fixed order; what `write` implies is not repeated. */
export function scopeLines(scopes: readonly string[]): string[] {
  const has = new Set(scopes);
  return ["read", "comment", "write", "webhooks"]
    .filter((s) => has.has(s))
    .filter((s) => !(s === "comment" && has.has("write")))
    .map((s) => WORDS[s] ?? s);
}

/** Who stands behind an app: where its answer goes, or that it runs on this device. */
export function appOrigin(domain: string | null | undefined): string {
  return domain ?? "an app on this device";
}
