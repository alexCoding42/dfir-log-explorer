import { useState, type ReactNode } from "react";
import { version } from "../package.json";
import {
  Activity,
  ArrowRight,
  Braces,
  Check,
  CircleHelp,
  FileText,
  Monitor,
  ShieldCheck,
} from "lucide-react";
import { formatBytes, formatNumber } from "./format";
import { parsers } from "./workspace";
import type { ParserMode, SourceSummary } from "./types";
function EvidenceItem({
  source,
  onExplore,
}: {
  source: SourceSummary | null;
  onExplore: () => void;
}) {
  const isEvtx = source?.parserMode === "evtx";
  return (
    <section className="secondary-view">
      <h2>Active evidence</h2>
      {source ? (
        <>
          <div className="evidence-card">
            <FileText size={24} />
            <div>
              <h3>{source.name}</h3>
              <p>{source.provenance}</p>
            </div>
            <span className="ready-badge">
              <Check size={13} />
              Imported
            </span>
          </div>
          <dl className="evidence-fields">
            <div>
              <dt>Size</dt>
              <dd>
                {formatBytes(source.totalBytes)} (
                {formatNumber(source.totalBytes)} bytes)
              </dd>
            </div>
            <div>
              <dt>{isEvtx ? "Events" : "Events / source lines"}</dt>
              <dd>
                {formatNumber(source.totalEvents)}
                {!isEvtx &&
                  ` / ${formatNumber(source.totalLines || source.totalEvents)}`}
              </dd>
            </div>
            <div>
              <dt>Parser selection</dt>
              <dd>
                {source.profile
                  ? `${source.profile.definition.name} · revision ${source.profile.revision}`
                  : parsers.find((p) => p.mode === source.parserMode)?.name}
              </dd>
            </div>
            {source.profile && (
              <div>
                <dt>Profile definition and SHA-256</dt>
                <dd>
                  <pre>{source.profile.definition.pattern}</pre>
                  <code className="hash-value">{source.profile.sha256}</code>
                </dd>
              </div>
            )}
            <div>
              <dt>Parsing result</dt>
              <dd>
                {source.parsedEvents} Parsed · {source.partialEvents} Partial ·{" "}
                {source.unparsedEvents} Unparsed · {source.warningEvents}{" "}
                warnings
              </dd>
            </div>
            <div>
              <dt>Import duration</dt>
              <dd>{(source.elapsedMs / 1000).toFixed(2)} seconds</dd>
            </div>
            <div>
              <dt>
                {source.compression ? "Decoded log SHA-256" : "Source SHA-256"}
              </dt>
              <dd className="mono hash-value">{source.sha256}</dd>
            </div>
          </dl>
          <button className="primary-button" onClick={onExplore}>
            <Activity size={15} />
            Explore events
          </button>
        </>
      ) : (
        <p>No source imported. Choose a log file to begin.</p>
      )}
      <div className="view-note">
        <ShieldCheck size={18} />
        <div>
          <strong>Evidence retained in the case</strong>
          <p>
            Source files are opened read-only. Import failures and cancellation
            preserve previously imported evidence.
          </p>
          <p>
            {isEvtx
              ? "The case stores decoded event XML and EVTX record IDs. Keep the original .evtx file to verify the binary evidence."
              : source?.compression
                ? "The case stores decoded log bytes. Line numbers and byte offsets refer to the decompressed log."
                : "The case stores original log bytes with source line numbers and byte offsets."}
          </p>
          <p>Saved cases reopen with the evidence stored during import.</p>
        </div>
      </div>
    </section>
  );
}
export function EvidenceView({
  sources,
  onExplore,
}: {
  sources: SourceSummary[];
  onExplore: () => void;
}) {
  return (
    <div>
      {sources.length === 0 ? (
        <section className="secondary-view">
          <h2>Active evidence</h2>
          <p>No sources imported.</p>
        </section>
      ) : (
        sources.map((source) => (
          <EvidenceItem key={source.id} source={source} onExplore={onExplore} />
        ))
      )}
    </div>
  );
}
export function ParsersView({
  mode,
  disabled,
  onSelect,
}: {
  mode: ParserMode;
  disabled: boolean;
  onSelect: (mode: ParserMode) => void;
}) {
  return (
    <section className="secondary-view">
      <h2>Preconfigured parsers</h2>
      <p className="muted">
        Choose a reader for your next import. The active source retains its
        original parser selection.
      </p>
      <div className="parser-cards">
        {parsers.map((parser) => (
          <article
            className={
              mode === parser.mode ? "parser-card selected" : "parser-card"
            }
            key={parser.mode}
          >
            <Braces size={22} />
            <h3>{parser.name}</h3>
            <p>{parser.description}</p>
            <small>{parser.formats}</small>
            <button
              className="secondary-button"
              disabled={disabled}
              onClick={() => {
                onSelect(parser.mode);
              }}
            >
              {mode === parser.mode ? "Use selected parser" : "Select parser"}
              <ArrowRight size={14} />
            </button>
          </article>
        ))}
      </div>
      <div className="view-note">
        <CircleHelp size={18} />
        <p>
          Import supported text logs as plain files or gzip. Import Windows
          Event Log exports as standalone .evtx files. ModSecurity 2.x groups
          native A–Z audit transactions, and the Linux Audit reader groups
          records by audit event ID.
        </p>
      </div>
    </section>
  );
}
export function SettingsView({
  themeControl,
  collapsed,
  onToggle,
  onHelp,
}: {
  themeControl: ReactNode;
  collapsed: boolean;
  onToggle: () => void;
  onHelp: () => void;
}) {
  const [copyMessage, setCopyMessage] = useState("");
  async function copyVersion() {
    try {
      await navigator.clipboard.writeText(`DFIR Log Explorer ${version}`);
      setCopyMessage("Version copied to clipboard.");
    } catch {
      setCopyMessage(
        "Clipboard unavailable. Select the version and copy it manually.",
      );
    }
  }
  return (
    <section className="secondary-view">
      <section aria-labelledby="about-heading">
        <h2 id="about-heading">About</h2>
        <div className="setting-row">
          <div>
            <strong>DFIR Log Explorer</strong>
            <p>
              Version <span>{version}</span>
            </p>
          </div>
          <button
            className="secondary-button"
            onClick={() => void copyVersion()}
          >
            Copy version
          </button>
        </div>
        <p role="status">{copyMessage}</p>
      </section>
      <h2>Appearance</h2>
      <div className="setting-row">
        <div>
          <strong>Theme</strong>
          <p>Light by default. System follows your device preference.</p>
        </div>
        {themeControl}
      </div>
      <div className="setting-row">
        <div>
          <strong>Compact navigation</strong>
          <p>Give the events table more room.</p>
        </div>
        <button
          className="secondary-button"
          aria-pressed={collapsed}
          onClick={onToggle}
        >
          {collapsed ? "Expand sidebar" : "Collapse sidebar"}
        </button>
      </div>
      <div className="view-note">
        <Monitor size={18} />
        <p>
          Theme, sidebar width and visible columns are saved on this device. Log
          searches and source content are never saved in browser preferences.
        </p>
      </div>
      <h2>Session</h2>
      <p>
        Local cases with multiple sources · save and reopen your analysis · no
        telemetry or cloud backend.
      </p>
      <button className="secondary-button" onClick={onHelp}>
        <CircleHelp size={15} />
        Help & keyboard shortcuts
      </button>
    </section>
  );
}
