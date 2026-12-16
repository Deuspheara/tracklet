import { Tag } from "lucide-react";
import { Fragment, type ReactNode } from "react";
import type { Activity } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { signatureWords } from "@/features/agent/signed";
import { ProjectIcon } from "@/features/avatars/icons";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { describeChange, labelChanges } from "./feed";

/** One line of the activity: a 16px lead, who did what, and when. */
export function EventLine({
  lead,
  name,
  at,
  signed,
  children,
}: {
  lead: ReactNode;
  name: string;
  at: number;
  /** Who prepared and validated the change, when an agent made it. */
  signed?: string | null;
  children: ReactNode;
}) {
  return (
    <li className="flex min-h-6 items-center gap-2 pl-2.5 text-xs text-fg-tertiary">
      <span className="flex size-4 shrink-0 items-center justify-center">{lead}</span>
      <p className="min-w-0">
        <span className="text-fg-secondary">{name}</span> {children}
        <span className="ml-1.5">· {ago(at)}</span>
        {signed && <span className="block break-words">{signed}</span>}
      </p>
    </li>
  );
}

/** Changes made together: the glyph says what kind the first one is, as on the desktop. */
export function ChangeLine({ events, at }: { events: Activity[]; at: number }) {
  const { lookups } = useWorkspace();
  const [first] = events;
  if (!first) return null;
  const lead = () => {
    if (first.field === "label_ids") return <Tag size={14} aria-hidden />;
    const project =
      first.field === "project_id" &&
      [...lookups.projects.values()].find((p) => p.name === first.to);
    if (project) return <ProjectIcon project={project} size={16} />;
    return <Avatar name={first.actor_name} size={16} />;
  };
  return (
    <EventLine
      lead={lead()}
      name={first.actor_name}
      at={at}
      signed={signatureWords(first.signature)}
    >
      {events.map((event, i) => (
        <Fragment key={event.id}>
          {i > 0 && ` ${t("feed.and")} `}
          <Change event={event} />
        </Fragment>
      ))}
    </EventLine>
  );
}

function Change({ event }: { event: Activity }) {
  const { lookups } = useWorkspace();
  const changes = event.field === "label_ids" ? labelChanges(event) : [];
  if (!changes.length) return describeChange(event);
  const colors = [...lookups.labels.values()];
  return changes.map(({ added, name }, i) => (
    <Fragment key={name}>
      {i > 0 && ` ${t("feed.and")} `}
      {t(added ? "feed.addedLabel" : "feed.removedLabel")}{" "}
      <span
        aria-hidden
        className="mr-1 inline-block size-1.5 rounded-full bg-current align-middle"
        style={{ color: colors.find((l) => l.name === name)?.color }}
      />
      {name}
    </Fragment>
  ));
}
