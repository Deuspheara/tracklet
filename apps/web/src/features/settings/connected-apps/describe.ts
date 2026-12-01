/** How Settings → Connected apps words an app and what it did. */

/** What kind of app it is and how its changes are made. */
export function kindLabel(kind: string): string {
  return kind === "automation"
    ? "Automation: changes like you"
    : "Assistant: changes follow agent rules";
}

/** One change an app made, as a short sentence. */
export function changeLine(model: string, action: string): string {
  const what = model.replace(/_/g, " ");
  const verb: Record<string, string> = {
    create: "Created",
    update: "Changed",
    delete: "Removed",
    archive: "Archived",
    unarchive: "Restored",
  };
  return `${verb[action] ?? "Changed"} ${/^[aeiou]/.test(what) ? "an" : "a"} ${what}`;
}
