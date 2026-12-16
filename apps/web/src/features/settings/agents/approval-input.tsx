/** The text, numbers and switches an agent wants to write, open to change before approving. */

import { useId } from "react";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { type Key, t } from "@/i18n";

export type Args = Record<string, unknown>;
/** What the person typed, by argument name. */
export type Edits = Record<string, string | boolean>;

const NAMES: Record<string, Key> = {
  title: "agentSettings.field.title",
  description: "agentSettings.field.description",
  comment: "agentSettings.field.comment",
  body: "agentSettings.field.body",
  state: "agentSettings.field.state",
  priority: "agentSettings.field.priority",
  name: "agentSettings.field.name",
  pull_request: "agentSettings.field.pullRequest",
};

/** Which row is meant: the server refuses a change of it, and an id says nothing to a person. */
const POINTS = /^(id|issue|.*_ids?)$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export const editable = (input: Args) =>
  Object.entries(input).filter(
    (e): e is [string, string | number | boolean] =>
      !POINTS.test(e[0]) &&
      (typeof e[1] === "number" ||
        typeof e[1] === "boolean" ||
        (typeof e[1] === "string" && !UUID.test(e[1]))),
  );

/** What is written too but has no field here, so that it stays in sight while editing. */
export const fixed = (input: Args) =>
  Object.entries(input).filter(
    ([name, value]) => !POINTS.test(name) && value !== null && typeof value === "object",
  );

/** The whole object, as the decision takes it, with the person's changes. */
export function edited(input: Args, edits: Edits): Args {
  const out = { ...input };
  for (const [name, value] of editable(input)) {
    const typed = edits[name];
    if (typed === undefined) {
      continue;
    }
    // An emptied number keeps what was asked.
    out[name] = typeof value !== "number" ? typed : typed === "" ? value : Number(typed);
  }
  return out;
}

export function ApprovalInput({
  input,
  edits,
  onChange,
}: {
  input: Args;
  edits: Edits;
  onChange: (edits: Edits) => void;
}) {
  const prefix = useId();
  return (
    <div className="flex flex-col gap-2">
      {editable(input).map(([name, value]) => {
        const label = NAMES[name] ? t(NAMES[name]) : name.replaceAll("_", " ");
        const set = (typed: string | boolean) => onChange({ ...edits, [name]: typed });
        const text = String(edits[name] ?? value);
        const long =
          name === "comment" || name === "description" || name === "body" || /\n/.test(text);
        return (
          <div key={name} className="flex flex-col items-start gap-1">
            <label htmlFor={`${prefix}-${name}`} className="text-xs text-fg-secondary">
              {label}
            </label>
            {typeof value === "boolean" ? (
              <Switch
                id={`${prefix}-${name}`}
                checked={Boolean(edits[name] ?? value)}
                onCheckedChange={set}
              />
            ) : long ? (
              <Textarea
                id={`${prefix}-${name}`}
                value={text}
                onChange={(e) => set(e.target.value)}
              />
            ) : (
              <Input
                id={`${prefix}-${name}`}
                type={typeof value === "number" ? "number" : "text"}
                value={text}
                onChange={(e) => set(e.target.value)}
              />
            )}
          </div>
        );
      })}
    </div>
  );
}
