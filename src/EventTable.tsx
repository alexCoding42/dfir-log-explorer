import {
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type Ref,
} from "react";
import {
  flexRender,
  getCoreRowModel,
  useReactTable,
  type ColumnDef,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  Columns3,
  SearchX,
} from "lucide-react";
import { displayTimestamp, formatBytes } from "./format";
import { ParsingStatusBadge } from "./ParsingStatusBadge";
import {
  literalSearch,
  matchesSearch,
  SearchHighlight,
} from "./SearchHighlight";
import { usePreference, readPreference } from "./preferences";
import type { EventRow, SearchField, SortField, SourceSummary } from "./types";
const columnOptions: { key: SortField; label: string; size: number }[] = [
  { key: "sourceId", label: "Source", size: 200 },
  { key: "lineNumber", label: "Line", size: 64 },
  { key: "timestamp", label: "Timestamp / source offset", size: 242 },
  { key: "sourceIp", label: "Client IP", size: 142 },
  { key: "method", label: "Method", size: 80 },
  { key: "path", label: "Path / URL", size: 280 },
  { key: "status", label: "HTTP status", size: 102 },
  { key: "responseBytes", label: "Response size", size: 115 },
  { key: "referrer", label: "Referer", size: 210 },
  { key: "userAgent", label: "User-Agent", size: 230 },
  { key: "parseStatus", label: "Parser status", size: 120 },
  { key: "preview", label: "Raw log preview", size: 340 },
];
const defaultColumns: SortField[] = [
  "lineNumber",
  "timestamp",
  "parseStatus",
  "preview",
];
const previousDefault = [
  "lineNumber",
  "timestamp",
  "sourceIp",
  "method",
  "path",
  "status",
  "parseStatus",
  "preview",
];

export interface EventTableHandle {
  focusRow: (index: number) => void;
}

interface Props {
  ref?: Ref<EventTableHandle>;
  sources: SourceSummary[];
  rows: EventRow[];
  selectedId: number | null;
  onSelect: (row: EventRow) => void;
  loading: boolean;
  filtered: boolean;
  search: string;
  searchField: SearchField;
  sortBy: SortField;
  descending: boolean;
  onSort: (key: SortField) => void;
}
export function EventTable({
  ref,
  sources,
  rows,
  selectedId,
  onSelect,
  loading,
  filtered,
  search,
  searchField,
  sortBy,
  descending,
  onSort,
}: Props) {
  const parent = useRef<HTMLDivElement>(null);
  const [configuring, setConfiguring] = useState(false);
  const validColumns = (v: unknown): v is SortField[] =>
    Array.isArray(v) &&
    v.includes("lineNumber") &&
    v.every((key) => columnOptions.some((c) => c.key === key));
  const migratedColumns = readPreference<SortField[]>(
    "columns",
    defaultColumns,
    (v): v is SortField[] =>
      validColumns(v) &&
      ![previousDefault, ["sourceId", ...previousDefault]].some(
        (previous) =>
          previous.length === v.length &&
          previous.every((key, i) => key === v[i]),
      ),
  );
  const [visible, setVisible] = usePreference<SortField[]>(
    "columns.v2",
    migratedColumns,
    validColumns,
  );
  const hasEvtx = sources.some((source) => source.parserMode === "evtx");
  const pattern = useMemo(() => literalSearch(search), [search]);
  const columns = useMemo<ColumnDef<EventRow>[]>(
    () =>
      columnOptions.map((c) => ({
        accessorKey: c.key,
        id: c.key,
        header: hasEvtx
          ? c.key === "lineNumber"
            ? "Line / record"
            : c.key === "preview"
              ? "Event preview"
              : c.label
          : c.label,
        size: hasEvtx && c.key === "lineNumber" ? 166 : c.size,
        cell: ({ getValue, row }) => {
          const value =
            c.key === "lineNumber" && row.original.parser === "evtx"
              ? String(row.original.jsonFields?.["evtx.recordId"] ?? "—")
              : getValue<string | number | null>();
          const highlight =
            searchField === "all"
              ? c.key === "preview" || c.key === "timestamp"
              : searchField === "raw"
                ? c.key === "preview"
                : searchField === c.key;
          const render = (text: string | number) =>
            highlight && pattern ? (
              <SearchHighlight text={text} pattern={pattern} />
            ) : (
              text
            );
          if (c.key === "sourceId")
            return (
              <span
                className="cell-value"
                title={sources.find((s) => s.id === value)?.provenance}
              >
                #{value} ·{" "}
                {sources.find((s) => s.id === value)?.name ?? "Unknown source"}
              </span>
            );
          if (c.key === "parseStatus")
            return (
              <ParsingStatusBadge status={value as EventRow["parseStatus"]} />
            );
          if (c.key === "timestamp")
            return (
              <span
                className="mono"
                title={value === null ? undefined : String(value)}
              >
                {render(
                  highlight &&
                    pattern &&
                    value !== null &&
                    matchesSearch(value, pattern)
                    ? value
                    : displayTimestamp(value as string | null),
                )}
              </span>
            );
          if (c.key === "status")
            return <span className="http-code">{render(value ?? "—")}</span>;
          if (c.key === "responseBytes")
            return (
              <span className="mono">
                {value === null
                  ? "—"
                  : highlight && pattern
                    ? render(value)
                    : typeof value === "number"
                      ? formatBytes(value)
                      : `${value} B`}
              </span>
            );
          return (
            <span
              className={
                c.key === "lineNumber"
                  ? "line-number"
                  : c.key === "method"
                    ? "method"
                    : "mono cell-value"
              }
              title={value === null ? undefined : String(value)}
            >
              {render(value ?? "—")}
            </span>
          );
        },
      })),
    [sources, hasEvtx, pattern, searchField],
  );
  const table = useReactTable({
    data: rows,
    columns,
    getCoreRowModel: getCoreRowModel(),
    state: {
      columnVisibility: Object.fromEntries(
        columnOptions.map((c) => [
          c.key,
          visible.includes(c.key) ||
            (c.key === "sourceId" && sources.length > 1),
        ]),
      ),
    },
  });
  const tableRows = table.getRowModel().rows;
  const virtualizer = useVirtualizer({
    count: tableRows.length,
    getScrollElement: () => parent.current,
    estimateSize: () => 38,
    overscan: 8,
  });
  useEffect(() => {
    parent.current?.scrollTo({ top: 0 });
  }, [rows]);
  const grid = table
    .getVisibleLeafColumns()
    .map((c) =>
      c.id === "preview" ? `minmax(${c.getSize()}px, 1fr)` : `${c.getSize()}px`,
    )
    .join(" ");
  const width = table.getTotalSize();
  const revealRow = useCallback(
    (index: number, focus = false) => {
      const scroll = parent.current;
      if (!scroll || index < 0 || index >= rows.length) return;
      function revealMountedRow() {
        const row = scroll?.querySelector<HTMLElement>(
          `[data-index="${index}"]`,
        );
        if (!scroll || !row) return false;
        const bounds = row.getBoundingClientRect();
        const viewport = scroll.getBoundingClientRect();
        const header = scroll
          .querySelector(".table-head")
          ?.getBoundingClientRect();
        const top = bounds.top - (header?.bottom ?? viewport.top);
        const bottom = bounds.bottom - (viewport.top + scroll.clientHeight);
        if (top < 0 || bottom > 0)
          scroll.scrollBy({ top: top < 0 ? top : bottom });
        if (focus) row.focus({ preventScroll: true });
        return true;
      }
      if (!revealMountedRow()) {
        virtualizer.scrollToIndex(index);
        requestAnimationFrame(revealMountedRow);
      }
    },
    [rows.length, virtualizer],
  );
  useImperativeHandle(
    ref,
    () => ({
      focusRow: (index) => revealRow(index, true),
    }),
    [revealRow],
  );
  const selectedIndex = rows.findIndex((row) => row.id === selectedId);
  useEffect(() => {
    const scroll = parent.current;
    if (!scroll || selectedIndex < 0) return;
    const observer = new ResizeObserver(() => revealRow(selectedIndex));
    observer.observe(scroll);
    return () => observer.disconnect();
  }, [revealRow, selectedIndex]);
  return (
    <>
      <div className="table-options">
        <span>
          <span className="live-dot" />{" "}
          {loading ? "Updating results…" : "Events"}
          <small>
            {" "}
            {rows.length} loaded ·{" "}
            {sortBy === "lineNumber" && !descending
              ? "source order"
              : "sorted across all results"}
          </small>
        </span>
        <div className="column-menu">
          <button
            className="text-button"
            aria-expanded={configuring}
            onClick={() => setConfiguring(!configuring)}
          >
            <Columns3 size={14} />
            Columns
          </button>
          {configuring && (
            <fieldset className="column-popover">
              <legend>Visible columns</legend>
              {columnOptions.map((c) => (
                <label key={c.key}>
                  <input
                    type="checkbox"
                    checked={
                      visible.includes(c.key) ||
                      (c.key === "sourceId" && sources.length > 1)
                    }
                    disabled={
                      c.key === "lineNumber" ||
                      (c.key === "sourceId" && sources.length > 1)
                    }
                    onChange={(e) =>
                      setVisible(
                        e.target.checked
                          ? [...visible, c.key]
                          : visible.filter((k) => k !== c.key),
                      )
                    }
                  />
                  {c.label}
                </label>
              ))}
              <button
                className="text-button"
                onClick={() => setVisible(defaultColumns)}
              >
                Reset columns
              </button>
            </fieldset>
          )}
        </div>
      </div>
      <div
        className={`table-shell ${loading ? "is-loading" : ""}`}
        aria-busy={loading}
      >
        <div className="table-scroll" ref={parent}>
          <div
            role="table"
            aria-label="Log events"
            aria-rowcount={rows.length + 1}
            className="event-table"
            style={{ width, minWidth: "100%" }}
          >
            <div role="rowgroup" className="table-head">
              {table.getHeaderGroups().map((group) => (
                <div
                  role="row"
                  key={group.id}
                  className="table-header"
                  style={{ gridTemplateColumns: grid }}
                >
                  {group.headers.map((header) => (
                    <div
                      role="columnheader"
                      key={header.id}
                      aria-sort={
                        sortBy === header.id
                          ? descending
                            ? "descending"
                            : "ascending"
                          : "none"
                      }
                    >
                      <button
                        disabled={loading}
                        onClick={() => onSort(header.id as SortField)}
                      >
                        {flexRender(
                          header.column.columnDef.header,
                          header.getContext(),
                        )}
                        {sortBy === header.id ? (
                          descending ? (
                            <ArrowDown size={12} />
                          ) : (
                            <ArrowUp size={12} />
                          )
                        ) : (
                          <ArrowUpDown size={11} className="sort-icon" />
                        )}
                      </button>
                    </div>
                  ))}
                </div>
              ))}
            </div>
            <div
              role="rowgroup"
              style={{
                height: virtualizer.getTotalSize(),
                position: "relative",
              }}
            >
              {virtualizer.getVirtualItems().map((item) => {
                const row = tableRows[item.index];
                return (
                  <div
                    role="row"
                    aria-rowindex={item.index + 2}
                    aria-selected={selectedId === row.original.id}
                    key={row.original.id}
                    data-index={item.index}
                    className={`table-row ${selectedId === row.original.id ? "selected" : ""}`}
                    style={{
                      gridTemplateColumns: grid,
                      height: item.size,
                      transform: `translateY(${item.start}px)`,
                    }}
                    tabIndex={0}
                    onClick={() => !loading && onSelect(row.original)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        if (!loading) onSelect(row.original);
                      }
                      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                        e.preventDefault();
                        revealRow(
                          item.index + (e.key === "ArrowDown" ? 1 : -1),
                          true,
                        );
                      }
                    }}
                  >
                    {row.getVisibleCells().map((cell) => (
                      <div role="cell" key={cell.id}>
                        {flexRender(
                          cell.column.columnDef.cell,
                          cell.getContext(),
                        )}
                      </div>
                    ))}
                  </div>
                );
              })}
            </div>
          </div>
          {!loading && rows.length === 0 && (
            <div className="no-results">
              <SearchX size={24} />
              <strong>
                {filtered ? "No matching events" : "This file has no events"}
              </strong>
              <span>
                {filtered
                  ? "Adjust your search or remove a filter to see more events."
                  : "Import a file containing at least one line."}
              </span>
            </div>
          )}
        </div>
      </div>
    </>
  );
}
