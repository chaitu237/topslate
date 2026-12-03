---
rfc_id: "RFC-YYYY-NNN"
schema_version: "1.0.0"
project_id: "proj_slug_identifier"
title: "<Replace with High-Retention Documentary or Essay Title>"
recipe_ref: "./specs/examples/documentary-shorts.app.json"
model_radar_profile: "hybrid_prosumer_16gb"
creator_thesis: "<REQUIRED >= 15 chars: State your non-generic analytical, engineering, or editorial thesis>"
schedule:
  cron: "0 14 * * 1,4"
  timezone: "UTC"
  max_concurrent_runs: 1
human_approval:
  require_human_signoff: true
  status: pending
  reviewer: null
  approved_at: null
  approved_spec_sha256: null
render:
  fps: 24
  primary_aspect_ratio: "16:9"
  secondary_aspect_ratio: "9:16"
  target_lufs: -14
  c2pa_manifest_v2_4: true
  contains_synthetic_media: true
target_platforms:
  - youtube
  - instagram_reels
  - x_video
scenes:
  - id: "scene_01"
    title: "01. Opening Visual Hook & Quantitative Tension"
    duration_sec: 6.0
    camera_rig: "low_angle_24mm"
    opuscar_style: "documentary_evidence"
    narration: "<18–26 words of crisp, factual narration grounded in primary evidence.>"
    data_callout: "<Metric Label>: <Verified Value + Unit>"
  - id: "scene_02"
    title: "02. Core Mechanism & Counter-Intuitive Bottleneck"
    duration_sec: 6.5
    camera_rig: "closeup_85mm"
    opuscar_style: "blueprint_technical"
    narration: "<Explain the physical, economic, or technical mechanism driving the thesis.>"
    data_callout: "<Metric Label>: <Verified Value + Unit>"
  - id: "scene_03"
    title: "03. System-Scale Proof & Real-World Deployment"
    duration_sec: 6.0
    camera_rig: "push_in_35mm"
    opuscar_style: "data_motion"
    narration: "<Connect the lab or micro mechanism to real-world industrial scale.>"
    data_callout: "<Metric Label>: <Verified Value + Unit>"
---

# RFC Project Brief Template (`video.spec.md`)

> **RFC-2119 Normative Contract**: The YAML frontmatter and Markdown sections in this file
> **MUST** serve as the single source of truth for the `opuscraft-scheduler` Treadle DAG.
> Any edit to this file recomputes `raw_sha256` and **MUST** invalidate downstream
> `research`, `human_approval`, `render`, and `multi_platform_publisher` artifacts.

## 1. Problem Statement & Original Creator Thesis

Describe why existing coverage of this topic is incomplete and state the verifiable causal
argument your video makes. Generic topic summaries **MUST NOT** advance past `HumanApproval`.

## 2. Grounded Research Queries & Primary Evidence

- **Primary Query 1**: Quantitative benchmarks, peer-reviewed measurements, or filings.
- **Primary Query 2**: Failure modes, physical trade-offs, and unit-economics constraints.
- **Disallowed Sources**: Unverified social rumors or unattributed secondary roundups.

## 3. Cinematography & Audio Mastering Directives

- **180-Degree Continuity**: Adjacent scenes **SHOULD** maintain consistent screen-direction
  vectors unless bridged by a neutral `push_in_35mm` or `birds_eye_18mm` cutaway.
- **Loudness & Ducking**: Voiceover **MUST** normalize to `-14 LUFS` with `-12 dB` sidechain
  ducking on the instrumental underscore.
- **9:16 Safe-Zone Rule**: Kinetic word captions **MUST** remain above `82%` Y-height to
  clear YouTube Shorts, Instagram Reels, and X vertical HUD chrome.

## 4. Human Approval Gate Sign-Off Checklist

Before flipping `human_approval.status` from `pending` to `approved`:

- [ ] Every quantitative claim in `scenes[*].narration` maps to a grounded source URL.
- [ ] Cognitive read-time (`>= chars / 23.5s`) passes without rushed delivery on every scene.
- [ ] 2026 SGI synthetic media disclosure (`render.contains_synthetic_media`) matches clip lineage.
