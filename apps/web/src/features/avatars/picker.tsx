/** The pickers of a person's character and a project's icon, as in the style A mockup. */
import { cn } from "cn";
import { Shuffle } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import type { Person, ProjectRef } from "@/api/generated";
import { update, useWrite } from "@/api/records";
import { Avatar, avatarOf } from "@/components/tracklet/avatar";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import {
  type AvatarChoice,
  CHARACTERS,
  FACES,
  PROJECT_ICONS,
  type ProjectIconName,
  SWATCHES,
} from "@/lib/avatar";
import { Glyph256, iconOf, ProjectIcon } from "./icons";
import { putAvatar, putProjectIcon } from "./write";

const pick = <T,>(list: readonly T[]): T => list[Math.floor(Math.random() * list.length)] as T;

function Tile({
  label,
  selected,
  onClick,
  children,
}: {
  label: string;
  selected: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-pressed={selected}
      onClick={onClick}
      className="flex h-11 items-center justify-center rounded-lg border-2 border-transparent text-fg hover:bg-popover-hover aria-pressed:border-brand aria-pressed:bg-brand/10"
    >
      {children}
    </button>
  );
}

function Swatches({
  value,
  onChange,
  label,
}: {
  value: string;
  onChange: (color: string) => void;
  label: string;
}) {
  return (
    <fieldset className="flex flex-wrap gap-2.5" aria-label={label}>
      {SWATCHES.map((color) => (
        <button
          key={color}
          type="button"
          aria-label={color}
          aria-pressed={color.toLowerCase() === value.toLowerCase()}
          onClick={() => onChange(color)}
          style={{ background: color }}
          className={cn(
            "size-[22px] rounded-full outline-offset-2 hover:scale-110",
            "aria-pressed:outline-2 aria-pressed:outline-fg",
          )}
        />
      ))}
    </fieldset>
  );
}

const Heading = ({ children }: { children: ReactNode }) => (
  <h4 className="mt-1 text-xs font-semibold text-fg-tertiary">{children}</h4>
);

/** What was just chosen shows at once; the server's answer takes over when it arrives. */
function useDraft<T>(server: T, same: (a: T, b: T) => boolean) {
  const [draft, setDraft] = useState<T | undefined>();
  useEffect(() => {
    if (draft !== undefined && same(draft, server)) setDraft(undefined);
  }, [draft, server, same]);
  return [draft ?? server, setDraft] as const;
}

const sameChoice = (a: AvatarChoice, b: AvatarChoice) =>
  a.character === b.character && a.face === b.face;
const sameText = (a: string, b: string) => a === b;

/** Your own character, face and colour. */
export function AvatarPicker({ user }: { user: Person }) {
  const { send } = useWrite();
  const [choice, setChoice] = useDraft(avatarOf(user), sameChoice);
  const [color, setColor] = useDraft(user.color, sameText);
  const changeChoice = (next: AvatarChoice) => {
    setChoice(next);
    send(putAvatar(user.id, next));
  };
  const changeColor = (next: string) => {
    setColor(next);
    send(update("user", user.id, { color: next }));
  };
  return (
    <Popover>
      <PopoverTrigger
        aria-label="Change your avatar"
        className="flex rounded-full hover:ring-2 hover:ring-brand/40"
      >
        <Avatar name={user.name} size={32} user={user} choice={choice} color={color} />
      </PopoverTrigger>
      <PopoverContent align="end" className="w-80 gap-1.5 p-3">
        <div className="flex items-center gap-3">
          <Avatar name={user.name} size={48} user={user} choice={choice} color={color} />
          <b className="flex-1 text-fg">Your avatar</b>
          <Button
            size="sm"
            variant="outline"
            onClick={() => {
              changeChoice({ character: pick(CHARACTERS), face: pick(FACES) });
              changeColor(pick(SWATCHES));
            }}
          >
            <Shuffle /> Surprise me
          </Button>
        </div>
        <Heading>Character</Heading>
        <div className="grid grid-cols-6 gap-1.5">
          {CHARACTERS.map((character) => (
            <Tile
              key={character}
              label={character}
              selected={choice.character === character}
              onClick={() => changeChoice({ ...choice, character })}
            >
              <Avatar
                name={user.name}
                size={34}
                user={user}
                choice={{ character, face: choice.face }}
                color={color}
              />
            </Tile>
          ))}
        </div>
        <Heading>Face</Heading>
        <div className="grid grid-cols-6 gap-1.5">
          {FACES.map((face) => (
            <Tile
              key={face}
              label={face}
              selected={choice.face === face}
              onClick={() => changeChoice({ ...choice, face })}
            >
              <Avatar
                name={user.name}
                size={34}
                user={user}
                choice={{ character: choice.character, face }}
                color={color}
              />
            </Tile>
          ))}
        </div>
        <Heading>Colour</Heading>
        <Swatches label="Avatar colour" value={color} onChange={changeColor} />
      </PopoverContent>
    </Popover>
  );
}

/** A project's icon and colour. */
export function ProjectIconPicker({
  project,
  onColor,
}: {
  project: ProjectRef;
  onColor: (color: string) => void;
}) {
  const { send } = useWrite();
  const [icon, setIcon] = useDraft<string>(iconOf(project), sameText);
  const [color, setColor] = useDraft(project.color, sameText);
  const changeIcon = (next: ProjectIconName) => {
    setIcon(next);
    send(putProjectIcon(project.id, next));
  };
  const changeColor = (next: string) => {
    setColor(next);
    onColor(next);
  };
  return (
    <Popover>
      <PopoverTrigger
        aria-label="Change the project icon"
        className="flex rounded-lg hover:ring-2 hover:ring-brand/40"
      >
        <ProjectIcon project={project} size={28} icon={icon as ProjectIconName} color={color} />
      </PopoverTrigger>
      <PopoverContent align="end" className="w-80 gap-1.5 p-3">
        <div className="flex items-center gap-3">
          <ProjectIcon project={project} size={48} icon={icon as ProjectIconName} color={color} />
          <b className="flex-1 text-fg">Project icon</b>
          <Button
            size="sm"
            variant="outline"
            onClick={() => {
              changeIcon(pick(PROJECT_ICONS));
              changeColor(pick(SWATCHES));
            }}
          >
            <Shuffle /> Surprise me
          </Button>
        </div>
        <Heading>Symbol</Heading>
        <div className="grid grid-cols-6 gap-1.5">
          {PROJECT_ICONS.map((name) => (
            <Tile
              key={name}
              label={name.replaceAll("-", " ")}
              selected={icon === name}
              onClick={() => changeIcon(name)}
            >
              <Glyph256 name={name} size={22} />
            </Tile>
          ))}
        </div>
        <Heading>Colour</Heading>
        <Swatches label="Project colour" value={color} onChange={changeColor} />
      </PopoverContent>
    </Popover>
  );
}
