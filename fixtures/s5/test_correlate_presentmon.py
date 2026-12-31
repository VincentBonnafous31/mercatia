import csv
import tempfile
import unittest
from pathlib import Path

from correlate_presentmon import correlate, read_presentmon


class PresentationTests(unittest.TestCase):
    def setUp(self):
        anchors = [
            {"event": "clock", "at_ns": at, "unix_ns": at + 100_000_000,
             "bracket_ns": 10, "qpc": at + 200_000_000, "qpc_bracket": 10,
             "qpc_frequency": 1_000_000_000, "qpc_unix_ns": at + 100_000_000}
            for at in (0, 25_000_000, 61_000_000)
        ]
        self.entries = anchors + [
            {"event": "phase", "phase": "navigation", "at_ns": 10_000_000},
            {"event": "phase", "phase": "editing", "at_ns": 50_000_000},
            {"event": "frame", "phase": "navigation", "frame": 1,
             "ui_started_ns": 10_000_000, "at_ns": 11_000_000},
            {"event": "frame", "phase": "stationary", "frame": 2,
             "ui_started_ns": 20_000_000, "at_ns": 25_000_000},
            {"event": "frame", "phase": "editing", "frame": 3,
             "ui_started_ns": 50_000_000, "at_ns": 55_000_000},
        ]
        self.rows = [(205_000_000, 1_000_000), (212_000_000, 1_000_000),
                     (230_000_000, None), (256_000_000, 1_000_000)]

    def test_exact_matching_with_an_explicit_drop(self):
        result = correlate(self.entries, self.rows, "capture.csv")
        self.assertEqual(result["frames"], [
            {"frame": 1, "displayed_ns": 13_000_000},
            {"frame": 2, "displayed_ns": None},
        ])

    def test_missing_and_ambiguous_rows_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "no unique"):
            correlate(self.entries, self.rows[0:2] + self.rows[3:], "capture.csv")
        with self.assertRaisesRegex(ValueError, "no unique"):
            correlate(self.entries, self.rows[0:2] + [(213_000_000, 50)] + self.rows[2:], "capture.csv")
        self.entries[1]["unix_ns"] += 5_000_000
        with self.assertRaisesRegex(ValueError, "uncertainty"):
            correlate(self.entries, self.rows, "capture.csv")

    def test_present_timestamp_can_precede_the_frame_log(self):
        rows = self.rows.copy()
        rows[1] = (210_500_000, 2_000_000)
        result = correlate(self.entries, rows, "capture.csv")
        self.assertEqual(result["frames"][0], {"frame": 1, "displayed_ns": 12_500_000})

    def test_adjacent_intervals_can_share_a_candidate_with_one_contiguous_match(self):
        rows = self.rows.copy()
        rows[1] = (219_999_950, 1_000_000)
        result = correlate(self.entries, rows, "capture.csv")
        self.assertEqual(result["frames"], [
            {"frame": 1, "displayed_ns": 20_999_950},
            {"frame": 2, "displayed_ns": None},
        ])

    def test_capture_requires_zero_loss_counts(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "raw.csv"
            with path.open("w", newline="", encoding="utf-8") as stream:
                writer = csv.writer(stream)
                writer.writerow(("ProcessID", "SwapChainAddress", "TimeInQPC", "MsUntilDisplayed",
                                 "Dropped", "EtwEventsLost", "EtwBuffersLost", "OverflowedPresents"))
                writer.writerow((12, "0x1", 212_000_000, 1, 0, 1, 0, 0))
            with self.assertRaisesRegex(ValueError, "ETW losses"):
                read_presentmon(path, 12)

    def test_editing_requires_a_following_ui_boundary(self):
        closing = {"event": "frame", "phase": "editing", "frame": 4,
                   "ui_started_ns": 58_000_000, "at_ns": 59_000_000}
        result = correlate(self.entries + [closing], self.rows + [(260_000_000, None)],
                           "capture.csv", editing=True)
        self.assertEqual(result["frames"], [{"frame": 3, "displayed_ns": 57_000_000}])
        with self.assertRaises(ValueError):
            correlate(self.entries, self.rows, "capture.csv", editing=True)


if __name__ == "__main__":
    unittest.main()
