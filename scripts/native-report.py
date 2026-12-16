#!/usr/bin/env python3
"""Summarize private opt-in evidence. No EDID, addresses, input names or raw key events."""

import argparse
import json
import math
import os
from statistics import median
from pathlib import Path
import platform
import re
import subprocess


def query(*args):
    try:
        r = subprocess.run(args, capture_output=True, text=True, timeout=3)
        return r.stdout.strip() if r.returncode == 0 else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def inventory():
    drm = Path("/sys/class/drm")
    cards = [p for p in drm.glob("card*") if re.fullmatch(r"card\d+", p.name)]
    connectors = {}
    for status in drm.glob("card*-*/status"):
        try:
            connectors[status.parent.name] = {
                "status": status.read_text().strip(),
                "modes": (status.parent / "modes").read_text().splitlines()[:128],
            }
        except OSError:
            connectors[status.parent.name] = {"status": "unavailable"}
    session = os.environ.get("XDG_SESSION_ID")
    gpus = {}
    for p in cards:
        try:
            fields = dict(
                line.split("=", 1)
                for line in (p / "device/uevent").read_text().splitlines()
                if "=" in line
            )
            gpus[p.name] = {k: fields[k] for k in ("DRIVER", "PCI_ID") if k in fields}
        except OSError:  # card disappeared during enumeration
            gpus[p.name] = {"status": "unavailable"}
    return {
        "schema": 2,
        "commit": query(
            "git",
            "-C",
            str(Path(__file__).resolve().parent.parent),
            "rev-parse",
            "HEAD",
        ),
        "kernel": platform.release(),
        "distribution": platform.freedesktop_os_release().get("PRETTY_NAME"),
        "mesa_rpm": query("rpm", "-q", "mesa-libEGL"),
        "seat_provider_requested": os.environ.get("LIBSEAT_BACKEND", "auto"),
        "login_active": (
            query("loginctl", "show-session", session, "-p", "Active", "--value")
            if session
            else None
        ),
        "cards": gpus,
        "connectors": connectors,
        "connected_count": sum(c["status"] == "connected" for c in connectors.values()),
        "input_event_count": len(list(Path("/sys/class/input").glob("event*"))),
    }


def distribution(values):
    if not values:
        return {"n": 0}
    ordered = sorted(values)
    return {
        "n": len(ordered),
        "median": median(ordered),
        "p95": ordered[math.ceil(0.95 * len(ordered)) - 1],
    }


def summarize(directory, rc):
    report = inventory()
    report["checks"] = {
        k: "NOT RUN"
        for k in (
            "startup",
            "shutdown",
            "visible_pixels",
            "input",
            "hotplug",
            "preview_rollback",
            "seat_resume",
            "suspend_resume",
            "multi_monitor_start",
            "mixed_timing_scale_transform",
            "preview_keep",
            "editor_death_rollback",
            "touchpad_turnover",
            "popup_unplug",
            "panel_keyboard_top",
            "panel_keyboard_bottom",
            "orca_announcements",
            "no_input_or_flips_while_inactive",
            "all_outputs_lost_restored",
            "function_row",
            "keyboard_hotplug",
            "pointer_hotplug",
            "shell_restart",
            "repeat_start_stop",
            "failed_configuration_recovery",
        )
    }
    if rc is not None:
        log = directory / "compositor.log"
        ready = False
        intervals = []
        submits = []
        previews = []
        selected = {}
        submissions = pauses = activations = 0
        transforms = {}
        input_adds = input_removes = 0
        if log.exists():
            with log.open(errors="replace") as f:
                for line in f:
                    ready |= bool(re.match(r"^AURORA_READY=wayland-\d+", line))
                    line = re.sub(r"\x1b\[[0-9;]*m", "", line)
                    if m := re.search(r"kernel_flip_interval_us=(\d+)", line):
                        if len(intervals) < 4096:
                            intervals.append(int(m[1]))
                    for key, values in (
                        ("submit_us", submits),
                        ("preview_present_us", previews),
                    ):
                        if len(values) < 4096 and (
                            m := re.search(r"\b" + key + r"=(\d+)", line)
                        ):
                            values.append(int(m[1]))
                    if "input device added" in line:
                        input_adds += 1
                    if "input device removed" in line:
                        input_removes += 1
                    if "session paused" in line:
                        pauses += 1
                    if "reacquiring active seat" in line:
                        activations += 1
                    if "queued KMS frame" in line:
                        submissions += 1
                    if "physical output enabled" in line:
                        name = re.search(r"connector=(\S+)", line)
                        mode = re.search(
                            r"width_px=(\d+).*height_px=(\d+).*refresh_mhz=(\d+)", line
                        )
                        if name and mode:
                            selected[name[1]] = list(map(int, mode.groups()))
                            config = re.search(
                                r"scale=(\d+) transform=(Normal|Inverted|Left|Right)",
                                line,
                            )
                            if config:
                                transforms[name[1]] = {
                                    "scale": int(config[1]),
                                    "transform": config[2],
                                }
        report.update(
            input_device_adds=input_adds,
            input_device_removals=input_removes,
            observed_output_configuration=transforms,
            seat_pause_events=pauses,
            seat_activation_events=activations,
            supervisor_exit=rc,
            submitted_frames=submissions,
            first_flip_intervals_us=intervals,
            observed_enabled_modes=selected,
            resources_file=(
                "resources.log" if (directory / "resources.log").exists() else None
            ),
        )
        report["timings_us"] = {
            key: distribution(values)
            for key, values in [
                ("kernel_flip_interval", intervals),
                ("render_and_submit", submits),
                ("request_to_presentation", previews),
            ]
        }
        report["checks"].update(
            startup="PASS" if ready else "FAIL",
            shutdown=(
                (
                    "PASS"
                    if rc in (0, 130, 143) and (directory / "cleanup.log").is_file()
                    else "FAIL"
                )
                if ready
                else "NOT RUN"
            ),
        )
        result = directory / "result.txt"
        if result.exists():
            times = re.search(r"start_epoch=(\d+) stop_epoch=(\d+)", result.read_text())
            if times:
                report["supervised_elapsed_s"] = int(times[2]) - int(times[1])
        resources = {}
        distributions = {}
        if (directory / "resources.log").exists():
            with (directory / "resources.log").open() as f:
                for row in f:
                    cols = row.split()
                    if len(cols) not in (5,6) or not cols[3].isdigit():
                        continue
                    name = (
                        "shell"
                        if cols[1] in ("aurora-shell", "aurora-gtk-shell")
                        else "compositor"
                    )
                    values = resources.setdefault(
                        name, {"samples": 0, "max_pss_kib": 0, "max_cpu_pct": None}
                    )
                    series = distributions.setdefault(name,{"pss_kib":[],"cpu_pct_one_core":[],"fds":[]})
                    for key, value in [("pss_kib",int(cols[3])),("cpu_pct_one_core",float(cols[4]) if cols[4]!="NA" else None),("fds",int(cols[5]) if len(cols)==6 and cols[5].isdigit() else None)]:
                        if value is not None and len(series[key])<4096: series[key].append(value)
                    values["samples"] += 1
                    values["max_pss_kib"] = max(values["max_pss_kib"], int(cols[3]))
                    if cols[4] != "NA":
                        values["max_cpu_pct"] = max(
                            values["max_cpu_pct"] or 0, float(cols[4])
                        )
        for name,series in distributions.items():
            resources[name]["first_4096_per_field"]={k:distribution(v) for k,v in series.items()}
        report["sampled_resources"] = resources
    return report


def annotate(report, observed):
    """Overlay only structured operator observations; never rewrite automated checks."""
    if not isinstance(observed, dict) or set(observed) - {
        "checks",
        "visible_dimensions",
        "seat_provider",
    }:
        raise ValueError("unexpected observation fields")
    checks = observed.get("checks", {})
    allowed = set(report["checks"]) - {"startup", "shutdown"}
    if (
        not isinstance(checks, dict)
        or set(checks) - allowed
        or any(
            v not in ("PASS", "FAIL", "PARTIAL", "NOT RUN", "NOT AVAILABLE")
            for v in checks.values()
        )
    ):
        raise ValueError(
            "invalid manual outcome or attempt to replace an automatic check"
        )
    dimensions = observed.get("visible_dimensions", {})
    if not isinstance(dimensions, dict) or len(dimensions) > 8:
        raise ValueError("invalid visible dimensions")
    names = set(report.get("observed_enabled_modes", {}))
    for connector, size in dimensions.items():
        if (
            connector not in names
            or not isinstance(size, list)
            or len(size) != 2
            or not all(type(v) is int and 0 < v <= 16384 for v in size)
        ):
            raise ValueError(
                "expected observed width and height for an enabled connector"
            )
    provider = observed.get("seat_provider", "unknown")
    if provider not in ("logind", "seatd", "builtin", "unknown"):
        raise ValueError("unrecognized seat provider")
    return dict(
        report,
        manual_observations={
            "checks": checks,
            "visible_dimensions": dimensions,
            "seat_provider": provider,
        },
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--directory", type=Path, default=Path("."))
    parser.add_argument("--exit-code", type=int)
    parser.add_argument(
        "--annotate", type=Path, nargs=2, metavar=("REPORT", "OBSERVATIONS")
    )
    args = parser.parse_args()
    try:
        if args.annotate:
            base, observations = args.annotate
            if (
                base.stat().st_size > 2 * 1024 * 1024
                or observations.stat().st_size > 8192
            ):
                raise ValueError("report or observations exceed input limit")
            data = annotate(
                json.loads(base.read_text()), json.loads(observations.read_text())
            )
        else:
            data = summarize(args.directory, args.exit_code)
        print(json.dumps(data, indent=2))
    except (ValueError, OSError, KeyError) as e:
        parser.exit(1, f"report error: {e}\n")
