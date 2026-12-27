# Incremental deliveries

The active roadmap uses **delivery** instead of MVP. Delivery numbers 0–5 retain their historical meaning; they are not semantic application versions. Existing `mvp-*` file paths, branches, workflow IDs and published review records remain valid historical identifiers.

Each delivery is independently testable with a documented scope, acceptance criteria, checks and limitations. The user must explicitly accept a delivery **and separately authorize starting the next one**. Pull requests are never merged automatically. A roadmap migration, milestone, Issue, estimate or passing CI does not authorize feature development.

## Tracking model

- This document defines direction, delivery boundaries, historical references and human acceptance gates.
- [Repository Issues](https://github.com/alexCoding42/dfir-log-explorer/issues) hold actionable requirements, proposed acceptance criteria, dependencies, decisions and session handovers.
- [Project 4 — DFIR Log Explorer - Development](https://github.com/users/alexCoding42/projects/4) holds live Status, Priority and Estimate. Repository milestones group the remaining deliveries. Follow the live records rather than treating this migration snapshot as permission to work.
- Future work starts in **Backlog**. **Todo** requires analysis, readiness and explicit authorization; **In Progress** means development has actually started; **In Review** requires an open, ready PR. **Blocked** requires a documented obstacle. **Done** requires explicit human acceptance and integration, not just green tests or a merged PR.
- The backlog is continuous: no sprint calendar, promised dates or milestone deadlines have been invented. The exploratory milestone is a grouping of ideas, not a committed delivery.
- Priorities and 1/2/3/5/8-point estimates are initial planning judgments. Revisit them after analysis, especially for distant work. Test plans in a Backlog Issue are future verification, not claims that tests ran.

The migration itself is tracked in [#7](https://github.com/alexCoding42/dfir-log-explorer/issues/7). Feature Issues do not authorize their own implementation. Important decisions, test/CI evidence and session handovers stay linked to the Issue and PR; preserve the history when the plan changes.

## Delivery boundaries

| Delivery   | Scope                                                                                                                                                                                                                                                                         | Acceptance focus                                                                | Tracking                                                                                                                                                                                                                                                                       |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Delivery 0 | Temporary single-source sessions, Apache/text readers, literal search, virtualized pages, raw detail, warnings, progress and cancellation. Its UI redesign also brought basic structured/time filters, global sorting, statistics and a bounded interactive timeline forward. | Correctness, usability, offline operation and measured limits                   | Historical [PR #1](https://github.com/alexCoding42/dfir-log-explorer/pull/1) and [PR #2](https://github.com/alexCoding42/dfir-log-explorer/pull/2); accepted and integrated, no artificial historical tickets                                                                  |
| Delivery 1 | Persistent cases, multiple sources, Nginx/JSON Lines readers, structured filters, timestamp rules and the compact default workspace                                                                                                                                           | Persistence, source management and query reliability                            | Historical [PR #3](https://github.com/alexCoding42/dfir-log-explorer/pull/3), [README #4](https://github.com/alexCoding42/dfir-log-explorer/pull/4) and [Statistics #5](https://github.com/alexCoding42/dfir-log-explorer/pull/5), integrated; no recreated historical tickets |
| Delivery 2 | Syslog RFC 5424/BSD, Netfilter/iptables, HAProxy HTTP and bounded native ModSecurity 2.x audit                                                                                                                                                                                | Verified extraction, provenance and format-specific diagnostics                 | [Delivery 2 — Security log readers](https://github.com/alexCoding42/dfir-log-explorer/milestone/1); [#8](https://github.com/alexCoding42/dfir-log-explorer/issues/8); accepted [PR #6](https://github.com/alexCoding42/dfir-log-explorer/pull/6)                               |
| Delivery 3 | Expanded timeline/statistics investigation workflows and saved searches; the basic timeline/statistics already exist                                                                                                                                                          | Useful investigation workflows beyond the current baseline                      | [Delivery 3 — Exploration and saved searches](https://github.com/alexCoding42/dfir-log-explorer/milestone/2); accepted and integrated through PR #25 on 2026-10-22; see Issues #9–#11 and #26                                                                                  |
| Delivery 4 | Custom local parsing profiles, preview, version history and import using a selected profile                                                                                                                                                                                   | Importing an additional agreed text format transparently                        | [Delivery 4 — Local parsing profiles](https://github.com/alexCoding42/dfir-log-explorer/milestone/3); accepted and integrated through PR #27 on 2026-11-11 (Issues #12–#15)                                                                                                    |
| Delivery 5 | Representative measurements, measured large-volume optimization, resumable ingestion, compression and exports                                                                                                                                                                 | Stability, correctness, resource use and throughput                             | [Delivery 5 — Volume, ingestion and exports](https://github.com/alexCoding42/dfir-log-explorer/milestone/4); accepted on 2026-12-17. See PR #28 and Issues #16–#20 for integration evidence                                                                                    |
| Delivery 6 | Stabilization, performance and reliability                                                                                                                                                                                                                                    | Measured uncached queries, native evidence handling and desktop verification    | [Delivery 6 — Stabilization, performance and reliability](https://github.com/alexCoding42/dfir-log-explorer/milestone/6). See Issues #30–#33.                                                                                                                                  |
| Delivery 7 | Offline import of standalone Windows EVTX exports, with searchable event fields, record provenance and decoded XML                                                                                                                                                            | Trace a Windows event to its source after import, reopening and export          | [Delivery 7 — Local Windows EVTX import](https://github.com/alexCoding42/dfir-log-explorer/milestone/7); [#21](https://github.com/alexCoding42/dfir-log-explorer/issues/21) and [#35](https://github.com/alexCoding42/dfir-log-explorer/issues/35)                             |
| Delivery 8 | Offline Linux Audit import, event grouping and original-line provenance in the lower inspector. Test logs are distributed separately.                                                                                                                                         | Trace interleaved records to a local audit.log and start in an empty workspace  | [Milestone](https://github.com/alexCoding42/dfir-log-explorer/milestone/8); [#42](https://github.com/alexCoding42/dfir-log-explorer/issues/42) and [#43](https://github.com/alexCoding42/dfir-log-explorer/issues/43)                                                          |
| Delivery 9 | Highlight literal search hits in result previews and original evidence in the inspector.                                                                                                                                                                                      | Find the matching line in an interleaved Audit event without scrolling manually | [Milestone](https://github.com/alexCoding42/dfir-log-explorer/milestone/9); [#45](https://github.com/alexCoding42/dfir-log-explorer/issues/45)                                                                                                                                 |
| To explore | Correlations, annotations and other explicitly agreed needs                                                                                                                                                                                                                   | Explicitly agreed scenarios and scope                                           | [To explore — Future work to agree](https://github.com/alexCoding42/dfir-log-explorer/milestone/5); no delivery commitment                                                                                                                                                     |

The sequence may be adjusted by explicit agreement. Performance work remains permitted within any authorized delivery when needed to meet its acceptance criteria; it is not all deferred to Delivery 5. The migration does not invent additional reader formats, correlation rules, export formats or deadlines.

## Delivery 2: accepted for integration

Delivery 0 was explicitly accepted on 2026-10-13. Delivery 1 and the README/Statistics changes are integrated into `main`. On 2026-10-15 the user authorized proceeding to Delivery 2 after checking integration; `main` matched `bb51d38` and there was no pending PR awaiting integration. Preserve these historical facts rather than fabricating retrospective completed Issues.

On 2026-10-19 the user explicitly accepted Delivery 2 version 0.3.0 and authorized merging the pending PRs into `main`. [PR #24](https://github.com/alexCoding42/dfir-log-explorer/pull/24) integrated the tracking roadmap first; [PR #6](https://github.com/alexCoding42/dfir-log-explorer/pull/6) integrates the accepted security readers and reconciles the overlapping documentation. [#8](https://github.com/alexCoding42/dfir-log-explorer/issues/8) records acceptance, the actual integration commit and CI evidence. The historical implementation branch remains `codex/mvp-2`.

The selected readers preserve raw evidence and physical source ranges, including bounded native ModSecurity transactions, reader attributes and combined scalar filters. See the [format contract](mvp-2-formats.md), [acceptance guide](mvp-2-acceptance.md) and [validation record](mvp-2-validation.md). Human acceptance does not claim new tests: interactive Windows acceptance, a fresh offline-traffic audit and representative large-volume benchmarks have not been independently rerun in this integration session.

After the scope description, the user separately instructed starting Delivery 3 on 2026-10-19. This supersedes the earlier hold without authorizing Delivery 4 or merging the resulting Delivery 3 PR.

## Delivery 3: exploration and saved searches

Delivery 2 was accepted and integrated; the user separately authorized starting Delivery 3 on 2026-10-19 after reviewing its scope. The implementation extends the existing baseline with zoom/back/reset time navigation, query-scoped IP/path/source/reader breakdowns and versioned per-case saved queries. See the [acceptance contract](delivery-3-acceptance.md) and the Issues below for scope refinements, actual results and review status. Delivery 3 was accepted for integration and explicitly authorized for merge on 2026-10-22; PR #25 integrated it at `2173d09`. Its Issue handovers preserve the acceptance and CI evidence. This acceptance did not itself authorize Delivery 4.

| Issue                                                              | Proposed work                                        | Initial points |
| ------------------------------------------------------------------ | ---------------------------------------------------- | -------------- |
| [#9](https://github.com/alexCoding42/dfir-log-explorer/issues/9)   | Delivery 3 — Extend timeline investigation workflows | 5              |
| [#10](https://github.com/alexCoding42/dfir-log-explorer/issues/10) | Delivery 3 — Extend investigation statistics         | 5              |
| [#11](https://github.com/alexCoding42/dfir-log-explorer/issues/11) | Delivery 3 — Save and reuse searches within a case   | 5              |

## Delivery 4: local parsing profiles

The user selected single-line application text in `date | level | message` form, named regular-expression captures and per-case profile storage. [PR #27](https://github.com/alexCoding42/dfir-log-explorer/pull/27) integrated the accepted scope at `fc072bc` on November 11, 2026. See the [acceptance contract](delivery-4-acceptance.md) and Issues #12–#15 for decisions and verification.

| Issue                                                              | Proposed work                                            | Initial points |
| ------------------------------------------------------------------ | -------------------------------------------------------- | -------------- |
| [#12](https://github.com/alexCoding42/dfir-log-explorer/issues/12) | Delivery 4 — Define and edit local parsing profiles      | 5              |
| [#13](https://github.com/alexCoding42/dfir-log-explorer/issues/13) | Delivery 4 — Preview a profile on a log sample           | 3              |
| [#14](https://github.com/alexCoding42/dfir-log-explorer/issues/14) | Delivery 4 — Persist and version parsing profiles        | 3              |
| [#15](https://github.com/alexCoding42/dfir-log-explorer/issues/15) | Delivery 4 — Import a text format using a custom profile | 5              |

## Delivery 5: volume, ingestion and exports

The user separately authorized Delivery 5 on November 13, 2026. The [acceptance contract](delivery-5-acceptance.md) covers gzip, checkpoint recovery in saved cases and filtered CSV/JSON Lines exports. The [validation record](delivery-5-validation.md) documents measurements and cache trade-offs. On December 17, 2026 the user accepted this scope and separately authorized merging [PR #28](https://github.com/alexCoding42/dfir-log-explorer/pull/28) after successful checks. Issues #16–#20 track integration and verification.

| Issue                                                              | Proposed work                                             | Initial points |
| ------------------------------------------------------------------ | --------------------------------------------------------- | -------------- |
| [#16](https://github.com/alexCoding42/dfir-log-explorer/issues/16) | Delivery 5 — Establish representative volume measurements | 3              |
| [#17](https://github.com/alexCoding42/dfir-log-explorer/issues/17) | Delivery 5 — Optimize measured large-volume bottlenecks   | 5              |
| [#18](https://github.com/alexCoding42/dfir-log-explorer/issues/18) | Delivery 5 — Resume interrupted ingestion                 | 8              |
| [#19](https://github.com/alexCoding42/dfir-log-explorer/issues/19) | Delivery 5 — Import supported compressed sources          | 5              |
| [#20](https://github.com/alexCoding42/dfir-log-explorer/issues/20) | Delivery 5 — Export investigation results                 | 5              |

## Delivery 6 — stabilization, performance and reliability

After [Delivery 5 integration](https://github.com/alexCoding42/dfir-log-explorer/pull/28), the owner authorized starting Delivery 6 on December 17, 2026. The [stabilization guide](delivery-6.md) defines the checks. The scope covers [large-case query costs](https://github.com/alexCoding42/dfir-log-explorer/issues/30), [native Linux network observation](https://github.com/alexCoding42/dfir-log-explorer/issues/31), [Windows desktop verification](https://github.com/alexCoding42/dfir-log-explorer/issues/32) and [CI and package readiness](https://github.com/alexCoding42/dfir-log-explorer/issues/33).

Review the measured trade-offs and platform evidence before acceptance. The application version remains 0.6.0 during stabilization. Acceptance, integration, public release and starting another delivery are separate decisions.

## Planning after Delivery 6

### Delivery 7 — local Windows EVTX import

The owner chose standalone Windows Event Log exports and authorized starting Delivery 7 on December 27, 2026 after Delivery 6 integration. The first scenario is to open a local EVTX file, find a known event and identify its original source and record. See [the milestone](https://github.com/alexCoding42/dfir-log-explorer/milestone/7), [scope decision #21](https://github.com/alexCoding42/dfir-log-explorer/issues/21) and [implementation #35](https://github.com/alexCoding42/dfir-log-explorer/issues/35). The [acceptance guide](delivery-7-acceptance.md) defines the first reader and verification.

### Delivery 8 — local Linux Audit import

The owner selected local Linux Audit logs and authorized implementation after merging the sidebar fix and the approved inspector and icon changes into `main`. The [acceptance guide](delivery-8-acceptance.md) defines event grouping, original-line provenance and the empty first-run experience. Follow the [milestone](https://github.com/alexCoding42/dfir-log-explorer/milestone/8) for review status.

### Delivery 9 — Search match highlighting

The owner asked to make a searched filename easy to find in a grouped event. A matching raw preview shows context around the term when the usual prefix would cut it off. Opening the result brings the first highlighted occurrence into view in the lower inspector, where the original audit line and its position are visible. See [#45](https://github.com/alexCoding42/dfir-log-explorer/issues/45).

## To explore: uncommitted ideas

These are the remaining exploratory themes. Agree on a scenario, acceptance boundaries and an assigned delivery before implementation. Additional binary formats require their own scope.

| Issue                                                              | Proposed work                                          | Initial points |
| ------------------------------------------------------------------ | ------------------------------------------------------ | -------------- |
| [#22](https://github.com/alexCoding42/dfir-log-explorer/issues/22) | To explore — Correlations between investigation events | 8              |
| [#23](https://github.com/alexCoding42/dfir-log-explorer/issues/23) | To explore — Investigation event and case annotations  | 5              |

## Historical terminology and acceptance records

The former MVP 0–5 stages map directly to Delivery 0–5; the former Later line maps to To explore. Historical guides such as [Delivery 0 acceptance](mvp-0-acceptance.md), [Delivery 1 acceptance](mvp-1-acceptance.md), [Delivery 1 validation](mvp-1-validation.md), the [minimal workspace report](minimal-workspace.md) and [Statistics report](statistics-design.md) remain at their existing paths. Their original wording and recorded results are retained; none is a new test or acceptance claim.
