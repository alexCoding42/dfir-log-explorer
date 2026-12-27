# Delivery 6 — stabilization

The owner authorized this work on December 17, 2026 after [Delivery 5](https://github.com/alexCoding42/dfir-log-explorer/pull/28). Use the [milestone](https://github.com/alexCoding42/dfir-log-explorer/milestone/6) for the latest results, decisions and review status. Identify builds by commit because the version remains 0.6.0. Use only synthetic fixtures in verification.

## Large cases · [#30](https://github.com/alexCoding42/dfir-log-explorer/issues/30)

[Raw measurements](measurements/delivery-6-2m.json) record three fresh processes for each revision. The baseline uses `a126770` and the candidate uses the Delivery 6 query changes. All six processed the same 215,900,000 bytes, parsed 2,000,000 events without warnings, matched 20,000 login requests and saved a 6,565,888-byte case. The benchmark checks the final IDs of both the filtered and unfiltered pages.

| Median                      |    Baseline |   Candidate |
| --------------------------- | ----------: | ----------: |
| Import                      |     14.32 s |     14.75 s |
| Initial unfiltered page     |      126 ms |       92 ms |
| First literal search        |      109 ms |       91 ms |
| Repeated identical searches |       <1 ms |       <1 ms |
| Last filtered page          |       38 ms |       14 ms |
| Last unfiltered page        |        3 ms |        3 ms |
| Peak process RSS            | 274,716 KiB | 260,772 KiB |

The [query changes](performance.md#delivery-6-query-costs) reduced the median cost of the first search and the cost of the last filtered page in all three pairs. First search ranged from 98–113 ms before and 86–165 ms after. Median import time increased by 3%. These few runs on a shared host do not establish a general speedup or a throughput target. RSS includes generation and saving. The deep page reuses statistics but has no cached page. The input has one timestamp and repeated values, which favor compression and the single-bucket optimization. Test diverse timestamps, attributes and less repetitive sources before extrapolating.

### Reproduction

Use the [engine workload](performance.md) and run the following command separately for each sample with a distinct output path.

```sh
cargo build -p dfir-log-core --example benchmark --release --locked
python3 scripts/measure_engine.py target/release/examples/benchmark 2000000 run.json
```

The recorded comparison used Ubuntu 24.04, AMD EPYC 9354P, two visible CPUs, 7.8 GiB host RAM, Rust 1.99.0, two DuckDB threads and a 512 MB database buffer budget. OS caches were left intact. The preliminary baseline run was excluded before the six-run comparison. The JSON names each retained run in execution order (`ref` for baseline, `new` for candidate).

The commands above use the product's bundled DuckDB. For the local comparison only, the long C++ build was stopped and both engine binaries used the same [DuckDB 1.5.6 Linux amd64 library](https://github.com/duckdb/duckdb/releases/tag/v1.5.6) (ZIP SHA-256 `b845005f5132a7d8180057c35e14a7626632258782f871a90861b19c1c03841b`). A temporary manifest pointed at the same library and benchmark Rust sources, retained the workspace release settings and dependency versions, and omitted the `bundled` feature from the DuckDB dependency. Both `DUCKDB_LIB_DIR` and `LD_LIBRARY_PATH` pointed at the extracted library. The product manifest and lockfile are unchanged. CI checks the bundled builds. No packaged UI latency was measured.

## Native Linux socket observation · [#31](https://github.com/alexCoding42/dfir-log-explorer/issues/31)

Run on an isolated test display and session with Python 3, PyGObject, AT-SPI, GTK accessibility support, libXtst, Xvfb, D-Bus and strace 6.8. Supply the executable from the reviewed Linux artifact. Use a fresh test profile.

```sh
profile=$(mktemp -d)
HOME="$profile" XDG_CONFIG_HOME="$profile/config" XDG_DATA_HOME="$profile/data" \
XDG_CACHE_HOME="$profile/cache" GTK_MODULES=gail:atk-bridge \
xvfb-run -a -s "-screen 0 1600x1050x24" dbus-run-session -- \
python3 tests/native_network.py /absolute/path/to/dfir-log-explorer
```

The test drives the desktop through AT-SPI and native dialogs. It opens the Apache test fixture through the native file chooser, saves a case, imports a gzip file, reopens the case, searches for `needle` and checks two exported JSON Lines records and their decoded hash. It traces only the launched application and descendants. It requires local socket activity as a coverage check and flags IPv4 or IPv6 socket attempts even if they fail. Only counts by syscall and address family are reported. Do not attach raw traces.

The [reference build](https://github.com/alexCoding42/dfir-log-explorer/actions/runs/50142083640) showed Unix-domain and kernel netlink activity, with no IPv4 or IPv6 calls observed on this path. Repeat on the candidate and record results in #31. This test covers selected syscalls through the end of the exercise. It cannot rule out indirect requests by independent services, untested paths, other platforms or traffic outside the observation window.

## Windows desktop · [#32](https://github.com/alexCoding42/dfir-log-explorer/issues/32)

CI checks the installer and automates a synthetic search on the Windows runner. For interactive acceptance, record the exact build, Windows version, WebView2 version, account type and actual outcome for each step in #32.

1. On a standard Windows 11 account, install the matching [test package](ci/README.md) and launch it from the Start menu. Check the version in Settings → About.
2. Follow the [two-file walkthrough](../README.md#first-investigation). Confirm 17 events, three login matches, the invalid timestamp and the original raw text. Save and reopen the case and reapply the named search.
3. Exercise the [checkpoint and gzip scenarios](delivery-5-acceptance.md#human-review-scenarios) with more than 10,000 synthetic events. Verify that paused rows stay hidden, changed input is rejected and an unchanged source resumes without duplicates.
4. Export more than one page of filtered matches. Check order, provenance, default raw exclusion and opt-in raw preservation. Cancel an export and check that no partial destination is visible.
5. Check at 1000 × 720 and at normal desktop size. Report clipping, focus problems, unexpected prompts or failures. Include only synthetic evidence.

## Package review · [#33](https://github.com/alexCoding42/dfir-log-explorer/issues/33)

Review the interface, Linux and Windows jobs on the same head commit. Check the [archive contents and digests](ci/README.md), outstanding warnings and the platform results above. Record gaps explicitly before requesting human acceptance. This delivery does not publish a release or authorize integration.
