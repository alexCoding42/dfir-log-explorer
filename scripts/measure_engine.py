"""Record one Unix engine workload; invoke once per fresh benchmark process.

Usage: python scripts/measure_engine.py BINARY EVENT_COUNT OUTPUT_JSON
The child process RSS includes source generation and saving, as well as queries.
"""

import json
import os
import pathlib
import platform
import resource
import subprocess
import sys
import time


def cgroup_value(name):
    """Some hosts expose resource controllers only in child cgroups."""
    try:
        for line in pathlib.Path("/proc/self/cgroup").read_text().splitlines():
            if line.startswith("0::"):
                relative = line[3:].lstrip("/")
                if ".." not in pathlib.Path(relative).parts:
                    return (pathlib.Path("/sys/fs/cgroup") / relative / name).read_text().strip()
    except OSError:
        pass
    return None


def main():
    binary, count, output = sys.argv[1:]
    started = time.monotonic()
    result = subprocess.run(
        [binary, count], text=True, capture_output=True, check=True
    )
    wall_seconds = time.monotonic() - started
    peak_rss_kib = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    report = json.loads(result.stdout)
    report.update(
        process_wall_seconds=wall_seconds,
        process_peak_rss_kib=peak_rss_kib,
        platform=platform.platform(),
        available_cpus=len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None,
        cpu_quota=cgroup_value("cpu.max"),
        memory_limit=cgroup_value("memory.max"),
    )
    pathlib.Path(output).write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
