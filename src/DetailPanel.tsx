import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Copy,
  Filter,
  X,
  FileText,
  ChevronLeft,
  ChevronRight,
} from "lucide-react";
import { displayTimestamp } from "./format";
import { ParsingStatusBadge } from "./ParsingStatusBadge";
import {
  literalSearch,
  matchesSearch,
  SearchHighlight,
} from "./SearchHighlight";
import type {
  EventDetail,
  FieldFilter,
  JsonFilter,
  ParseStatus,
  SearchField,
  SourceSummary,
} from "./types";
type Tab = "Details" | "Raw Log" | "Parse Diagnostics";
const windowsAttributeLabels: Record<string, string> = {
  "evtx.provider": "Provider",
  "evtx.eventId": "Event ID",
  "evtx.channel": "Channel",
  "evtx.computer": "Computer",
};
const auditAttributeLabels: Record<string, string> = {
  "audit.id": "Audit event ID",
  "audit.node": "Node",
  "audit.recordTypes": "Record types",
};
export function DetailPanel({
  detail,
  search,
  searchField,
  source,
  onClose,
  onFilter,
  onJsonFilter,
  onParsingFilter,
  onNavigate,
  hasPrevious,
  hasNext,
  disabled,
}: {
  detail: EventDetail;
  search: string;
  searchField: SearchField;
  source: SourceSummary;
  onClose: () => void;
  onFilter: (filter: FieldFilter) => void;
  onJsonFilter: (filter: JsonFilter) => void;
  onParsingFilter: (status: ParseStatus) => void;
  onNavigate: (direction: number) => void;
  hasPrevious: boolean;
  hasNext: boolean;
  disabled: boolean;
}) {
  const isEvtx = detail.parser === "evtx";
  const isAudit = detail.parser === "auditd";
  const evidence = detail.decodedXml ?? detail.raw;
  const pattern = useMemo(() => literalSearch(search), [search]);
  const rawPattern =
    searchField === "all" || searchField === "raw" ? pattern : null;
  const [selection, setSelection] = useState<{
    eventId: number;
    tab: Tab;
  } | null>(null);
  const tab =
    selection && (!search || selection.eventId === detail.id)
      ? selection.tab
      : matchesSearch(evidence, rawPattern) || (isAudit && !search)
        ? "Raw Log"
        : "Details";
  const setTab = (next: Tab) => setSelection({ eventId: detail.id, tab: next });
  const content = useRef<HTMLDivElement>(null);
  const [message, setMessage] = useState("");
  const recordId = String(
    detail.jsonFields?.["evtx.recordId"] ?? "Unavailable",
  );
  const auditId = detail.jsonFields?.["audit.id"];
  const attributes = isEvtx
    ? Object.keys(windowsAttributeLabels).map((key): [string, unknown] => [
        key,
        detail.jsonFields?.[key] ?? null,
      ])
    : Object.entries(detail.jsonFields ?? {});
  useEffect(() => {
    setMessage("");
  }, [detail.id]);
  useLayoutEffect(() => {
    const pane = content.current;
    if (!pane || tab !== "Raw Log" || !rawPattern) return;
    const first = pane.querySelector("mark.search-match");
    if (!first) return;
    const bounds = first.getBoundingClientRect();
    const viewport = pane.getBoundingClientRect();
    if (bounds.top < viewport.top || bounds.bottom > viewport.bottom) {
      pane.scrollTop += bounds.top - viewport.top - 10;
    }
  }, [detail, rawPattern, tab]);
  const fields: {
    key: SearchField;
    label: string;
    value: string | number | null;
  }[] = [
    {
      key: "timestamp",
      label:
        isEvtx || isAudit ? "Event timestamp" : "Timestamp / source offset",
      value: detail.timestamp,
    },
    { key: "sourceIp", label: "Client IP / host", value: detail.sourceIp },
    { key: "method", label: "HTTP method", value: detail.method },
    { key: "path", label: "Path / URL", value: detail.path },
    { key: "status", label: "HTTP status", value: detail.status },
    {
      key: "responseBytes",
      label: "Response bytes",
      value: detail.responseBytes,
    },
    { key: "protocol", label: "Protocol", value: detail.protocol },
    { key: "referrer", label: "Referer", value: detail.referrer },
    { key: "userAgent", label: "User-Agent", value: detail.userAgent },
  ];
  const visibleFields =
    isEvtx || isAudit
      ? fields.filter((field) => field.key === "timestamp")
      : fields;
  const available = visibleFields.filter((f) => f.value !== null);
  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setMessage("Copied to clipboard.");
    } catch {
      setMessage(
        "Clipboard unavailable. Select the text and copy it manually.",
      );
    }
  }
  const raw = (
    <div className="raw-viewer">
      <div className="raw-heading">
        <strong>
          <FileText size={14} />
          {isEvtx
            ? "Decoded event XML"
            : isAudit
              ? "Original audit lines"
              : "Original log event"}
        </strong>
        <button className="text-button" onClick={() => void copy(evidence)}>
          <Copy size={13} />
          {isEvtx ? "Copy XML" : "Copy raw log"}
        </button>
      </div>
      {detail.rawLines ? (
        <>
          <p className="raw-source" title={source.provenance}>
            {source.provenance}
          </p>
          <ol
            className="raw-lines"
            role="list"
            aria-label="Original Linux Audit lines"
            tabIndex={0}
          >
            {detail.rawLines.map((line) => (
              <li key={line.lineNumber}>
                <span className="mono">
                  Line {line.lineNumber} · byte offset {line.byteOffset}
                </span>
                <pre className="raw-event">
                  <SearchHighlight
                    text={line.text || " "}
                    pattern={rawPattern}
                  />
                </pre>
              </li>
            ))}
          </ol>
        </>
      ) : (
        <pre className="raw-event" tabIndex={0}>
          <SearchHighlight text={evidence} pattern={rawPattern} />
        </pre>
      )}
      {!isEvtx && !isAudit && detail.raw === "" && (
        <p className="muted">Empty source line.</p>
      )}
      {detail.rawHex && (
        <>
          <h3>Original bytes / hexadecimal</h3>
          <pre className="raw-event hex" tabIndex={0}>
            {detail.rawHex}
          </pre>
        </>
      )}
    </div>
  );
  return (
    <aside
      className="detail-panel"
      id="event-inspector"
      aria-label="Event details"
      aria-busy={disabled}
    >
      <div className="detail-heading">
        <div className="detail-identity">
          <h2>
            {isEvtx
              ? `EVTX record ${recordId}`
              : isAudit && auditId
                ? `Audit event ${auditId}`
                : detail.endLineNumber &&
                    detail.endLineNumber > detail.lineNumber
                  ? `Lines ${detail.lineNumber}–${detail.endLineNumber}`
                  : `Line ${detail.lineNumber}`}
          </h2>
          <span className="detail-source" title={source.name}>
            {source.name}
          </span>
        </div>
        <div className="detail-meta">
          <ParsingStatusBadge status={detail.parseStatus} />
          <span className="parser-tag">
            {detail.parser.replaceAll("_", " ")}
          </span>
          {isAudit && detail.rawLines && (
            <span>
              {detail.rawLines.length} source{" "}
              {detail.rawLines.length === 1 ? "line" : "lines"}
            </span>
          )}
          {!isEvtx && !isAudit && (
            <span className="mono">Offset {detail.byteOffset} B</span>
          )}
        </div>
        <div className="detail-navigation">
          <button
            className="icon-button"
            aria-label="Previous event"
            disabled={!hasPrevious || disabled}
            onClick={() => onNavigate(-1)}
          >
            <ChevronLeft size={16} />
          </button>
          <button
            className="icon-button"
            aria-label="Next event"
            disabled={!hasNext || disabled}
            onClick={() => onNavigate(1)}
          >
            <ChevronRight size={16} />
          </button>
          <button
            className="icon-button"
            aria-label="Close event details"
            onClick={onClose}
          >
            <X size={18} />
          </button>
        </div>
      </div>
      <div
        className="inspector-tabs"
        role="tablist"
        aria-label="Inspector views"
      >
        {(["Details", "Raw Log", "Parse Diagnostics"] as Tab[]).map((label) => (
          <button
            key={label}
            role="tab"
            id={`tab-${label.replaceAll(" ", "-")}`}
            aria-controls="inspector-content"
            aria-selected={tab === label}
            tabIndex={tab === label ? 0 : -1}
            onClick={() => setTab(label)}
            onKeyDown={(e) => {
              if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
              e.preventDefault();
              const tabs: Tab[] = ["Details", "Raw Log", "Parse Diagnostics"];
              const next =
                tabs[
                  (tabs.indexOf(tab) + (e.key === "ArrowRight" ? 1 : 2)) % 3
                ];
              setTab(next);
              document
                .getElementById(`tab-${next.replaceAll(" ", "-")}`)
                ?.focus();
            }}
          >
            {isEvtx && label === "Raw Log" ? "Event XML" : label}
          </button>
        ))}
      </div>
      <div
        className="inspector-content"
        ref={content}
        id="inspector-content"
        role="tabpanel"
        aria-labelledby={`tab-${tab.replaceAll(" ", "-")}`}
      >
        {detail.parseError && tab !== "Raw Log" && (
          <div className="detail-warning">
            <AlertTriangle size={16} />
            <div>
              <strong>Parsing warning</strong>
              <p>{detail.parseError}</p>
            </div>
          </div>
        )}
        {tab === "Details" && (
          <>
            <h3>
              Extracted fields <span>{available.length}</span>
            </h3>
            <dl className="field-list">
              {visibleFields.map((field) => {
                const fieldPattern =
                  searchField === field.key ||
                  (searchField === "all" && field.key === "timestamp")
                    ? pattern
                    : null;
                const text =
                  field.key === "timestamp" &&
                  !(
                    fieldPattern &&
                    field.value !== null &&
                    matchesSearch(field.value, fieldPattern)
                  )
                    ? displayTimestamp(field.value as string | null)
                    : (field.value ?? "—");
                return (
                  <div key={field.key}>
                    <dt>{field.label}</dt>
                    <dd>
                      <span>
                        <SearchHighlight text={text} pattern={fieldPattern} />
                      </span>
                      {field.value !== null && (
                        <div className="field-actions">
                          <button
                            className="icon-button"
                            aria-label={`Copy ${field.label}`}
                            onClick={() => void copy(String(field.value))}
                          >
                            <Copy size={12} />
                          </button>
                          <button
                            className="icon-button"
                            aria-label={`Filter by ${field.label}`}
                            disabled={
                              disabled || String(field.value).length > 4096
                            }
                            title="Match this complete field value"
                            onClick={() =>
                              onFilter({
                                field: field.key,
                                value: String(field.value),
                              })
                            }
                          >
                            <Filter size={12} />
                          </button>
                        </div>
                      )}
                    </dd>
                  </div>
                );
              })}
            </dl>
            {attributes.length > 0 && (
              <>
                <h3>
                  {isEvtx
                    ? "Windows event fields"
                    : isAudit
                      ? "Linux Audit fields"
                      : "Reader attributes / JSON fields"}
                </h3>
                <dl className="field-list">
                  {attributes.map(([key, value]) => {
                    const label = isEvtx
                      ? (windowsAttributeLabels[key] ?? key)
                      : ((isAudit ? auditAttributeLabels[key] : undefined) ??
                        key);
                    const scalar =
                      typeof value === "string" ||
                      typeof value === "number" ||
                      typeof value === "boolean";
                    const text =
                      isEvtx && value === null
                        ? "—"
                        : typeof value === "string"
                          ? value
                          : JSON.stringify(value);
                    return (
                      <div key={key}>
                        <dt>{label}</dt>
                        <dd>
                          <span>
                            <SearchHighlight
                              text={text ?? ""}
                              pattern={
                                scalar &&
                                (searchField === "all" ||
                                  (searchField === "evtxProvider" &&
                                    key === "evtx.provider") ||
                                  (searchField === "evtxEventId" &&
                                    key === "evtx.eventId"))
                                  ? pattern
                                  : null
                              }
                            />
                          </span>
                          {scalar && (
                            <div className="field-actions">
                              <button
                                className="icon-button"
                                aria-label={`Copy attribute ${label}`}
                                onClick={() => void copy(text)}
                              >
                                <Copy size={12} />
                              </button>
                              <button
                                className="icon-button"
                                aria-label={`Filter by attribute ${label}`}
                                disabled={
                                  disabled ||
                                  key.length > 4096 ||
                                  text.length > 4096
                                }
                                onClick={() =>
                                  onJsonFilter({ key, value: text })
                                }
                              >
                                <Filter size={12} />
                              </button>
                            </div>
                          )}
                        </dd>
                      </div>
                    );
                  })}
                </dl>
              </>
            )}
            {raw}
          </>
        )}
        {tab === "Raw Log" && raw}
        {tab === "Parse Diagnostics" && (
          <>
            <h3>Parser result</h3>
            <dl className="field-list">
              <div>
                <dt>Selected parser</dt>
                <dd>{source.parserMode.replaceAll("_", " ")}</dd>
              </div>
              <div>
                <dt>Parser identified</dt>
                <dd>{detail.parser}</dd>
              </div>
              <div>
                <dt>Extracted fields</dt>
                <dd>
                  {available.map((f) => f.label).join(", ") ||
                    "No structured fields extracted"}
                </dd>
              </div>
              <div>
                <dt>Diagnostics</dt>
                <dd>
                  {detail.parseError ??
                    "No validation warning reported by the engine."}
                </dd>
              </div>
            </dl>
            <p className="detail-note">
              {isEvtx
                ? "Events without a usable Windows timestamp remain searchable."
                : isAudit
                  ? "Records are grouped by their audit event ID and node within this file."
                  : "Missing optional fields do not indicate a parsing failure. Parsing quality and HTTP response codes are independent."}
            </p>
            <button
              className="secondary-button"
              disabled={disabled}
              onClick={() => onParsingFilter(detail.parseStatus)}
            >
              <Filter size={14} />
              Find same parsing status
            </button>
            {raw}
          </>
        )}
        <div className="event-provenance">
          <h3>Provenance</h3>
          <span>
            Source #{source.id} · {source.name}
          </span>
          <span>{source.provenance}</span>
          <small className="mono">
            SHA-256{source.compression ? " (decoded)" : ""}: {source.sha256}
          </small>
          {source.compression && (
            <>
              <small>Gzip · offsets address decoded bytes</small>
              <small className="mono">
                Compressed SHA-256: {source.compression.compressedSha256}
              </small>
            </>
          )}
          {isEvtx ? (
            <>
              <span>EVTX record ID {recordId}</span>
              <small>
                This case retains the decoded XML. Use the source file to
                examine the binary evidence.
              </small>
            </>
          ) : isAudit ? (
            <small>
              Each original line above has a one-based line number and a
              zero-based byte offset.
            </small>
          ) : (
            <>
              <span>
                Source{" "}
                {detail.endLineNumber &&
                detail.endLineNumber > detail.lineNumber
                  ? `lines ${detail.lineNumber}–${detail.endLineNumber}`
                  : `line ${detail.lineNumber}`}{" "}
                · byte offset {detail.byteOffset}
              </span>
              <small>
                Raw bytes are retained in the local session. Display text
                excludes the final line terminator; internal line breaks are
                retained. Invalid UTF-8 uses replacement characters.
              </small>
            </>
          )}
        </div>
      </div>
      {message && (
        <div className="copy-message" role="status">
          {message}
        </div>
      )}
    </aside>
  );
}
