/** The documents of one project or issue, with a way to start one. */

import { Plus } from "lucide-react";
import { IconButton } from "@/components/tracklet/icon-button";
import { Section } from "@/features/issue-detail/section";
import { t } from "@/i18n";
import { DocumentList } from "./documents-page";
import { type NewDocument, useDocuments, useNewDocument } from "./queries";

export function LinkedDocuments({
  about,
  quiet = false,
}: {
  /** Nothing at all while there is no document: the screen offers a new one elsewhere. */
  quiet?: boolean;
  /** What the documents belong to; a new one belongs there too. */
  about: Pick<NewDocument, "project_id" | "issue_id" | "team_id">;
}) {
  const { documents } = useDocuments();
  const { create } = useNewDocument();
  const linked = documents.filter(
    (d) =>
      !d.is_template &&
      (about.issue_id ? d.issue_id === about.issue_id : d.project_id === about.project_id),
  );
  if (quiet && linked.length === 0) return null;
  return (
    <Section
      title={t("doc.title")}
      action={
        <IconButton label={t("doc.new")} onClick={() => void create(about)}>
          <Plus size={14} />
        </IconButton>
      }
    >
      <DocumentList label={t("doc.title")} documents={linked} />
    </Section>
  );
}
