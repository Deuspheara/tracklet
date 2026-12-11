/** What an app asks for, said in words a person can agree to. */
import { t } from "@/i18n";

const WORDS: Record<string, string> = {
  read: t("oauth.scope.read"),
  comment: t("oauth.scope.comment"),
  write: t("oauth.scope.write"),
  webhooks: t("oauth.scope.webhooks"),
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
  return domain ?? t("oauth.onThisDevice");
}
