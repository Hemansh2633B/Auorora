#!/usr/bin/env python3
"""Export a redacted index of a reviewed native-report bundle (operator tool only)."""

import argparse
import datetime
import hashlib
import json
from pathlib import Path
import re

OUTCOMES = ["PASS", "FAIL", "PARTIAL", "NOT RUN", "NOT AVAILABLE"]
CHECKS = (
    "startup shutdown visible_pixels input hotplug preview_rollback seat_resume suspend_resume "
    "multi_monitor_start mixed_timing_scale_transform preview_keep editor_death_rollback "
    "touchpad_turnover popup_unplug panel_keyboard_top panel_keyboard_bottom orca_announcements "
    "no_input_or_flips_while_inactive all_outputs_lost_restored keyboard_hotplug pointer_hotplug "
    "shell_restart repeat_start_stop failed_configuration_recovery function_row"
).split()


def record(fields):
    return dict(
        type="object",
        properties=fields,
        required=list(fields),
        additionalProperties=False,
    )


def text(limit):
    return dict(
        type="string", minLength=1, maxLength=limit, pattern=r"^[^\x00-\x1f\x7f]+$"
    )


def array(items, limit):
    return dict(type="array", items=items, maxItems=limit)


def integer(low, high):
    return dict(type="integer", minimum=low, maximum=high)


# Both exporter and published JSON Schema use the same narrow field definitions.
META = record(
    dict(
        package_version=text(64),
        test_date=dict(type="string", format="date"),
        gpu_vendor_class=text(64),
        driver=text(64),
        input_classes=array(
            dict(enum=["keyboard", "touchpad", "pointer", "touch", "other"]), 8
        ),
        keyboard_layout=text(64),
        power_provider=text(64),
        audio_provider=text(64),
        operator_notes=text(240),
    )
)
SCHEMA = dict(
    **{"$schema": "https://json-schema.org/draft/2020-12/schema"},
    **record(
        dict(
            commit=dict(type="string", pattern="^[0-9a-f]{40}$"),
            distribution=text(96),
            kernel=text(96),
            mesa=text(96),
            session_type=dict(const="native"),
            seat_provider=dict(enum=["logind", "seatd", "builtin", "unknown"]),
            metadata=META,
            outputs=array(
                record(
                    dict(
                        connector_class=text(24),
                        width=integer(1, 16384),
                        height=integer(1, 16384),
                        refresh_mhz=integer(1, 1000000),
                        scale=integer(1, 4),
                    )
                ),
                8,
            ),
            checks=record({k: {"enum": OUTCOMES} for k in CHECKS}),
            artifact=record(
                dict(
                    file=dict(type="string", pattern=r"^[A-Za-z0-9_-]+\.json$"),
                    sha256=dict(type="string", pattern="^[0-9a-f]{64}$"),
                )
            ),
        )
    ),
)


def validate(rule, value, path="report"):
    """Only the small schema vocabulary above; no network reference resolver."""

    def require(ok):
        if not ok:
            raise ValueError("invalid or unsupported field: " + path)

    if "const" in rule:
        require(value == rule["const"])
    elif "enum" in rule:
        require(value in rule["enum"])
    elif rule["type"] == "object":
        require(isinstance(value, dict) and value.keys() == rule["properties"].keys())
        for key, r in rule["properties"].items():
            validate(r, value[key], path + "." + key)
    elif rule["type"] == "array":
        require(isinstance(value, list) and len(value) <= rule["maxItems"])
        for v in value:
            validate(rule["items"], v, path + "[]")
    elif rule["type"] == "integer":
        require(type(value) is int and rule["minimum"] <= value <= rule["maximum"])
    else:
        require(
            isinstance(value, str)
            and rule.get("minLength", 0) <= len(value) <= rule.get("maxLength", 1024)
        )
        if "pattern" in rule:
            require(re.fullmatch(rule["pattern"], value) is not None)
        if rule.get("format") == "date":
            require(datetime.date.fromisoformat(value).isoformat() == value)


def build(raw, name, meta):
    r = json.loads(raw)
    m = r["manual_observations"]
    observed = m["checks"]
    auto = r["checks"]
    if (
        r.get("schema") != 2
        or type(r.get("supervisor_exit")) is not int
        or observed.keys() - set(CHECKS[2:])
        or auto.keys() - set(CHECKS)
        or any(auto.get(k) not in ("PASS", "FAIL", "NOT RUN") for k in CHECKS[:2])
        or any(auto[k] != "NOT RUN" for k in auto.keys() - set(CHECKS[:2]))
    ):
        raise ValueError(
            "expected native supervisor result and separate manual observations"
        )
    outputs = []
    for n, (w, h, hz) in r["observed_enabled_modes"].items():
        # Never export EDID, connector number, path or a card/keyboard identifier.
        connector = n.rsplit("-", 1)[0]
        connector = (
            connector
            if connector in ("DP", "eDP", "HDMI-A", "DVI-D", "LVDS", "VGA")
            else "other"
        )
        outputs.append(
            dict(
                connector_class=connector,
                width=w,
                height=h,
                refresh_mhz=hz,
                scale=r["observed_output_configuration"][n]["scale"],
            )
        )
    result = dict(
        commit=r["commit"],
        distribution=r["distribution"],
        kernel=r["kernel"],
        mesa=r["mesa_rpm"] or "unknown",
        session_type="native",
        seat_provider=m["seat_provider"],
        metadata=meta,
        outputs=outputs,
        checks={k: observed.get(k, auto.get(k, "NOT RUN")) for k in CHECKS},
        artifact=dict(file=name, sha256=hashlib.sha256(raw).hexdigest()),
    )
    validate(SCHEMA, result)
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("reviewed", type=Path)
    p.add_argument("metadata", type=Path)
    args = p.parse_args()
    try:
        if (
            args.reviewed.stat().st_size > 2 * 1024 * 1024
            or args.metadata.stat().st_size > 8192
        ):
            raise ValueError("oversized evidence")
        print(
            json.dumps(
                build(
                    args.reviewed.read_bytes(),
                    args.reviewed.name,
                    json.loads(args.metadata.read_text()),
                ),
                indent=2,
            )
        )
    except (KeyError, ValueError, TypeError, OSError) as e:
        p.exit(1, f"evidence error: {e}\n")
