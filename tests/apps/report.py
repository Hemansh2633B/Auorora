"""Compact, reproducible summary of raw synthetic-session samples."""

import json
import math
from pathlib import Path
from statistics import median
import sys


def bounds(values):
    v = sorted(values)
    return {
        "n": len(v),
        "median": round(median(v), 2),
        "p95": round(v[math.ceil(0.95 * len(v)) - 1], 2),
    }


def summarize(d):
    result = {
        "seconds": d["duration"],
        "pty_15000_lines_producer_ms": round(d["pty_15000_lines_producer_ms"], 2),
        "copy_bytes": d["copy_bytes"],
        "copy_interaction_ms": round(d["copy_interaction_ms"], 2),
        "apps": {},
        "phases": {},
    }
    if d.get("post_activity_context") is not None:
        result["post_activity_context"] = d["post_activity_context"]
    for app in sorted({s["app"] for s in d["starts"]}):
        ss = [s for s in d["starts"] if s["app"] == app]
        result["apps"][app] = {
            k: bounds(s[k] for s in ss)
            for k in ("frame_ms", "usable_ms", "pss_kib", "fds")
        }
    samples = d["samples"]
    for phase in sorted({s["phase"] for s in samples}):
        ss = [s for s in samples if s["phase"] == phase]
        row = {
            "readable_session_pss_kib": bounds(
                s["readable_session_pss_kib"] for s in ss
            ),
            "max_unreadable": max(len(s["unreadable"]) for s in ss),
        }
        result["phases"][phase] = row
        if len(ss) > 1:
            for app in result["apps"]:
                row[app] = {
                    "cpu_pct": bounds(
                        100
                        * (b["apps"][app]["ticks"] - a["apps"][app]["ticks"])
                        / (d["ticks_per_second"] * (b["time"] - a["time"]))
                        for a, b in zip(ss, ss[1:])
                    ),
                    "pss_kib": bounds(s["apps"][app]["pss_kib"] for s in ss),
                    "fds": bounds(s["apps"][app]["fds"] for s in ss),
                }
        monitor = "system-monitor"
        if len(ss) > 1 and all("ui_ticks" in s["apps"][monitor] for s in ss):
            times = [
                (
                    a["apps"][monitor],
                    b["apps"][monitor],
                    (b["time"] - a["time"]) * d["ticks_per_second"],
                )
                for a, b in zip(ss, ss[1:])
            ]
            row[monitor]["main_thread_cpu_pct"] = bounds(
                100 * (b["ui_ticks"] - a["ui_ticks"]) / t for a, b, t in times
            )
            row[monitor]["threads"] = bounds(s["apps"][monitor]["threads"] for s in ss)
    return result


def components(d):
    # Never join across PID reuse or across nonconsecutive snapshots. Some
    # bus-activated services may not be descendants: absence is not zero CPU.
    result = {}
    for phase in sorted({s["phase"] for s in d["samples"]}):
        samples = [s for s in d["samples"] if s["phase"] == phase]
        grouped = {}
        for i, s in enumerate(samples):
            for pid, proc in s.get("components", {}).items():
                key = f"{proc['name']}:{pid}:{proc['start_ticks']}"
                metrics = grouped.setdefault(
                    key, {"fds": [], "pss_kib": [], "cpu_pct": []}
                )
                for field in ("fds", "pss_kib"):
                    metrics[field].append(proc[field])
                old = samples[i - 1].get("components", {}).get(pid) if i else None
                if old and old["start_ticks"] == proc["start_ticks"]:
                    metrics["cpu_pct"].append(
                        100
                        * (proc["ticks"] - old["ticks"])
                        / (d["ticks_per_second"] * (s["time"] - samples[i - 1]["time"]))
                    )
        result[phase] = {
            key: {k: bounds(v) for k, v in fields.items() if v}
            for key, fields in grouped.items()
        }
    return result


if __name__ == "__main__":
    root = Path(sys.argv[1])
    measured = json.loads((root / "measurements.json").read_text())
    data = summarize(measured)
    (root / "components.json").write_text(json.dumps(components(measured), indent=2))
    (root / "summary.json").write_text(json.dumps(data, indent=2))
    print("::notice title=Suite metrics::" + json.dumps(data, separators=(",", ":")))
