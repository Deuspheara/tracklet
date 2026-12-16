/** Issues in and out as CSV files. */

import { Download } from "lucide-react";
import { useState } from "react";
import type { Column, ImportReport } from "@/api/generated";
import { Field, Select } from "@/components/tracklet/form";
import { Section } from "@/components/tracklet/page";
import { Button, buttonVariants } from "@/components/ui/button";
import { exportHref } from "@/features/insights/export";
import { SettingsPage } from "@/features/settings/settings-page";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ADMIN } from "@/lib/roles";
import { JiraImport } from "./jira-import";
import { useImport } from "./use-import";

const COLUMNS: [Column, string][] = [
  ["title", t("issue.title")],
  ["description", t("issue.description")],
  ["status", t("field.status")],
  ["priority", t("field.priority")],
  ["estimate", t("issue.estimate")],
  ["assignee", t("issue.assignee")],
  ["labels", t("issue.labels")],
  ["project", t("projects.project")],
  ["due_date", t("issue.dueDate")],
];

/** The server reads no more. */
const MOST_BYTES = 4 * 1024 * 1024;

export function ImportPage() {
  const { id: ws, directory } = useWorkspace();
  const [teamId, setTeam] = useState(directory.teams[0]?.id ?? "");
  const [file, setFile] = useState<{ name: string; text: string } | null>(null);
  const [refused, setRefused] = useState("");
  const importer = useImport();

  const choose = async (chosen: File | undefined) => {
    importer.reset();
    setFile(null);
    setRefused("");
    if (!chosen) return;
    if (chosen.size > MOST_BYTES) {
      setRefused(t("import.tooLarge"));
      return;
    }
    const text = await chosen.text();
    setFile({ name: chosen.name, text });
    // A new file starts from what its own headers suggest.
    importer.run(teamId, text, true, "guess");
  };
  const report = importer.report;
  const done = report ? report.created.length : 0;

  return (
    <SettingsPage title={t("import.title")} description={t("import.description")}>
      <Section title={t("import.export")}>
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-(--radius-card) border border-subtle bg-raised px-4 py-3">
          <p className="min-w-0 flex-1 basis-64 text-fg-tertiary">{t("import.exportNote")}</p>
          <a href={exportHref(ws, {})} download className={buttonVariants({ variant: "outline" })}>
            <Download size={14} /> {t("import.exportAll")}
          </a>
        </div>
      </Section>
      <Section title={t("import.import")}>
        <div className="flex flex-col gap-3 rounded-(--radius-card) border border-subtle bg-raised p-4">
          <Field label={t("import.intoTeam")}>
            {(id) => (
              <Select
                id={id}
                className="w-64"
                value={teamId}
                onChange={(e) => {
                  setTeam(e.target.value);
                  if (file) importer.run(e.target.value, file.text, true);
                }}
              >
                {directory.teams.map((team) => (
                  <option key={team.id} value={team.id}>
                    {team.name}
                  </option>
                ))}
              </Select>
            )}
          </Field>
          <Field label={t("import.file")} hint={t("import.fileHint")}>
            {(id) => (
              <input
                id={id}
                type="file"
                accept=".csv,text/csv"
                className="text-fg-secondary"
                onChange={(e) => void choose(e.target.files?.[0])}
              />
            )}
          </Field>
          {refused && (
            <p role="alert" className="text-danger">
              {refused}
            </p>
          )}
          {file && report && done === 0 && (
            <Review
              report={report}
              columns={importer.columns}
              busy={importer.isBusy}
              onColumns={(columns) => importer.run(teamId, file.text, true, columns)}
              onImport={() => importer.run(teamId, file.text, false)}
            />
          )}
          {done > 0 && (
            <div role="status" className="flex items-center gap-3">
              <span className="font-medium text-fg">{t("import.imported", { count: done })}</span>
              <Button
                size="sm"
                variant="outline"
                disabled={importer.isBusy}
                onClick={() => void importer.undo()}
              >
                {t("import.undo")}
              </Button>
            </div>
          )}
        </div>
      </Section>
      {/* It adds members: admins only, as the server says. */}
      {directory.me.role >= ADMIN && <JiraImport />}
    </SettingsPage>
  );
}

/** What would happen, before it does. */
function Review({
  report,
  columns,
  busy,
  onColumns,
  onImport,
}: {
  report: ImportReport;
  columns: (Column | null)[];
  busy: boolean;
  onColumns: (columns: (Column | null)[]) => void;
  onImport: () => void;
}) {
  return (
    <>
      <table className="w-full">
        <caption className="mb-1 text-left font-medium text-fg">{t("import.columns")}</caption>
        <tbody>
          {report.headers.map((header, i) => (
            // Two columns may share a header; their place tells them apart.
            // biome-ignore lint/suspicious/noArrayIndexKey: see above
            <tr key={i}>
              <th scope="row" className="py-1 pr-3 text-left font-normal text-fg-secondary">
                {header || t("import.column", { number: i + 1 })}
              </th>
              <td className="py-1">
                <Select
                  aria-label={
                    header
                      ? t("import.feeds", { name: header })
                      : t("import.columnFeeds", { number: i + 1 })
                  }
                  className="h-7 w-44"
                  value={columns[i] ?? ""}
                  onChange={(e) =>
                    onColumns(
                      columns.map((column, at) => {
                        const picked = (e.target.value || null) as Column | null;
                        if (at === i) return picked;
                        // One column feeds each property.
                        return column === picked ? null : column;
                      }),
                    )
                  }
                >
                  <option value="">{t("import.notImported")}</option>
                  {COLUMNS.map(([id, label]) => (
                    <option key={id} value={id}>
                      {label}
                    </option>
                  ))}
                </Select>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="text-fg">
        {t("import.ready", { ready: report.ready, rows: report.rows })}
        {report.preview.length > 0 &&
          ` ${t("import.first", { titles: report.preview.join(", ") })}`}
      </p>
      {report.new_labels.length > 0 && (
        <p className="text-fg-secondary">
          {t("import.newLabels", { names: report.new_labels.join(", ") })}
        </p>
      )}
      {report.problems.length > 0 && (
        <ul
          aria-label={t("import.problems")}
          className="max-h-40 overflow-y-auto text-xs text-fg-tertiary"
        >
          {report.problems.map((p) => (
            <li key={`${p.row}:${p.message}`}>
              {t("import.problem", { row: p.row, message: p.message })}
            </li>
          ))}
        </ul>
      )}
      <div>
        <Button disabled={busy || report.ready === 0} onClick={onImport}>
          {t("import.run", { count: report.ready })}
        </Button>
      </div>
    </>
  );
}
