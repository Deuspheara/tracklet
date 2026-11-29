/** A plain sortable table in the desktop's row style, on TanStack Table. */
import {
  type ColumnDef,
  createSortedRowModel,
  type RowData,
  rowSortingFeature,
  sortFns,
  tableFeatures,
  useTable,
} from "@tanstack/react-table";
import { ArrowDown, ArrowUp } from "lucide-react";
import type { ReactNode } from "react";

export const features = tableFeatures({
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
  sortFns,
});

export type Column<T extends RowData> = ColumnDef<typeof features, T>;

export function DataTable<T extends RowData>({
  label,
  columns,
  data,
  empty,
  groups,
}: {
  label: string;
  columns: Column<T>[];
  data: T[];
  empty: ReactNode;
  /** Headings the rows are listed under, and which of them each row belongs to. */
  groups?: { headings: { key: string; title: string }[]; of: (row: T) => string[] };
}) {
  // The table instance changes in place, which the compiler's memoising would miss.
  "use no memo";
  const table = useTable({ features, columns, data });
  if (data.length === 0) return empty;
  const sorted = table.getRowModel().rows;
  // A heading with nothing under it is left out; the sorting holds under each.
  const sections = groups
    ? groups.headings
        .map((heading) => ({
          heading,
          rows: sorted.filter((row) => groups.of(row.original).includes(heading.key)),
        }))
        .filter((section) => section.rows.length > 0)
    : [{ heading: undefined, rows: sorted }];
  return (
    <div className="min-h-0 flex-1 overflow-auto">
      <table aria-label={label} className="w-full min-w-[640px] border-collapse text-left">
        <thead className="sticky top-0 z-10 bg-canvas">
          {table.getHeaderGroups().map((group) => (
            <tr key={group.id} className="h-9 border-b border-subtle">
              {group.headers.map((header) => {
                const sorted = header.column.getIsSorted();
                return (
                  <th
                    key={header.id}
                    aria-sort={
                      sorted === "asc" ? "ascending" : sorted === "desc" ? "descending" : "none"
                    }
                    className="px-3 text-xs font-medium text-fg-tertiary first:pl-(--size-row-pad-l)"
                  >
                    <button
                      type="button"
                      onClick={header.column.getToggleSortingHandler()}
                      className="flex items-center gap-1 hover:text-fg"
                    >
                      <table.FlexRender header={header} />
                      {sorted === "asc" && <ArrowUp size={12} />}
                      {sorted === "desc" && <ArrowDown size={12} />}
                    </button>
                  </th>
                );
              })}
            </tr>
          ))}
        </thead>
        {sections.map(({ heading, rows }) => (
          <tbody key={heading?.key ?? ""}>
            {heading && (
              <tr className="h-9 bg-group-header">
                <th
                  scope="rowgroup"
                  colSpan={columns.length}
                  className="px-3 font-medium text-fg-secondary first:pl-(--size-row-pad-l)"
                >
                  {heading.title} <span className="text-fg-tertiary">{rows.length}</span>
                </th>
              </tr>
            )}
            {rows.map((row) => (
              <tr
                key={row.id}
                className="h-(--size-row-h) border-b border-subtle hover:bg-row-hover"
              >
                {row.getAllCells().map((cell) => (
                  // A narrow window scrolls the table sideways; its rows stay one line high.
                  <td key={cell.id} className="px-3 whitespace-nowrap first:pl-(--size-row-pad-l)">
                    <table.FlexRender cell={cell} />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        ))}
      </table>
    </div>
  );
}
