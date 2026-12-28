export type ParserMode =
  | "auto"
  | "apache"
  | "nginx"
  | "json_lines"
  | "syslog"
  | "iptables"
  | "haproxy"
  | "modsecurity"
  | "evtx"
  | "auditd"
  | "text"
  | "custom";
export type ParseStatus = "parsed" | "partial" | "unparsed";
export type SearchField =
  | "all"
  | "raw"
  | "timestamp"
  | "sourceIp"
  | "method"
  | "path"
  | "status"
  | "responseBytes"
  | "protocol"
  | "referrer"
  | "userAgent"
  | "parser"
  | "evtxProvider"
  | "evtxEventId";
export type SortField =
  | "sourceId"
  | "lineNumber"
  | "timestamp"
  | "sourceIp"
  | "method"
  | "path"
  | "status"
  | "responseBytes"
  | "referrer"
  | "userAgent"
  | "parseStatus"
  | "preview";
export interface FieldFilter {
  field: SearchField;
  value: string;
}
export interface ImportProgress {
  bytesRead: number;
  totalBytes: number;
  linesRead: number;
  recordsRead?: number;
  elapsedMs: number;
}
export interface SourceSummary {
  id: number;
  name: string;
  provenance: string;
  parserMode: ParserMode;
  profile?: ProfileRevision;
  compression?: {
    format: string;
    compressedBytes: number;
    compressedSha256: string;
  };
  totalBytes: number;
  totalEvents: number;
  totalLines?: number;
  parsedEvents: number;
  partialEvents: number;
  unparsedEvents: number;
  textEvents: number;
  warningEvents: number;
  sha256: string;
  elapsedMs: number;
}
export interface EventRow {
  sourceId: number;
  id: number;
  lineNumber: number;
  byteOffset: number;
  preview: string;
  parser: string;
  parseStatus: ParseStatus;
  timestamp: string | null;
  timestampMs: number | null;
  sourceIp: string | null;
  method: string | null;
  path: string | null;
  protocol: string | null;
  status: number | null;
  responseBytes: number | string | null;
  referrer: string | null;
  userAgent: string | null;
  parseError: string | null;
  jsonFields?: Record<string, unknown>;
}
export interface EventDetail extends EventRow {
  endLineNumber?: number;
  raw: string;
  rawHex: string | null;
  decodedXml?: string;
  rawLines?: { lineNumber: number; byteOffset: number; text: string }[];
}
export interface JsonFilter {
  key: string;
  value: string;
}
export interface CaseSummary {
  name: string;
  path: string | null;
  sources: SourceSummary[];
}
export interface Query {
  sourceId?: number | null;
  parser?: ParserMode | null;
  hasTimestamp?: boolean | null;
  jsonFilter?: JsonFilter | null;
  search: string;
  onlyWarnings: boolean;
  offset: number;
  limit: number;
  searchField?: SearchField;
  parseStatus?: ParseStatus | null;
  fieldFilter?: FieldFilter | null;
  fieldFilters?: FieldFilter[];
  timeFrom?: number | null;
  timeTo?: number | null;
  sortBy?: SortField;
  descending?: boolean;
}
export interface SavedSearch {
  id: number;
  name: string;
  version: number;
  query: Query;
}
export interface GroupCount {
  value: string;
  count: number;
  filterValue: string | null;
}
export interface TimeBucket {
  startMs: number;
  endMs: number;
  parsed: number;
  partial: number;
  unparsed: number;
  responses: number[];
}
export interface Statistics {
  total: number;
  parsed: number;
  partial: number;
  unparsed: number;
  warnings: number;
  missingTimestamp: number;
  totalRequests: number;
  uniqueIps: number;
  responses: number[];
  timeline: TimeBucket[];
  missingIp: number;
  missingPath: number;
  topIps: GroupCount[];
  topPaths: GroupCount[];
  sourceCounts: GroupCount[];
  readerCounts: GroupCount[];
}
export interface QueryPage {
  rows: EventRow[];
  total: number;
  offset: number;
  limit: number;
  elapsedMs: number;
  statistics: Statistics;
}
export interface Bridge {
  isDesktop: boolean;
  pendingImport?(): Promise<PendingImport | null>;
  discardPendingImport?(): Promise<void>;
  importResumable?(
    mode: ParserMode,
    progress: (value: ImportProgress) => void,
    profile?: ProfileSelection | null,
  ): Promise<SourceSummary>;
  exportResults?(
    query: Query,
    format: "csv" | "jsonLines",
    includeRaw: boolean,
    progress: (count: number) => void,
  ): Promise<number | null>;
  parsingProfiles(): Promise<ProfileRevision[]>;
  putParsingProfile(
    previous: ProfileSelection | null,
    definition: ProfileDefinition,
  ): Promise<ProfileRevision>;
  previewProfile(
    definition: ProfileDefinition,
    text: string,
  ): Promise<ProfilePreviewRow[]>;
  caseSummary(): Promise<CaseSummary>;
  savedSearches(): Promise<SavedSearch[]>;
  putSavedSearch(
    id: number | null,
    name: string,
    query: Query,
  ): Promise<SavedSearch>;
  deleteSavedSearch(id: number): Promise<void>;
  savedSearchQuery(id: number): Promise<Query>;
  saveCase(): Promise<CaseSummary | null>;
  openCase(): Promise<CaseSummary | null>;
  closeCase(): Promise<CaseSummary>;
  pickFile(): Promise<string | null>;
  importFile(
    mode: ParserMode,
    progress: (value: ImportProgress) => void,
    profile?: ProfileSelection | null,
  ): Promise<SourceSummary>;
  cancelImport(): Promise<void>;
  query(query: Query): Promise<QueryPage>;
  detail(id: number): Promise<EventDetail>;
}

export interface ProfileDefinition {
  version: number;
  name: string;
  pattern: string;
}
export interface ProfileSelection {
  id: number;
  revision: number;
}
export interface ProfileRevision extends ProfileSelection {
  definition: ProfileDefinition;
  sha256: string;
}
export interface ProfilePreviewRow {
  lineNumber: number;
  byteOffset: number;
  raw: string;
  fields: {
    parser: string;
    parseStatus: ParseStatus;
    timestamp: string | null;
    timestampMs: number | null;
    parseError: string | null;
    jsonFields?: Record<string, unknown>;
  };
}

export interface PendingImport {
  path: string;
  events: number;
  totalBytes: number;
  bytesRead: number;
  mode: ParserMode;
}
