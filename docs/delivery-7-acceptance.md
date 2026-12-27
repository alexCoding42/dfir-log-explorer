# Delivery 7 — Windows EVTX import

[Milestone](https://github.com/alexCoding42/dfir-log-explorer/milestone/7) · [Reader and provenance story](https://github.com/alexCoding42/dfir-log-explorer/issues/35)

## Reader contract

Import a complete, uncompressed Windows Event Log export from a local file on Linux or Windows. Auto detect recognizes the EVTX signature. The explicit Windows EVTX reader validates the file as EVTX.

The inspector links each event to the source file name, SHA-256 and binary event record ID. The record ID is distinct from the event type ID and is represented as a decimal string to preserve its full precision. The original source remains the reference for binary evidence. Use the event XML's `TimeCreated/SystemTime` for chronology. Missing or invalid time leaves the event undated and produces a warning.

The case retains the decoded event XML and the available provider name, channel, computer and event type ID. The inspector can add both provider and event ID as exact filters. In CSV and JSON Lines, `event.jsonFields["evtx.recordId"]` and the source metadata are present independently of the evidence option. That option adds `event.decodedXml` for EVTX events. Text event export fields keep their existing meanings.

Cancel a regular import to roll back all its events. The reader also rolls back on a decoding failure, invalid header or truncated file. Decoded XML is limited to 1 MiB per event. Compressed EVTX, checkpoints, live collection, deleted-record recovery, disk images and message rendering from provider resources are outside this delivery. Use an EVTX-capable build to open a case containing these sources.

## Verification

- The core integration tests generate two synthetic events with known fields, import the source, apply provider and ID filters, reopen a saved case and verify the two export formats. They also cover cancellation and invalid or truncated files. Run `cargo test -p dfir-log-core --test evtx --locked`.
- On a disposable Windows CI runner, [the Windows test script](../tests/windows_evtx.ps1) creates two Application events under a unique synthetic provider. It exports only those events and compares the import with `Get-WinEvent -Path` for the same file.
- For desktop acceptance, import the Windows-generated fixture, select the event with ID 101, inspect its source and switch to **Event XML**. Add the provider and ID filters and confirm there is one match. Save the case, move the fixture and reopen the case. Verify that the same XML, source hash and record ID are present. Export with and without evidence and verify that the XML appears only when selected.
