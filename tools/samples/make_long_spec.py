#!/usr/bin/env python3
"""Writes samples/ten-minutes.video.spec.md: 100 scenes of about six seconds.

Used only to measure the engine on a ten-minute video with stand-in
providers; the words are filler, varied enough that every picture differs.
"""
import sys

SCENES = 100
CAMERAS = ["low_angle_24mm", "closeup_85mm", "ots_50mm", "push_in_35mm"]
STYLES = ["documentary_evidence", "blueprint_technical", "data_motion", "editorial_kinetic"]
SUBJECTS = ["ceramic separator", "lithium anode", "dry-room line", "stack clamp", "sulfide electrolyte",
            "pouch cell", "test chamber", "coating roller", "pressure sensor", "grid storage rack"]
VERBS = ["holds", "limits", "improves", "stabilises", "measures", "protects", "guides", "balances"]
OBJECTS = ["ion flow", "cell lifetime", "charging speed", "energy density", "heat spread",
           "contact quality", "factory yield", "cycle count"]

def narration(i: int) -> str:
    # About 15 words: roughly 6 seconds of speech, so 100 scenes make ten minutes.
    a, b, c = SUBJECTS[i % 10], SUBJECTS[(i * 3 + 1) % 10], OBJECTS[i % 8]
    return f"Step {i + 1}: the {a} {VERBS[i % 8]} {c}, and the {b} {VERBS[(i + 3) % 8]} {OBJECTS[(i + 5) % 8]}."


def main(out: str) -> None:
    lines = [
        "---",
        'rfc_id: "RFC-LONG-001"',
        'schema_version: "1.0.0"',
        'project_id: "proj_ten_minutes"',
        'title: "Ten Minutes of Solid-State Battery Engineering"',
        'recipe_ref: "default"',
        'creator_thesis: "A long video must stay inside its memory budget however many scenes it has."',
        "schedule:",
        '  cron: "0 14 * * 1"',
        '  timezone: "UTC"',
        "  max_concurrent_runs: 1",
        "human_approval:",
        "  require_human_signoff: true",
        "  status: pending",
        "  reviewer: null",
        "  approved_at: null",
        "  approved_spec_sha256: null",
        "render:",
        "  fps: 24",
        '  primary_aspect_ratio: "16:9"',
        '  secondary_aspect_ratio: "9:16"',
        "  target_lufs: -14",
        "  c2pa_manifest_v2_4: false",
        "  contains_synthetic_media: true",
        "target_platforms:",
        "  - youtube",
        "scenes:",
    ]
    for i in range(SCENES):
        lines += [
            f'  - id: "scene_{i + 1:03d}"',
            f'    title: "{i + 1:03d}. {SUBJECTS[i % 10].title()} study"',
            "    duration_sec: 6.0",
            f'    camera_rig: "{CAMERAS[i % 4]}"',
            f'    opuscar_style: "{STYLES[i % 4]}"',
            f'    narration: "{narration(i)}"',
            f'    data_callout: "Run {i + 1}: {50 + (i * 7) % 40} percent" ' if i % 5 == 0 else "    data_callout: null",
        ]
    lines += ["---", ""]
    open(out, "w").write("\n".join(lines))

if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "samples/ten-minutes.video.spec.md")
