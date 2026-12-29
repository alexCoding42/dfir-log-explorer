# DFIR Log Explorer

## Project

DFIR Log Explorer is a local-first, offline-oriented desktop application
for professional digital forensics and incident response investigations.

Continue the existing architecture and incremental delivery workflow.
The product owner is the DFIR subject matter expert and final decision-maker.

Use English for source code, comments, commits, documentation and GitHub content.

## Before starting work

- Read docs/roadmap.md and the relevant acceptance and validation guides.
- Review current GitHub Issues, PRs, milestones and linked handovers.
- Check Project 4 when accessible.
- Verify the current branch, working tree and baseline commit.
- Preserve existing user changes.
- Follow the latest documented decisions and explicitly authorized scope.

An Issue, milestone, roadmap entry or successful CI run does not authorize
implementation.

## Authorization

- Obtain explicit authorization before starting a delivery.
- Keep delivery acceptance, merge authorization, release authorization
  and authorization to start subsequent work separate.
- Never push directly to main.
- Never merge a PR without explicit owner approval.
- Never create tags, publish releases or change project tracking outside
  the authorized scope.

## Engineering principles

- Preserve local-first and offline operation.
- Keep ingestion, parsing, storage and querying in Rust.
- Keep React and TypeScript responsible for presentation and interaction.
- Preserve the Tauri security boundary and native file selection.
- Keep DuckDB external access and automatic extension loading disabled.
- Avoid telemetry, unnecessary services and speculative dependencies.
- Prefer small, justified, maintainable changes.
- Preserve Windows and Linux compatibility.

## Forensic requirements

- Never upload client evidence to GitHub or Codex Cloud.
- Use synthetic or explicitly approved redistributable fixtures.
- Preserve original evidence, provenance, hashes and parsing diagnostics.
- Never silently discard malformed or unparsed records.
- Preserve timestamp semantics, source offsets and uncertainty.
- Never invent missing timezone or date information.
- Keep original evidence distinct from decoded and normalized values.
- Preserve atomic publication, rollback and checkpoint guarantees.
- Protect case compatibility and reject unsupported formats explicitly.
- Treat cases, exports, temporary files and diagnostic output as sensitive.

## Repository layout

- crates/log-core/ — Rust ingestion, parsers, queries and persistence.
- src-tauri/ — Desktop commands, IPC, security and packaging.
- src/ — React and TypeScript interface.
- tests/ — Synthetic fixtures, browser tests and native verification.
- docs/ — Architecture, roadmap, acceptance and validation records.
- .github/workflows/mvp-2.yml — Active CI and desktop packaging.

## Development workflow

- Use a dedicated feature or fix branch linked to the relevant Issue.
- Follow existing codex/ branch naming conventions.
- Produce small, meaningful English commits.
- Preserve the established agent attribution convention.
- Push authorized work to its associated remote branch as permissions allow.
- Keep changes within the approved delivery scope.
- Prepare a PR targeting main.
- Document actual results, limitations, decisions and remaining work.
- Keep GitHub tracking consistent with the authorized workflow.

## Validation

Run checks appropriate to the change.

Frontend:

- npm ci
- npm run build
- npm test
- npm run format:check
- npm run test:e2e

Rust:

- cargo fmt --all --check
- cargo test --workspace --locked
- cargo clippy --workspace --all-targets --locked -- -D warnings

Use the provisioned environment wrappers when required.

For relevant changes, verify native desktop behavior, evidence integrity,
case reopening, exports, cancellation, recovery and platform packaging.

Use the existing measurement protocol for performance work.
Record build profile, revision, workload and environment.

Never claim that unexecuted tests passed.
Distinguish automated checks, manual verification and human acceptance.

## Handover

Record the branch, commit SHA, linked Issue and PR, implemented scope,
test results, CI links, limitations and pending owner decisions.

Preserve historical decisions and validation evidence.
Do not declare a delivery Done without integration and human acceptance.
