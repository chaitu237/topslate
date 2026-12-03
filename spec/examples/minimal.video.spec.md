---
rfc_id: "RFC-EX-001"
schema_version: "1.0.0"
project_id: "proj_example_minimal"
title: "Why bread rises"
topic: "How yeast makes bread rise"
recipe_ref: "default"
creator_thesis: "Bread rises because yeast eats sugar and fills the dough with gas that has nowhere to go."
schedule:
  cron: "0 14 * * 1"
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
  c2pa_manifest_v2_4: false
  contains_synthetic_media: true
target_platforms:
  - youtube
scenes:
  - id: "scene_01"
    title: "Yeast at work"
    duration_sec: 8
    camera_rig: "default"
    opuscar_style: "documentary_evidence"
    narration: "Yeast is a tiny living thing. It eats the sugar in dough and breathes out gas, and the gas puffs the dough up like a balloon."
    data_callout: null
---

# Why bread rises

The smallest spec this program accepts: one scene.
