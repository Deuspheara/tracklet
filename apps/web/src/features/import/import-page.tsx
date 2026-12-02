/** Issues in and out as CSV files. */
import { Download } from "lucide-react";
import { useState } from "react";
import type { Column, ImportReport } from "@/api/generated";
import { Field, Select } from "@/components/tracklet/form";
import { Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { exportHref } from "@/features/insights/export";
import { SettingsPage } from "@/features/settings/settings-page";
import { useWorkspace } from "@/features/workspace/context";
import { ADMIN } from "@/lib/roles";
import { JiraImport } from "./jira-import";
import { useImport } from "./use-import";

const COLUMNS: [Column, string][] = [
  ["title", "Title"],
  ["description", "Description"],
  ["status", "Status"],
  ["priority", "Priority"],
  ["estimate", "Estimate"],
  ["assignee", "Assignee"],
  ["labels", "Labels"],
  ["project", "Project"],
  ["due_date", "Due date"],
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
      setRefused("The file is larger than 4 MB. Split it and import the parts.");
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
    <SettingsPage title="Import and export" description="Issues in and out as CSV files.">
      <Section title="Export">
        <p className="mb-2 text-fg-tertiary">
          Every issue you can read. A list's own button exports what it shows.
        </p>
        <a
          href={exportHref(ws, {})}
          download
          className="inline-flex h-8 items-center gap-2 rounded-md border border-strong px-3 font-medium text-fg hover:bg-popover-hover"
        >
          <Download size={14} /> Export all issues
        </a>
      </Section>
      <Section title="Import">
        <div className="flex flex-col gap-3">
          <Field label="Into team">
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
                {directory.teams.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </Select>
            )}
          </Field>
          <Field label="CSV file" hint="Up to 2000 rows. A column of titles is needed.">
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
              <span className="font-medium text-fg">
                {done} {done === 1 ? "issue" : "issues"} imported
              </span>
              <Button
                size="sm"
                variant="outline"
                disabled={importer.isBusy}
                onClick={() => void importer.undo()}
              >
                Undo import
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
        <caption className="mb-1 text-left font-medium text-fg">Columns</caption>
        <tbody>
          {report.headers.map((header, i) => (
            // Two columns may share a header; their place tells them apart.
            // biome-ignore lint/suspicious/noArrayIndexKey: see above
            <tr key={i}>
              <th scope="row" className="py-1 pr-3 text-left font-normal text-fg-secondary">
                {header || `Column ${i + 1}`}
              </th>
              <td className="py-1">
                <Select
                  aria-label={`What ${header || `column ${i + 1}`} feeds`}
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
                  <option value="">Not imported</option>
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
        {report.ready} of {report.rows} rows can be imported.
        {report.preview.length > 0 && ` First: ${report.preview.join(", ")}`}
      </p>
      {report.new_labels.length > 0 && (
        <p className="text-fg-secondary">New labels: {report.new_labels.join(", ")}</p>
      )}
      {report.problems.length > 0 && (
        <ul aria-label="Problems" className="max-h-40 overflow-y-auto text-xs text-fg-tertiary">
          {report.problems.map((p) => (
            <li key={`${p.row}:${p.message}`}>
              Row {p.row}: {p.message}
            </li>
          ))}
        </ul>
      )}
      <div>
        <Button disabled={busy || report.ready === 0} onClick={onImport}>
          Import {report.ready} issues
        </Button>
      </div>
    </>
  );
}
