import { cn } from "cn";
import { CircleUserRound } from "lucide-react";
import type { Person } from "@/api/generated";
import { Companion } from "@/features/avatars/art";
import { useOptionalWorkspace } from "@/features/workspace/context";
import { type AvatarChoice, avatarTones, defaultAvatar, isCharacter, isFace } from "@/lib/avatar";
import { avatarColor } from "@/lib/colors";

/** What the server resolved for a person; older servers send none and the id decides. */
export function avatarOf(person: Person): AvatarChoice {
  const sent = (person as Person & { avatar?: { character?: string; face?: string } }).avatar;
  const fallback = defaultAvatar(person.id, person.is_agent);
  return {
    character: isCharacter(sent?.character) ? sent.character : fallback.character,
    face: isFace(sent?.face) ? sent.face : fallback.face,
  };
}

/** A person's character on a tile in their colour: round for people, rounded for agents. */
export function Avatar({
  name,
  agent = false,
  size = 18,
  className,
  user,
  choice,
  color,
}: {
  name: string;
  agent?: boolean;
  size?: number;
  className?: string;
  /** Whom it shows, when the caller has them; otherwise found by `name` in the workspace. */
  user?: Person;
  /** Overrides, for the preview in a picker. */
  choice?: AvatarChoice;
  color?: string;
}) {
  const workspace = useOptionalWorkspace();
  const person = user ?? workspace?.lookups.usersByName.get(name);
  const isAgent = agent || !!person?.is_agent;
  const shown = choice ?? (person ? avatarOf(person) : undefined);
  const radius = isAgent ? size * 0.28 : "50%";
  const label = isAgent ? `${name} (agent)` : name;
  if (!shown) {
    // Someone the directory does not know (left, or a name only): their initial.
    return (
      <span
        role="img"
        aria-label={label}
        title={name}
        className={cn(
          "inline-flex shrink-0 select-none items-center justify-center font-medium text-white",
          className,
        )}
        style={{
          width: size,
          height: size,
          borderRadius: radius,
          background: avatarColor(name),
          fontSize: Math.max(10, size * 0.5),
          lineHeight: 1,
        }}
      >
        {(name.trim()[0] ?? "?").toUpperCase()}
      </span>
    );
  }
  const tones = avatarTones(color ?? person?.color ?? "#5f64d5");
  return (
    <span
      role="img"
      aria-label={label}
      title={name}
      className={cn("inline-flex shrink-0 select-none overflow-hidden", className)}
      style={{ width: size, height: size, borderRadius: radius, background: tones.tile }}
    >
      <svg viewBox="0 0 100 100" width={size} height={size} aria-hidden>
        <Companion character={shown.character} face={shown.face} body={tones.body} />
      </svg>
    </span>
  );
}

/** Where an assignee would be, when there is none. */
export function NoAvatar({ size = 18 }: { size?: number }) {
  return (
    <CircleUserRound
      size={size}
      strokeWidth={1.5}
      className="shrink-0 text-fg-quaternary"
      aria-label="Unassigned"
      role="img"
    />
  );
}
