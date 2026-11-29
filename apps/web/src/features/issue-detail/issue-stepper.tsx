/** "3 / 20" with the arrows to the issues around this one in the list you came from. */
import { useNavigate } from "@tanstack/react-router";
import { ChevronDown, ChevronUp } from "lucide-react";
import { IconButton } from "@/components/tracklet/icon-button";
import { orderAround, useSiblingCommands } from "@/features/commands/siblings";
import { useWorkspace } from "@/features/workspace/context";

export function IssueStepper({ identifier }: { identifier: string }) {
  const { slug } = useWorkspace();
  const navigate = useNavigate();
  const found = orderAround(identifier);
  const go = (to: string) =>
    void navigate({ to: "/$slug/issue/$identifier", params: { slug, identifier: to } });
  useSiblingCommands(found, go);
  if (!found) return null;
  const { previous, next, at, of } = found;
  return (
    <span className="mr-1 flex items-center max-sm:hidden">
      <span className="mr-1 text-xs text-fg-tertiary tabular-nums">
        {at} / {of}
      </span>
      <IconButton
        label="Previous issue"
        disabled={!previous}
        onClick={() => previous && go(previous)}
      >
        <ChevronUp size={15} />
      </IconButton>
      <IconButton label="Next issue" disabled={!next} onClick={() => next && go(next)}>
        <ChevronDown size={15} />
      </IconButton>
    </span>
  );
}
