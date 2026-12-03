"""Tests for the benchmark harness. Standard library only: python3 -m unittest discover -s bench"""

import copy
import os
import unittest

import benchlib

HERE = os.path.dirname(os.path.abspath(__file__))


def measured(task="render-cold", label="engine-a", commit="abc1234", walls=(10.0, 12.0, 11.0),
             load=1.0, **extra):
    runs = [
        {"wall_s": w, "user_s": 40.0, "sys_s": 6.0, "max_rss_mb": 450.0, "page_reclaims": 700_000, "fps": 1756 / w}
        for w in walls
    ]
    runs = [{**r, **extra} for r in runs]
    return {
        "schema": 1,
        "kind": "measured",
        "date": "2026-11-13",
        "engine": {"label": label, "commit": commit, "dirty": False},
        "machine": {"cpu": "Apple M4", "cores": 10, "memory_gb": 16, "load_1m_start": load},
        "tasks": [{"id": task, "title": "Cold render of the 12-scene sample", "runs": runs,
                   "summary": benchlib.summarize(runs)}],
    }


def recorded():
    return {
        "schema": 1,
        "kind": "recorded",
        "date": "2026-11-12",
        "source": "docs/phases/measurements-2026-11-12.md, section E1",
        "engine": {"label": "other-engine 1.0", "commit": None, "dirty": False},
        "machine": {"cpu": "Apple M4", "cores": 10, "memory_gb": 16, "load_1m_start": None},
        "tasks": [{"id": "render-cold", "title": "Cold render of the 12-scene sample",
                   "recorded": {"wall_s": 29.2, "fps": 60, "max_rss_mb": 2019}}],
    }


class Statistics(unittest.TestCase):
    def test_median_of_odd_and_even_lists_and_of_nothing(self):
        self.assertEqual(benchlib.median([3, 1, 2]), 2)
        self.assertEqual(benchlib.median([4, 1, 3, 2]), 2.5)
        self.assertIsNone(benchlib.median([]))

    def test_summary_has_median_min_and_max_for_every_number_all_runs_have(self):
        s = benchlib.summarize([{"wall_s": 10.0, "fps": 5}, {"wall_s": 12.0, "fps": 7}, {"wall_s": 11.0}])
        self.assertEqual(s["wall_s"], {"median": 11.0, "min": 10.0, "max": 12.0})
        self.assertNotIn("fps", s, "a number one run lacks is not summarised from the others")


class Figures(unittest.TestCase):
    def test_speed_in_frames_a_second_is_only_kept_for_renders_that_draw_every_frame(self):
        figures = {"frames": 1756, "fps": 800.0, "passed": True}
        self.assertEqual(benchlib.speed_figures(figures, "clear_segments"), figures)
        self.assertEqual(benchlib.speed_figures(figures, "build"), figures)
        for before in ("none", "edit_camera"):
            kept = benchlib.speed_figures(figures, before)
            self.assertNotIn("fps", kept, before)
            self.assertEqual(kept["frames"], 1756)


class Editing(unittest.TestCase):
    def test_swapping_the_camera_changes_only_the_first_camera_line(self):
        text = "a\n  camera_rig: push_in_35mm\nb\n  camera_rig: closeup_85mm\n"
        changed = benchlib.swap_camera(text, 0)
        lines = changed.split("\n")
        self.assertNotEqual(lines[1], "  camera_rig: push_in_35mm")
        self.assertEqual(lines[1].split(": ")[0], "  camera_rig")
        self.assertEqual((lines[0], lines[2], lines[3]), ("a", "b", "  camera_rig: closeup_85mm"))

    def test_every_swap_really_changes_the_file_however_many_times_it_is_used(self):
        seen = "a\n  camera_rig: push_in_35mm\nb\n"
        for n in range(9):
            changed = benchlib.swap_camera(seen, n)
            self.assertNotEqual(changed, seen, f"call {n} changed nothing")
            seen = changed


class Tables(unittest.TestCase):
    def test_a_measured_entry_shows_its_median_and_its_range(self):
        out = benchlib.render_tables([measured()])
        self.assertIn("11.0 (10.0–12.0)", out)
        self.assertIn("engine-a", out)
        self.assertIn("abc1234", out)

    def test_a_range_that_rounds_to_one_number_is_shown_as_that_number(self):
        out = benchlib.render_tables([measured(walls=(10.41, 10.43, 10.42))])
        self.assertIn("| 10.4 |", out)
        self.assertNotIn("10.4 (10.4", out)

    def test_a_number_that_was_not_measured_says_so(self):
        out = benchlib.render_tables([recorded()])
        self.assertIn("n/m", out)
        self.assertIn("29.2", out)

    def test_a_recorded_entry_says_it_was_recorded_and_where_from(self):
        out = benchlib.render_tables([recorded()])
        self.assertIn("recorded", out)
        self.assertIn("measurements-2026-11-12.md", out)

    def test_a_run_on_a_busy_machine_is_flagged(self):
        quiet = benchlib.render_tables([measured(load=0.5)])
        busy = benchlib.render_tables([measured(load=9.0)])
        self.assertNotIn("busy", quiet)
        self.assertIn("busy", busy)

    def test_tasks_get_their_own_table_in_a_fixed_order(self):
        docs = [measured(task="render-edit"), measured(task="render-cold", label="engine-b")]
        out = benchlib.render_tables(docs)
        self.assertLess(out.index("render-cold"), out.index("render-edit"))
        again = benchlib.render_tables(list(reversed(copy.deepcopy(docs))))
        self.assertEqual(out, again, "the order of the input must not change the output")

    def test_the_checked_in_tables_are_what_the_data_says(self):
        path = os.path.join(HERE, "RESULTS.md")
        self.assertTrue(os.path.exists(path), "run: python3 bench/tables.py")
        with open(path, encoding="utf-8") as f:
            self.assertEqual(f.read(), benchlib.render_tables(benchlib.load_documents(HERE)))


if __name__ == "__main__":
    unittest.main()
