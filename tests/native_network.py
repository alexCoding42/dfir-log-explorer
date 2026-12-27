"""Trace an isolated synthetic Linux desktop session. See docs/delivery-6.md."""

import gzip
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import time
from collections import Counter

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
from native_cases import dialogs, display, key, location, tap, x
from native_smoke import wait_for


def elements(node):
    yield node
    if node.get_role_name() in ("table", "tree table"):
        return
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from elements(child)


def find(name, role=None):
    return next((e for e in elements(Atspi.get_desktop(0))
                 if e.get_name() == name and (not role or e.get_role_name() == role)), None)


def click(name, role="push button"):
    print(name)

    def activate():
        button = find(name, role)
        return button and button.do_action(0)

    wait_for(activate)
    time.sleep(0.25)


def exercise(directory):
    case = directory / "check.dfir"
    source = directory / "events.gz"
    output = directory / "results.jsonl"
    raw = b"needle 1\r\nother\nneedle 2\n"
    source.write_bytes(gzip.compress(raw, mtime=0))
    click("Import log file")
    location(pathlib.Path(__file__).resolve().parent / "fixtures" / "apache-mixed.log")
    wait_for(lambda: find("All sources (1)"))
    click("Case actions")
    click("Save case as…")
    location(case)
    wait_for(case.exists)
    time.sleep(1)
    click("Import log file")
    location(source)
    time.sleep(1)
    wait_for(lambda: find("All sources (2)"))
    click("Case actions")
    click("New case")
    time.sleep(0.5)
    wait_for(lambda: find("Choose a log file"))
    click("Case actions")
    click("Open case…")
    location(case)
    time.sleep(1)
    wait_for(lambda: find("All sources (2)"))

    # Focus only our Xvfb window before typing the synthetic search.
    window, _ = wait_for(lambda: next(iter(dialogs(titles=("dfir log explorer",))), None))
    x.XSetInputFocus(display, window, 1, 0)
    x.XFlush(display)
    time.sleep(0.5)
    key("Control_L", True)
    tap("k")
    key("Control_L", False)
    time.sleep(1)
    for char in "needle":
        tap(char)
        time.sleep(0.1)
    time.sleep(1)
    wait_for(lambda: Atspi.Text.get_text(find("Search logs"), 0, -1) == "needle")
    click("Ingestion and export", "unknown")
    click("Export filtered results…")
    location(output)
    wait_for(output.exists)
    rows = [json.loads(line) for line in output.read_text().splitlines()]
    assert [r["event"]["lineNumber"] for r in rows] == [1, 3]
    assert all(r["source"]["sha256"] == hashlib.sha256(raw).hexdigest() for r in rows)
    print("Verified sample, case save, gzip import, reopen, search and filtered export.")


def report(trace):
    # Keep path names and syscall arguments out of logs. Count attempts, including failures.
    counts = Counter()
    with trace.open(errors="replace") as stream:
        for line in stream:
            match = re.search(r"\b(socket|connect|sendto|sendmsg|sendmmsg|bind)\(.*?\b(AF_\w+)", line)
            if match:
                counts[match.groups()] += 1
    print({f"{call} {family}": n for (call, family), n in sorted(counts.items())})
    if not counts["connect", "AF_UNIX"]:
        raise RuntimeError("Missing local socket activity. Check trace coverage.")
    if any(family in ("AF_INET", "AF_INET6") for call, family in counts):
        raise RuntimeError("IP socket activity requires review")


def main():
    if not __debug__:
        raise RuntimeError("Enable Python assertions for evidence checks")
    with tempfile.TemporaryDirectory(prefix="dfir-audit-") as tmp:
        directory = pathlib.Path(tmp)
        trace = directory / "network.trace"
        # -D leaves the application as our direct child. -f follows its WebKit processes.
        app = subprocess.Popen([
            "strace", "--seccomp-bpf", "-D", "-f", "-qq", "-s", "0", "-o", str(trace),
            "-e", "trace=socket,connect,sendto,sendmsg,sendmmsg,bind", sys.argv[1],
        ])
        try:
            exercise(directory)
        except Exception:
            print("Dialog count", len(dialogs()))
            print("Import error", bool(find("Dismiss error")))
            print("Case saved", (directory / "check.dfir").exists())
            print("Source counts", [e.get_name() for e in elements(Atspi.get_desktop(0))
                                    if e.get_name().startswith("All sources (")])
            raise
        finally:
            app.terminate()
            app.wait(timeout=10)
        report(trace)


if __name__ == "__main__":
    main()
