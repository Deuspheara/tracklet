import { Link, useNavigate } from "@tanstack/react-router";
import { Bell, BellRing, History, MoreHorizontal } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { archive, put, remove, unarchive, update, useRecords, useWrite } from "@/api/records";
import type { DocumentRecord } from "@/api/records.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { IconButton } from "@/components/tracklet/icon-button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { DocumentView } from "./document-view";
import { HistoryDialog } from "./history-dialog";
import { titleOf, useDocuments } from "./queries";

export function DocumentPage({ documentId }: { documentId: string }) {
  const { documents, isPending } = useDocuments();
  const document = documents.find((d) => d.id === documentId);
  if (document) return <Found key={document.id} document={document} />;
  return (
    <>
      <PageHeader crumbs={["Document"]} />
      {!isPending && (
        <EmptyState title="Document not found">It may have been archived or deleted.</EmptyState>
      )}
    </>
  );
}

function Found({ document }: { document: DocumentRecord }) {
  const { slug } = useWorkspace();
  const [history, setHistory] = useState(false);
  return (
    <>
      <PageHeader
        crumbs={[
          <Link key="all" to="/$slug/documents" params={{ slug }}>
            Documents
          </Link>,
          titleOf(document),
        ]}
        actions={
          <>
            <FollowButton documentId={document.id} />
            <IconButton label="Version history" onClick={() => setHistory(true)}>
              <History size={15} />
            </IconButton>
            <Menu document={document} />
          </>
        }
      />
      <DocumentView document={document} />
      {history && <HistoryDialog documentId={document.id} onClose={() => setHistory(false)} />}
    </>
  );
}

/** Followers hear when someone else changes the document or comments on it. */
function FollowButton({ documentId }: { documentId: string }) {
  const { me } = useWorkspace();
  const { send } = useWrite();
  // Subscriptions are private: the rows readable here are yours.
  const mine = useRecords("document_subscription", { field: "document_id", value: documentId });
  const current = mine.data?.[0];
  return (
    <IconButton
      label={current ? "Stop following" : "Follow document"}
      aria-pressed={!!current}
      onClick={() =>
        send(
          current
            ? remove("document_subscription", current.id)
            : put("document_subscription", { user_id: me, document_id: documentId }),
        )
      }
    >
      {current ? <BellRing size={15} className="text-brand" /> : <Bell size={15} />}
    </IconButton>
  );
}

function Menu({ document }: { document: DocumentRecord }) {
  const { slug } = useWorkspace();
  const { send, write } = useWrite();
  const navigate = useNavigate();
  const putAway = () =>
    void write(archive("document", document.id)).then(() => {
      toast("Document archived", {
        action: { label: "Undo", onClick: () => send(unarchive("document", document.id)) },
      });
      void navigate({ to: "/$slug/documents", params: { slug } });
    });
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label="Document actions"
        className="flex size-7 items-center justify-center rounded-md text-fg-tertiary hover:bg-popover-hover hover:text-fg"
      >
        <MoreHorizontal size={16} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-48">
        <DropdownMenuItem
          onClick={() =>
            send(update("document", document.id, { is_template: !document.is_template }))
          }
        >
          {document.is_template ? "Make an ordinary document" : "Use as a template"}
        </DropdownMenuItem>
        <DropdownMenuItem variant="destructive" onClick={putAway}>
          Archive document
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
