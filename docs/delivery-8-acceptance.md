# Delivery 8 — Linux Audit import

Open a local text `audit.log` using **Auto detect** or **Linux Audit (auditd)** in the desktop app. Auto checks for audit record headers in the first 256 KiB of decoded data. Select the reader explicitly for files with a longer preamble. Regular imports support gzip. Use regular import for this reader so all related lines are available before publication.

A group belongs to one source file and shares the optional `node`, the full timestamp and the audit serial from the header. Equivalent decimal fractions denote the same instant. Repeated serials on other nodes or at another instant identify separate events. The table shows one result per group. Search covers all the group's records and the **Reader** filter supports Linux Audit. Each group uses its first source line for ordering. Single-record events and groups without an `EOE` remain usable. A line with a malformed header stays visible as its own Unparsed result.

1. Import an audit file containing a known event. Search for text that occurs in a later record of the event. Confirm the search returns one grouped row.
2. Open that row. **Raw Log** in the bottom inspector lists only records in the group. Verify the one-based line numbers and zero-based byte offsets against the file, including gaps for records from other events. The inspector scrolls independently of the table.
3. Under **Details**, verify the audit ID, record types, event time and node when supplied. Under **Provenance**, verify the file path and SHA-256. For gzip, byte offsets refer to decoded bytes.
4. Save the case. Close it and reopen the saved file. Verify that search results and original lines are available with the same provenance. In either CSV or JSON Lines, select **Include raw evidence** to export original lines and locations.
5. Start with a new case. The workspace offers local file import. Custom profile preview starts with an empty log-text field. The manual test files are supplied separately from the desktop package.

The reader accepts raw audit files with optional `node=…`, `type=…` and `msg=audit(…):` headers. The 1 MiB limit applies to both an individual physical line and a grouped event, including line terminators. Cases retain original bytes. The display replaces invalid UTF-8 bytes and shows hexadecimal evidence for affected events. Timestamps for timeline queries use millisecond resolution, while grouping uses the full timestamp. Groups never span different source files. A cancelled import or an oversized group publishes no new source.
