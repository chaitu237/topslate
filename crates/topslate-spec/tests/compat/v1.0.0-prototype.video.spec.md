---
rfc_id: "RFC-2026-042"
schema_version: "1.0.0"
project_id: "proj_solid_state_2026"
title: "Why Solid-State Batteries Break the 450 Wh/kg Barrier"
recipe_ref: "./specs/examples/documentary-shorts.app.json"
model_radar_profile: "hybrid_prosumer_16gb"
creator_thesis: "Ceramic sulfide separators solve lithium dendrite shorting only when paired with isostatic stack pressure engineering—shifting EV bottlenecks from cell chemistry to roll-to-roll dry-room manufacturing."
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
    title: "01. Sub-Zero Dry-Room Separator Architecture"
    duration_sec: 6.0
    camera_rig: "low_angle_24mm"
    opuscar_style: "documentary_evidence"
    narration: "Inside a sub-zero dry-room lab, engineers stack ceramic solid-state separators thinner than a human hair to unlock 450 watt-hours per kilogram."
    data_callout: "Gravimetric Density: 450 Wh/kg"
  - id: "scene_02"
    title: "02. Lithium Dendrite Suppression Under Fast Charge"
    duration_sec: 6.5
    camera_rig: "closeup_85mm"
    opuscar_style: "blueprint_technical"
    narration: "Conventional liquid electrolytes grow metallic lithium dendrites under rapid charging, whereas dense sulfide lattices physically block filament penetration."
    data_callout: "10–80% Charge Window: 9.2 min"
  - id: "scene_03"
    title: "03. Isostatic Chassis Stack Pressure"
    duration_sec: 6.0
    camera_rig: "ots_50mm"
    opuscar_style: "data_motion"
    narration: "Maintaining uniform megapascal contact pressure across breathing lithium-metal anodes is the decisive mechanical hurdle inside next-generation EV packs."
    data_callout: "Stack Clamping Load: 3.5 MPa"
  - id: "scene_04"
    title: "04. Grid & Aviation Mass-Scale Horizon"
    duration_sec: 6.0
    camera_rig: "push_in_35mm"
    opuscar_style: "editorial_kinetic"
    narration: "Once roll-to-roll dry-electrode sintering hits gigafactory yield, solid-state cells reshape regional aviation and renewable storage economics."
    data_callout: "Cycle Retention: 80% @ 1,500 Cycles"
---

# RFC-2026-042: Why Solid-State Batteries Break the 450 Wh/kg Barrier

## 1. Summary & Creator Thesis

Ceramic sulfide separators eliminate flammable liquid carbonate solvents, but cell longevity
hinges on maintaining uniform interfacial contact (`~3.5 MPa`) without excess fixture mass.
This `video.spec.md` governs the autonomous Treadle DAG lifecycle from Cron trigger through
multi-platform C2PA-signed distribution.

## 2. Grounded Claims & Citations

1. **450 Wh/kg Specific Energy** — Verified against DOE Vehicle Technologies Office & Nature Energy solid-state pouch cell benchmarks.
2. **Dendrite Suppression** — Sulfide and oxide solid electrolytes block needle formation at high current densities (`>4 mA/cm²`).
3. **Manufacturing Bottleneck** — Dew-point `-50 °C` dry-room handling and roll-to-roll sintering yield dominate $/kWh parity timelines.

## 3. Treadle Lifecycle Binding

- **Stage 1 (`cron_trigger`)**: Fires Mondays & Thursdays at `14:00 UTC` (`0 14 * * 1,4`).
- **Stage 2 (`research`)**: Grounds scene claims against live search citations and locks `Q-Map` Flicks durations.
- **Stage 3 (`human_approval`)**: Suspends execution until `human_approval.status: approved` is committed.
- **Stage 4 (`render`)**: Executes stateless `render(t)` compositor + `-14 LUFS` WAV mix + C2PA 2.4 manifest.
- **Stage 5 (`multi_platform_publisher`)**: Dispatches YouTube (`containsSyntheticMedia: true`), Instagram Reels, and X video + citation reply.
