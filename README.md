# DFIR Log Explorer

**Spend less time preparing logs. Spend more time investigating.**

DFIR Log Explorer is a local-first desktop workspace for digital forensics and incident response. Parse collected logs, filter events across sources and explore a timeline. Open any result to check the source and inspect the original text or decoded Windows event XML.

**Test build · v0.6.0** — The current [source](#project-status-and-roadmap) includes Windows EVTX, Linux Audit and search highlighting. Several builds share this version. Check the commit when downloading a package. There is no stable release.

![Two matching Apache requests with POST /login highlighted in the table and the original line in the lower inspector](docs/images/login-inspector.png)

_Searching for `POST /LOGIN` finds two HTTP 401 responses from the same client, two seconds apart. The inspector preserves the original casing._

[Get started](#getting-started) · [Supported formats](#supported-log-formats) · [Evidence handling](#forensic-integrity-by-design) · [Architecture](#software-architecture) · [Validation](#testing-and-validation) · [Documentation](#documentation)

## Why DFIR Log Explorer?

**Import → Parse → Explore → Investigate**

Following a client across servers can mean switching between shell commands, parsing scripts and spreadsheets. One invalid date can leave a request out of the timeline. In DFIR Log Explorer, filter for undated events and inspect the warning alongside the original line.

The workspace complements specialist parsers and centralized log platforms without requiring a separate analytics service. The analyst decides which events are related and what they mean.

### What you can do

- **Bring sources together.** Select a built-in reader or a saved profile, monitor progress and cancel if needed. Each successful import adds a distinct source, even for a repeated file.
- **Narrow the results.** Search raw text and fields by case-insensitive literal substring. Combine source, reader, exact field, scalar attribute, parsing, warning and UTC filters. Sort across all matches.
- **Follow a lead.** Drill into top client IPs, paths, sources or readers. Zoom into a timeline interval, step back or open its events. Resize the inspector below the table to review fields, evidence and diagnostics. Press Escape to return to the selected row.
- **Resume an investigation.** Save a local `.dfir` case with its sources, named searches and parsing profiles. Reopen it without the original files. Saved searches restore filters and sorting, so new imports can change the results.

### Investigation examples

| Question                                         | Sources                                | Analyst workflow                                                                                                              |
| ------------------------------------------------ | -------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| What followed the 401 responses?                 | Apache, Nginx, HAProxy HTTP            | Filter by path, inspect client addresses and compare subsequent requests with dated proxy records.                            |
| Which destination ports appear for this address? | Netfilter / iptables LOG               | Filter by client IP and `firewall.DPT`. Read the raw prefix and flags before interpreting a firewall decision.                |
| What did the web application firewall record?    | ModSecurity 2.x and access logs        | Inspect the transaction, messages and response. Compare the request path and time with the access log manually.               |
| Which events are missing from the timeline?      | Syslog, JSON Lines or application logs | Select missing or invalid timestamps. Check the original date, reader attributes and diagnostics before assigning a sequence. |

## Getting started

### Download a desktop build

Test builds target **Ubuntu 24.04 x64** and **Windows 11 x64**. Look for a successful `main` run in [desktop builds](https://github.com/alexCoding42/dfir-log-explorer/actions/workflows/mvp-2.yml). Verify the commit, download the matching artifact and extract the ZIP. Artifacts expire after **14 days**. If no newer artifacts are available, [build from source](#build-from-source).

| Artifact                    | Installation                                                                                                                                                                            |
| --------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `dfir-log-explorer-linux`   | Install the `.deb` with your package manager. The archive also includes the executable. Linux uses WebKitGTK.                                                                           |
| `dfir-log-explorer-windows` | Run the **unsigned** NSIS setup executable as the current user. A fresh install defaults to `%LOCALAPPDATA%\Programs\DFIR Log Explorer`. Setup includes the offline WebView2 installer. |

Packaged builds require neither Node.js nor Rust. Check **Settings → About** for the installed version.

### Preview the empty interface

With Git and Node.js 24 LTS installed, run the following commands.

```sh
git clone https://github.com/alexCoding42/dfir-log-explorer.git
cd dfir-log-explorer
npm ci
npm run dev
```

Open `http://127.0.0.1:1420` to view the empty workspace. Neither the browser preview nor the desktop app ships sample logs. File imports, saved cases, custom parsing and exports require the desktop app.

### Build from source

Clone the repository and run `npm ci` as above. Stop the preview if running. Use [Rust 1.99.0](rust-toolchain.toml) and install the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

- **Ubuntu 24.04** — install the native build dependencies.

  ```sh
  sudo apt-get install --no-install-recommends build-essential pkg-config libwebkit2gtk-4.1-dev librsvg2-dev patchelf
  ```

- **Windows** — install Microsoft C++ Build Tools with **Desktop development with C++**, the Windows SDK and WebView2.

Launch the desktop app with `npm run desktop:dev`. To build an installer on its target platform, use the matching command below.

| Platform | Command                                                    | Bundle directory                                |
| -------- | ---------------------------------------------------------- | ----------------------------------------------- |
| Linux    | `npm run desktop:build`                                    | `target/release/bundle/`                        |
| Windows  | `npm run desktop:build -- --target x86_64-pc-windows-msvc` | `target/x86_64-pc-windows-msvc/release/bundle/` |

### First investigation

1. Save the synthetic [apache-mixed.log](tests/fixtures/apache-mixed.log) as a local text file. In the desktop app, leave **Auto detect** selected and choose **Import log file**.
2. Search for `POST /LOGIN`. Open the first of the two matches and check line 3 under **Raw Log**. The highlights follow the active search scope. Copying the log preserves the text.
3. Clear the search and select **Warnings**. Open line 12 to see why its date is missing. Clear the filter and open **Statistics** to review all 13 events.
4. Save the case from the **Case** menu. Later successful imports persist automatically. Use **Open case…** to resume the investigation.

### Resume an import or export findings

Open **Ingestion and export** in the desktop app.

- **Import with checkpoints…** requires a saved case. Use regular import for EVTX and Linux Audit. Every 10,000 complete events, the app saves a checkpoint. **Cancel import** pauses the work. Incomplete sources stay hidden from searches, statistics and exports.
- **Resume import…** requires the unchanged original file at its original path. The app verifies the file hashes and reuses the saved reader or profile revision. **Discard incomplete import** removes staged work and keeps completed sources.
- **Export filtered results…** writes every match across all pages in the selected order. Choose JSON Lines or CSV with structured JSON cells. Both include source provenance. Select **Include raw evidence** to add raw content. Choose a new destination because exports never overwrite existing files.

See the [ingestion and export guide](docs/delivery-5-acceptance.md) for recovery scenarios and export schemas.

### Inspect the sample

| [Check the invalid date on line 12](docs/images/apache-warning.png)                                       | [Review parsing quality and HTTP activity](docs/images/apache-statistics.png)                          |
| --------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| ![Partial Apache event with an invalid timestamp warning below the table](docs/images/apache-warning.png) | ![Statistics showing 11 parsed, one partial and one unparsed event](docs/images/apache-statistics.png) |

The three workspace screenshots use the current React interface in Chromium with the [desktop test adapter](tests/ui/support/mock-desktop.ts) and [synthetic Apache data](tests/fixtures/apache-mixed-ui.json).

## Supported log formats

**Auto detect** recognizes standalone Windows EVTX files, Linux Audit headers, Apache-compatible access records and JSON objects. Unknown text lines remain searchable as Unparsed. Apache and Nginx layouts overlap, so the match alone cannot identify the server.

| Reader               | Selection                      | Supported layout and limits                                                                                                                                                               |
| -------------------- | ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Apache access        | Auto or explicit               | Common and Combined. Custom `LogFormat` layouts and error logs are outside this reader.                                                                                                   |
| Nginx access         | Explicit for Nginx attribution | Standard Common/Combined access layouts only.                                                                                                                                             |
| Plain text           | Explicit                       | One record per line, without structured extraction.                                                                                                                                       |
| JSON Lines           | Auto or explicit               | One object per line. Known aliases populate common fields. Inspect nested values and filter exact top-level scalars. Blank, malformed and non-object lines are Unparsed in explicit mode. |
| Syslog               | Explicit                       | RFC 5424 version 1 or BSD `Mmm dd HH:mm:ss HOST TAG[PID]: MSG`, one message per line. No transport framing. BSD lacks year and zone.                                                      |
| Netfilter / iptables | Explicit                       | Bare or Syslog-wrapped LOG fields including IN, OUT, SRC, DST and PROTO. No inferred verdict.                                                                                             |
| HAProxy HTTP         | Explicit                       | Standard `option httplog`, optional captured headers and supported Syslog wrappers. Offset-free request times stay undated.                                                               |
| ModSecurity audit    | Explicit                       | Native 2.x serial transactions from A through matching Z. No JSON audit, concurrent directories or arbitrary multiline grouping.                                                          |
| Windows EVTX         | Auto or explicit               | Standalone Windows Event Log exports. Use regular import. The inspector shows the record ID, Windows event fields, decoded XML and source SHA-256.                                        |
| Linux Audit (auditd) | Auto or explicit               | Local `audit.log`, plain text or gzip. Groups related records and shows each original line and byte offset. Use regular import.                                                           |
| Local profile        | Explicit saved revision        | Full-line Rust regex with named captures. Single-line text only.                                                                                                                          |

**Parsed** means the reader accepted the record, including plain text without extracted fields. **Partial** keeps recoverable fields when validation or framing fails. **Unparsed** retains the original record when the reader cannot interpret it. Warnings count independently. Even a Parsed line can carry an encoding warning. Parsing status establishes neither reliability nor incident severity.

The JSON reader accepts explicit offsets or integer epoch milliseconds in `timestamp_ms`. It never guesses units for a numeric `timestamp`. See [access and JSON date rules](docs/mvp-1-formats.md), [security reader contracts](docs/mvp-2-formats.md) and [profile limits](docs/delivery-4-acceptance.md).

### Inspect a Windows event

Choose **Auto detect** or **Windows EVTX**, then import a local `.evtx` export. Open an event and use **Filter by attribute Provider** and **Filter by attribute Event ID** to match both fields. The inspector identifies the binary record by its EVTX record ID and source SHA-256. The **Event XML** tab shows the decoded representation. Keep the original file to verify the binary evidence.

Saved cases retain the decoded XML and source identity. The CSV and JSON Lines exports retain the event fields and record ID. Select **Include raw evidence** to add the decoded XML. This reader supports complete files, with no compressed or checkpointed EVTX import, deleted-record recovery or localized message rendering. An unreadable record, invalid file or cancellation rolls back the import. See the [Delivery 7 acceptance guide](docs/delivery-7-acceptance.md).

### Inspect a Linux Audit event

Choose **Auto detect** or **Linux Audit (auditd)** and import a local `audit.log`. Search for a value from any of its records and open the result. Records from the same file with the same node, full audit timestamp and serial form one event, even when interleaved. If a hit falls beyond the usual preview, the table shows context around it. **Raw Log** scrolls to the first highlighted match and shows the original line numbers and byte offsets. The source path and SHA-256 are available under **Provenance**. See the [Delivery 8 acceptance guide](docs/delivery-8-acceptance.md).

<details>
<summary>Preview a custom reader for an application log</summary>

In **Parsers**, paste the contents of [application.log](tests/fixtures/application.log) into the sample field and keep the starter pattern. **Preview profile** runs the desktop reader on up to 100 lines and 64 KiB. Expect two Parsed, one Partial and one Unparsed. Save a revision, then choose **Use revision 1 for next import**. Later edits create new revisions and leave previous imports unchanged.

See the [profile guide](docs/delivery-4-acceptance.md) for capture rules and revision history.

</details>

## Investigation workflow

```mermaid
flowchart TB
    subgraph Ingest["Import a collected file"]
        direction LR
        Choose["Choose a reader<br/>or Auto detect"] --> Open["Open read-only<br/>Assign source ID"]
        Open --> Read["Start transaction"]
    end
    subgraph Parse["Process each record with the selected reader or auto detection"]
        direction LR
        Match["Read record<br/>Update SHA-256"] --> Check["Parse and validate<br/>fields and timestamps"]
        Check --> Keep["Store evidence, fields<br/>and diagnostics"]
    end
    subgraph Case["Local case"]
        direction LR
        Commit["Check file stability<br/>Commit source and events"] --> Filter["Search, filter and sort<br/>Save or reopen case"]
        Filter --> Chart["Explore timeline<br/>and statistics"]
    end
    subgraph Review["Investigation"]
        direction LR
        Inspect["Inspect matching<br/>and undated events"] --> Trace["Check raw content<br/>and provenance"]
        Trace --> Decide["Analyst interprets<br/>the findings"]
    end
    Ingest --> Parse --> Case --> Review
```

Partial and Unparsed records stay in the case. Ordinary imports roll back on cancellation, oversized records or detected source changes. Checkpoint imports retain committed batches until completion or discard. Both modes preserve earlier sources. Only one import runs at a time. Queries and event details pause until it finishes.

## Forensic integrity by design

| Principle                   | Implementation                                                                                                                                              | Operational value                                                                                                    |
| --------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Identify the source         | Read-only access, distinct source IDs, paths and separate SHA-256 hashes for compressed and decoded bytes.                                                  | Distinguish duplicate imports and compare a file with its recorded fingerprint.                                      |
| Preserve the record         | Text readers retain bytes including terminators and decoded stream offsets. EVTX retains decoded XML and the binary record ID. Keep the original EVTX file. | Locate the source record even when displayed text differs from the bytes.                                            |
| Make uncertainty visible    | Validate fields independently and retain diagnostics. Keep source offsets and compare UTC instants using an inclusive start and exclusive end.              | Compare events across time zones. Review undated events separately because UTC ranges and the timeline exclude them. |
| Preserve the interpretation | Each custom import stores its immutable profile revision, full definition and digest.                                                                       | Recover the exact rule used even after someone edits the profile.                                                    |

Use stable collected files. Size and modification-time checks can miss changes. Read-only import does not perform forensic acquisition. Fingerprints alone cannot establish chain of custody or make a case tamper-proof.

## Software architecture

These layers describe responsibilities within the local desktop app. The browser preview starts empty. Playwright supplies synthetic data through a test adapter.

```mermaid
flowchart TB
    subgraph UI["React and TypeScript"]
        direction TB
        Explore["Table and inspector"]
        Chart["Timeline and statistics"]
        Manage["Cases and profiles"]
    end
    subgraph Desktop["Tauri 2"]
        direction TB
        IPC["Commands and progress"]
        Dialog["Native file dialogs"]
    end
    subgraph Core["Rust · dfir-log-core"]
        direction TB
        Import["Import and hashing"]
        Parse["Parsing and validation"]
        Query["Queries and cases"]
    end
    subgraph Storage["Embedded DuckDB · temporary or saved case"]
        direction TB
        Data[("Sources, text bytes and EVTX XML")]
        Events[("Events and attributes")]
        Rules[("Searches and profile revisions")]
    end
    UI <-->|Requests and results| Desktop
    Desktop <-->|Paths, queries and results| Core
    Logs["Collected files<br/>or synthetic fixtures"] -->|Read-only| Core
    Core <-->|Transactions and queries| Storage
    Core -->|Filtered results| Export["CSV or JSON Lines"]
```

### Engineering decisions and technology stack

- **Desktop boundary.** Tauri hosts the React interface in the system webview. Rust retains the paths selected through native dialogs. The core can run tests without a GUI, while each platform still needs interactive checks.
- **Parsing.** Rust `regex`, Chrono and Serde JSON support explicit validation. Local profiles share the import parser with preview. Their bounded syntax excludes scripts and arbitrary multiline rules.
- **Storage.** DuckDB handles transactions, sorting and aggregates in-process. Keeping both raw bytes and decoded text costs disk space. Schema 1 uses optional, versioned search and profile storage. Unknown versions have no automatic migration. Use v0.6.0 or later for gzip provenance and cases with pending imports.
- **Result size.** TanStack Table and TanStack Virtual render only a subset of each page, which holds up to 500 events. Raw previews are bounded and can shift to show a match. Select a row for full details. Breakdowns cover all matches, while parsing totals describe the selected source scope.
- **Query cost.** Unfiltered source-order pages use event ID boundaries. A four-page cache speeds up repeated queries. Uncached literal search scans data without a full-text index. Deep filtered pages and uncached groupings can be slow. The **512 MB** DuckDB buffer budget covers only part of process memory. See the [measurement protocol](docs/performance.md).

## AI-assisted engineering and human ownership

The project uses AI during development. The application runs local readers and queries without an AI model. Analysts interpret the evidence.

For local profiles, the owner chose the `date | level | message` layout, named captures and per-case storage. [PR #27](https://github.com/alexCoding42/dfir-log-explorer/pull/27) documents how Codex implemented the Rust reader, profile editor, persistence, fixtures and tests. The [validation record](docs/delivery-4-validation.md) separates executed checks from manual scenarios. The owner accepted that scope and authorized [integration](https://github.com/alexCoding42/dfir-log-explorer/commit/fc072bcb92e9d8d793279d017c1d51cde2ee9c41). Each subsequent delivery needs separate authorization.

## Testing and validation

[Rust tests](crates/log-core/tests) cover malformed records, timestamps, byte retention, provenance, rollback, case compatibility and profile revisions. Vitest covers UI logic. [Playwright](tests/ui) exercises the empty preview and simulated desktop workflows, including [interleaved Audit records](tests/ui/auditd.spec.ts). Native Linux scenarios also exercise Tauri commands, file dialogs and case reopening.

The [Delivery 5 validation record](docs/delivery-5-validation.md) covers crash recovery, gzip integrity, export correctness and synthetic engine measurements at 100,000 and 1,000,000 events. Repeated page queries benefited from caching. Some uncached timings regressed. See [PR #28](https://github.com/alexCoding42/dfir-log-explorer/pull/28) for platform checks. See the [stabilization guide](docs/delivery-6.md) for subsequent native checks and their limits.

<details>
<summary>Development checks and synthetic fixture generation</summary>

After `npm ci`, run from the repository root.

```sh
npm run build
cargo fmt --all --check
cargo test -p dfir-log-core --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
npm test
npx playwright install chromium
npm run test:e2e
npm run format:check
```

Core tests run without desktop libraries. Workspace tests and Clippy require desktop prerequisites. On Windows add `--target x86_64-pc-windows-msvc` to Cargo test and Clippy commands before any `--` separator.

To regenerate the test-only UI fixture from the Rust engine, run the following command and review the resulting diff.

```sh
cargo run -p dfir-log-core --example export_test_fixture --locked > tests/fixtures/apache-mixed-ui.json
```

</details>

## Privacy and limitations

- **Protect local evidence.** Temporary storage, saved cases and exports are unencrypted by the app. Cases can contain raw logs, paths, search terms and profile definitions. Close the case before backup because DuckDB may use an adjacent write-ahead log. Saving requires a new file. Individual sources cannot be removed.
- **Manage temporary files.** Save a populated temporary case before switching. Normal exit cleans up temporary storage, but crashes can leave files behind. There is no secure erasure.
- **Check input limits.** Use regular UTF-8 text files, plain or gzip. The app detects gzip automatically and decodes up to **10 GiB** per compressed source into temporary storage. Use uncompressed standalone EVTX files with the Windows reader. ZIP and UTF-16 are unsupported. Each physical line and each grouped transaction must fit within **1 MiB including terminators**.
- **Check the host environment.** The app requires no account or cloud backend and has no telemetry, remote parser downloads or automatic updater. DuckDB external access and automatic extension downloads are disabled. OS services, antivirus and webview maintenance remain outside the app's control. Zero network egress has not been established.

## Project status and roadmap

The following changes are integrated into `main`. Integration and human acceptance are tracked separately.

| Scope            | Implementation                                                                                                                                                                                                                               | Verification                                                                                          |
| ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| Deliveries 5–6   | [Resumable ingestion, gzip and exports](https://github.com/alexCoding42/dfir-log-explorer/pull/28) · [Stabilization](https://github.com/alexCoding42/dfir-log-explorer/pull/34)                                                              | [Interactive Windows checks](https://github.com/alexCoding42/dfir-log-explorer/issues/32) remain open |
| Delivery 7       | [Windows EVTX](https://github.com/alexCoding42/dfir-log-explorer/pull/36) · [Sidebar fix](https://github.com/alexCoding42/dfir-log-explorer/pull/38) · [Lower inspector and icon](https://github.com/alexCoding42/dfir-log-explorer/pull/41) | [EVTX guide](docs/delivery-7-acceptance.md)                                                           |
| Delivery 8       | [Linux Audit and empty workspace](https://github.com/alexCoding42/dfir-log-explorer/pull/44)                                                                                                                                                 | [Audit guide](docs/delivery-8-acceptance.md)                                                          |
| Delivery 9       | [Search highlighting](https://github.com/alexCoding42/dfir-log-explorer/pull/46)                                                                                                                                                             | [Search story](https://github.com/alexCoding42/dfir-log-explorer/issues/45)                           |
| Subsequent fixes | [Case journals and JSON Lines](https://github.com/alexCoding42/dfir-log-explorer/pull/47) · [Queries, exports and evidence handling](https://github.com/alexCoding42/dfir-log-explorer/pull/48)                                              | [Validation](#testing-and-validation)                                                                 |

[Binary reader discovery](https://github.com/alexCoding42/dfir-log-explorer/issues/21) led to EVTX. [Event correlation](https://github.com/alexCoding42/dfir-log-explorer/issues/22) and [annotations](https://github.com/alexCoding42/dfir-log-explorer/issues/23) remain exploratory.

The [roadmap](docs/roadmap.md) defines scope and acceptance gates. Its review notes are historical snapshots. Follow [issues](https://github.com/alexCoding42/dfir-log-explorer/issues), [milestones](https://github.com/alexCoding42/dfir-log-explorer/milestones), [pull requests](https://github.com/alexCoding42/dfir-log-explorer/pulls) and [Project 4](https://github.com/users/alexCoding42/projects/4) (access required) for decisions and status. Each delivery requires human acceptance and explicit merge approval.

## Documentation

| Area                 | References                                                                                                                                                                                                                                                                                         |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Design and operation | [Architecture](docs/architecture.md) · [Privacy](docs/privacy.md) · [Performance](docs/performance.md) · [Packaging and installation (historical filenames)](docs/ci/README.md) · [CI checks](.github/workflows/mvp-2.yml)                                                                         |
| Interface history    | [UX audit](docs/ui-ux-audit.md) · [Redesign](docs/ui-ux-redesign.md) · [Compact workspace](docs/minimal-workspace.md) · [Statistics](docs/statistics-design.md)                                                                                                                                    |
| Acceptance guides    | [Foundation](docs/mvp-0-acceptance.md) · [Cases](docs/mvp-1-acceptance.md) · [Security readers](docs/mvp-2-acceptance.md) · [Investigation](docs/delivery-3-acceptance.md) · [Profiles](docs/delivery-4-acceptance.md) · [Volume, ingestion and exports](docs/delivery-5-acceptance.md)            |
| Validation records   | [Foundation and measurements](docs/validation.md) · [Cases](docs/mvp-1-validation.md) · [Security readers](docs/mvp-2-validation.md) · [Investigation](docs/delivery-3-validation.md) · [Profiles](docs/delivery-4-validation.md) · [Volume, ingestion and exports](docs/delivery-5-validation.md) |

## Contributing and license

Report the build or commit, operating system, format and a reproducible **synthetic** example. Keep private evidence, credentials and case files out of the repository, issues, screenshots and CI artifacts. Submit changes through a pull request targeting `main`. Include reader fixtures and tests for extraction, dates, diagnostics and original content.

Project code uses the [MIT License](LICENSE). The bundled Inter font uses the [SIL Open Font License](public/licenses/Inter-OFL.txt). Other dependencies retain their respective licenses.
