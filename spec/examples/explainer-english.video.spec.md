---
rfc_id: "RFC-EX-002"
schema_version: "1.0.0"
project_id: "proj_example_heat_pump"
title: "How a heat pump works"
topic: "heat pumps"
recipe_ref: "default"
creator_thesis: "A heat pump does not make heat, it moves it, which is why it can deliver more warmth than the electricity it uses."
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
  - instagram_reels
scenes:
  - id: "scene_01"
    title: "Moving heat, not making it"
    duration_sec: 7
    camera_rig: "default"
    opuscar_style: "documentary_evidence"
    narration: "A heat pump does not burn anything to make heat. It moves heat from the cold air outside to the warm room inside."
    data_callout: "Moves heat, does not make it"
  - id: "scene_02"
    title: "The refrigerant loop"
    duration_sec: 7.5
    camera_rig: "closeup_85mm"
    opuscar_style: "blueprint_technical"
    narration: "A liquid called a refrigerant boils at a very low temperature, so it soaks up heat from outdoor air even on a cold day."
    data_callout: "Refrigerant boils below freezing"
  - id: "scene_03"
    title: "The compressor"
    duration_sec: 7
    camera_rig: "push_in_35mm"
    opuscar_style: "data_motion"
    narration: "The compressor squeezes that warm vapour, which makes it hotter still, and the heat is released into the water or air that warms the house."
    data_callout: "Squeezing gas makes it hotter"
  - id: "scene_04"
    title: "Why it is efficient"
    duration_sec: 7
    camera_rig: "low_angle_24mm"
    opuscar_style: "editorial_kinetic"
    narration: "Because most of the energy is moved rather than made, a heat pump can deliver several units of heat for each unit of electricity it uses."
    data_callout: null
---

# How a heat pump works

What this video is for, and any notes for the people who review it, go here. The program keeps this text as it is.
