"""Correlate a local PresentMon 2.6.1 QPC capture with S5 application frames."""

import argparse
import bisect
import csv
import json
import statistics
from decimal import Decimal
from pathlib import Path

SECOND = 1_000_000_000
MEASURED = ("navigation", "stationary")
LOSS_FIELDS = ("EtwEventsLost", "EtwBuffersLost", "OverflowedPresents")


def correlate_clock(entries, first_ns, last_ns):
    anchors = [entry for entry in entries if entry["event"] == "clock"]
    frequencies = {anchor["qpc_frequency"] for anchor in anchors}
    if len(anchors) < 3 or len(frequencies) != 1 or min(frequencies) <= 0:
        raise ValueError("Missing or incompatible clock anchors")
    if anchors[0]["at_ns"] > first_ns or anchors[-1]["at_ns"] < last_ns:
        raise ValueError("Clock anchors do not bracket the measured phases")
    frequency = frequencies.pop()
    offsets = [
        anchor["qpc"] * SECOND // frequency
        + anchor["unix_ns"] - anchor["qpc_unix_ns"] - anchor["at_ns"]
        for anchor in anchors
    ]
    offset = statistics.median_low(offsets)
    error = max(
        abs(measured - offset)
        + anchor["bracket_ns"]
        + anchor["qpc_bracket"] * SECOND // frequency
        + 1_000
        for measured, anchor in zip(offsets, anchors, strict=True)
    )
    if error > 2_000_000:
        raise ValueError(f"Clock correlation uncertainty is {error} ns")
    return frequency, offset, error, len(anchors)


def read_presentmon(path, pid, final_status=None):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        names = {name.lower(): name for name in reader.fieldnames or ()}
        qpc_name = "timeinqpc" if "timeinqpc" in names else "qpctime"
        required = ("processid", "swapchainaddress", qpc_name, "msuntildisplayed")
        if missing := set(required) - names.keys():
            raise ValueError(f"Missing PresentMon columns: {', '.join(sorted(missing))}")
        rows = [row for row in reader if int(row[names["processid"]]) == pid]
    if not rows or len({row[names["swapchainaddress"]] for row in rows}) != 1:
        raise ValueError("Capture does not contain one unambiguous Mercatia swap chain")
    if final_status is not None:
        if final_status["capture"] != path.name or not final_status["session"]:
            raise ValueError("ETW session status does not identify this capture")
        status_fields = ("events_lost", "log_buffers_lost", "real_time_buffers_lost")
        if any(final_status[field] != 0 for field in status_fields):
            raise ValueError("The ETW session reported losses")
    else:
        if any(name.lower() not in names for name in LOSS_FIELDS):
            raise ValueError("Trace loss counters are unavailable")
        if any(int(row[names[name.lower()]]) != 0 for row in rows for name in LOSS_FIELDS):
            raise ValueError("PresentMon reports ETW losses or overflowed presents")

    def display_delta(row):
        duration = row[names["msuntildisplayed"]].strip()
        if duration.upper() == "NA" or Decimal(duration) == 0:
            if "dropped" in names and row[names["dropped"]].strip() != "1":
                raise ValueError("The row has no display time or explicit drop")
            return None
        if "dropped" in names and row[names["dropped"]].strip() != "0":
            raise ValueError("The row is both displayed and dropped")
        nanoseconds = int(Decimal(duration) * 1_000_000)
        if nanoseconds < 0:
            raise ValueError("Negative display latency")
        return nanoseconds

    result = sorted(
        ((int(row[names[qpc_name]]), display_delta(row)) for row in rows),
        key=lambda present: present[0],
    )
    if any(a[0] == b[0] for a, b in zip(result, result[1:])):
        raise ValueError("Duplicate presentation timestamps")
    return result


def correlate(entries, presents, raw, editing=False):
    frames = [entry for entry in entries if entry["event"] == "frame"]
    phase_start = {entry["phase"]: entry["at_ns"] for entry in entries if entry["event"] == "phase"}
    measured = ("editing",) if editing else MEASURED
    if editing:
        if not frames or frames[-1]["phase"] != "editing":
            raise ValueError("Editing has no closing application frame")
        # The closing frame has no following UI interval in this pass.
        from_ns = phase_start["editing"]
        until_ns = frames[-1]["ui_started_ns"]
    else:
        from_ns = phase_start["navigation"]
        until_ns = phase_start["editing"]
    frequency, offset, error, anchors = correlate_clock(entries, from_ns, until_ns)
    times = [qpc * SECOND // frequency - offset for qpc, _ in presents]
    if times[0] > from_ns or times[-1] < until_ns:
        raise ValueError("PresentMon did not cover the full measured phases")
    frame_ids = []
    first_row = 0
    last_row = len(times) - 1
    definite_start = None
    definite_stop = None
    for frame, next_frame in zip(frames, frames[1:]):
        if frame["phase"] not in measured:
            continue
        # A Vulkan present timestamp can precede the application's frame log.
        start = frame["ui_started_ns"]
        end = next_frame["ui_started_ns"]
        if start > end:
            raise ValueError(f"Overlapping UI intervals around frame {frame['frame']}")
        if definite_start is None:
            definite_start = bisect.bisect_left(times, start + error)
        definite_stop = bisect.bisect_right(times, end - error)
        lower = bisect.bisect_left(times, start - error)
        upper = bisect.bisect_right(times, end + error)
        # With one contiguous row per frame, each interval bounds the same
        # starting row. Adjacent intervals may overlap within clock uncertainty.
        first_row = max(first_row, lower - len(frame_ids))
        last_row = min(last_row, upper - 1 - len(frame_ids))
        if first_row > last_row:
            raise ValueError(f"Frame {frame['frame']} has no unique contiguous PresentMon match")
        frame_ids.append(frame["frame"])
    expected_count = sum(frame["phase"] in measured for frame in frames) - int(editing)
    if not frame_ids or len(frame_ids) != expected_count:
        raise ValueError("Missing application presentation intervals")
    # Rows strictly inside the measured interval must all be assigned.
    first_row = max(first_row, definite_stop - len(frame_ids))
    last_row = min(last_row, definite_start)
    if first_row != last_row:
        raise ValueError("The measured phases have no unique contiguous PresentMon match")
    matched = []
    for row, frame_id in enumerate(frame_ids, start=first_row):
        delta = presents[row][1]
        display = None if delta is None else times[row] + delta
        matched.append({"frame": frame_id, "displayed_ns": display})
    return {
        "instrument": "PresentMon 2.6.1 (ETW/QPC)",
        "raw_capture": raw,
        "clock": {"method": "Bounded application and sampler UTC/QPC anchors",
                  "anchors": anchors, "max_error_ns": error},
        "lost_events": 0,
        "start_ns": max(0, times[0]),
        "stop_ns": times[-1],
        "frames": matched,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("campaign", type=Path)
    parser.add_argument("capture", type=Path)
    parser.add_argument("--etw-status", type=Path)
    parser.add_argument("--navigation-only", action="store_true")
    parser.add_argument("--pass", dest="selected_pass", choices=tuple(
        f"{scenario}-{repetition}" for scenario in "BAC" for repetition in range(1, 4)
    ))
    args = parser.parse_args()
    root = args.campaign.resolve()
    capture = args.capture.resolve()
    try:
        raw = capture.relative_to(root).as_posix()
        manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
        status = json.loads(args.etw_status.read_text(encoding="utf-8-sig")) if args.etw_status else None
        presents = read_presentmon(capture, manifest["pid"], status)
    except (OSError, KeyError, ValueError, ArithmeticError) as error:
        parser.exit(1, f"{error}\n")
    failed = False
    for scenario in manifest["scenarios"]:
        for repetition in range(1, 4):
            name = f"{scenario}-{repetition}"
            if args.selected_pass is not None and name != args.selected_pass:
                continue
            try:
                with (root / f"{name}.jsonl").open(encoding="utf-8") as stream:
                    entries = [json.loads(line) for line in stream]
                result = correlate(entries, presents, raw)
                with (root / f"{name}-presentation.json").open("x", encoding="utf-8") as stream:
                    json.dump(result, stream)
                if not args.navigation_only and any(entry.get("edited_representation") for entry in entries):
                    result = correlate(entries, presents, raw, editing=True)
                    with (root / f"{name}-edit-presentation.json").open("x", encoding="utf-8") as stream:
                        json.dump(result, stream)
            except (OSError, KeyError, ValueError, ArithmeticError) as error:
                print(f"{name}: {error}")
                failed = True
    parser.exit(int(failed))


if __name__ == "__main__":
    main()
