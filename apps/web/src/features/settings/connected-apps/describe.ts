/** How Settings → Connected apps words an app and what it did. */
import { type Key, t } from "@/i18n";
import { MESSAGES } from "@/i18n/messages.gen";

/** What kind of app it is and how its changes are made. */
export function kindLabel(kind: string): string {
  return kind === "automation"
    ? t("connectedApps.kind.automation")
    : t("connectedApps.kind.assistant");
}

const ACTIONS: Record<string, Key> = {
  create: "connectedApps.action.create",
  update: "connectedApps.action.update",
  delete: "connectedApps.action.delete",
  archive: "connectedApps.action.archive",
  unarchive: "connectedApps.action.unarchive",
};

/** What was changed, with its article. */
function thing(model: string): string {
  const key = `connectedApps.model.${model}`;
  if (Object.hasOwn(MESSAGES.en, key)) return t(key as Key);
  const name = model.replace(/_/g, " ");
  return /^[aeiou]/.test(name)
    ? t("connectedApps.model.otherAn", { name })
    : t("connectedApps.model.otherA", { name });
}

/** One change an app made, as a short sentence. */
export function changeLine(model: string, action: string): string {
  return t(ACTIONS[action] ?? "connectedApps.action.update", { what: thing(model) });
}
