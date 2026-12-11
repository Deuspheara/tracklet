import { useNavigate } from "@tanstack/react-router";
import type { Line } from "@/api/generated";
import { insert, useRecords, useWrite } from "@/api/records";
import type { DocumentRecord } from "@/api/records.gen";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

/** The documents not archived, templates included, by title. */
export function useDocuments() {
  const query = useRecords("document");
  const documents = (query.data ?? [])
    .filter((d) => d.archived_at === null)
    .sort((a, b) => titleOf(a).localeCompare(titleOf(b)));
  return { documents, isPending: query.isPending, error: query.error };
}

export const titleOf = (document: Pick<DocumentRecord, "title">) =>
  document.title.trim() || t("documents.untitled");

export interface NewDocument {
  team_id?: string | null;
  project_id?: string | null;
  issue_id?: string | null;
  title?: string;
  content?: Line[];
}

/** Make a document and open it. */
export function useNewDocument() {
  const { write, isPending } = useWrite();
  const create = useDocumentCreation(write);
  return { create, isPending };
}

/** Makes a document and opens it. */
export function useDocumentCreation(given?: ReturnType<typeof useWrite>["write"]) {
  const { slug } = useWorkspace();
  const own = useWrite();
  const write = given ?? own.write;
  const navigate = useNavigate();
  return async ({ title = "", content = [], ...about }: NewDocument = {}) => {
    const id = crypto.randomUUID();
    await write(insert("document", { ...about, title, content, is_template: false }, id));
    void navigate({ to: "/$slug/document/$id", params: { slug, id } });
  };
}
