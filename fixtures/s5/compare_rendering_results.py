"""Summarize comparably generated Mercatia campaigns, including incomplete runs."""

import argparse
import hashlib
import json
from pathlib import Path


def read_json(path):
    with path.open(encoding="utf-8-sig") as file:
        return json.load(file)


def navigation(path):
    frames = 0
    upload_bytes = 0
    max_overlay_objects = None
    max_overlay_sectors = None
    max_submitted_objects = 0
    started = None
    last = None
    with path.open(encoding="utf-8-sig") as file:
        for line in file:
            row = json.loads(line)
            if row["phase"] != "navigation":
                continue
            if row["event"] == "phase":
                started = row["at_ns"]
            if row["event"] != "frame":
                continue
            frames += 1
            upload_bytes += row["upload_bytes"]
            last = row["at_ns"]
            max_submitted_objects = max(max_submitted_objects, row["counts"].get("submitted_objects", 0))
            if overlay := row.get("overlay"):
                max_overlay_objects = max(max_overlay_objects or 0, overlay["contributing_objects"])
                max_overlay_sectors = max(max_overlay_sectors or 0, overlay["contributing_sectors"])
    return {
        "navigation_submissions": frames,
        "navigation_observed_ns": last - started if last is not None and started is not None else None,
        "object_upload_bytes": upload_bytes,
        "max_submitted_geometry_objects": max_submitted_objects,
        "max_texture_contributing_objects": max_overlay_objects,
        "max_texture_contributing_sectors": max_overlay_sectors,
    }


def summarize(root):
    configuration = read_json(root / "comparison.json")
    reference = None
    modes = {}
    for mode in configuration["modes"]:
        directory = root / mode
        report_path = directory / "report.json"
        if not report_path.is_file():
            modes[mode] = {"available": False}
            continue
        report = read_json(report_path)
        if report["render_mode"] != mode:
            raise ValueError(f"{mode}: campaign report identifies {report['render_mode']}")
        signature = {
            key: report[key] for key in ("seed", "gpu", "driver", "backend", "physical_viewport", "optimized")
        }
        signature["recipes"] = {
            scenario["scenario"]: hashlib.sha256(
                (directory / "run" / f"profile-{scenario['scenario']}.json").read_bytes()
            ).hexdigest()
            for scenario in report["scenarios"]
        }
        if reference is not None and signature != reference:
            raise ValueError(f"{mode}: profiles or runtime configuration differ from the first report")
        reference = signature
        results = {}
        for scenario in report["scenarios"]:
            profile = scenario["scenario"]
            passes = []
            for observation in scenario["passes"]:
                repetition = observation["repetition"]
                if repetition == 0:
                    continue
                raw = directory / "run" / f"{profile}-{repetition}.jsonl"
                try:
                    diagnostic = navigation(raw)
                except (OSError, ValueError):
                    diagnostic = None
                pacing = observation["navigation_pacing"]
                memory = next((phase["memory"] for phase in observation["phases"]
                               if phase["phase"] == "navigation"), None)
                passes.append({
                    "repetition": repetition,
                    "valid_protocol": observation["valid_protocol"],
                    "pointing": [observation["input_matches"], observation["input_total"]],
                    "presented_fps": pacing["mean_fps"] if pacing else None,
                    "presented_interval_p95_ns": pacing["p95_ns"] if pacing else None,
                    "observed_dropped_frames": observation.get("observed_dropped_frames"),
                    "hover_latency_p95_ns": observation.get("hover_latency_p95_ns"),
                    "click_latency_p95_ns": observation.get("click_latency_p95_ns"),
                    "hover_within_100_ms": observation["hover_within_100_ms"],
                    "click_within_100_ms": observation["click_within_100_ms"],
                    "detail_submission_ns": observation["first_full_detail_submission_ns"],
                    "detail_display_ns": observation["full_detail_display_ns"],
                    "edit_display_ns": observation.get("edited_display_ns"),
                    "navigation_memory_peak": memory["peak"] if memory else None,
                    "incidents": observation.get("incidents", []),
                    "diagnostic": diagnostic,
                })
            criteria = {criterion["id"]: criterion["verdict"] for criterion in scenario["criteria"]}
            results[profile] = {
                "criteria": {
                    "identity": criteria["SC-003"],
                    "presented_cadence": criteria["SC-005"],
                    "visible_reactivity": criteria["SC-006"],
                    "phase_evidence": criteria["SC-007"],
                },
                "passes": passes,
            }
        modes[mode] = {"available": True, "profiles": results}
    return {
        "application_only": configuration["application_only"],
        "executable_sha256": configuration["executable_sha256"],
        "reference": reference,
        "modes": modes,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(summarize(args.directory), indent=2))
    except (OSError, KeyError, ValueError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
