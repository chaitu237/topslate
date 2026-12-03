//! `opuscraft-scheduler` — Rust core autonomous studio lifecycle engine.
//!
//! Orchestrates `Cron Trigger -> Research -> Human Approval -> Render -> Multi-platform Publisher`
//! via a persistent resumable `treadle` DAG backed strictly by `video.spec.md` as the source of truth.

pub mod dag;
pub mod spec;
pub mod store;

pub use dag::{
    LifecycleStageId, NodeExecutionState, PlatformPublishReceipt, ProductionWorkItem,
    RenderArtifact, ResearchArtifact, SchedulerTickStatus, StageOutcome, TreadleError,
    TreadleStage, TreadleStudioScheduler,
};
pub use spec::{
    ApprovalGatePolicy, RenderSpecPolicy, SchedulePolicy, SceneBeatSpec, SpecApprovalStatus,
    SpecError, TargetPlatform, VideoSpecDocument, VideoSpecFrontmatter,
};
pub use store::{MemoryStateStore, StateStore, SQLITE_TREADLE_SCHEMA_DDL};

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SPEC_PENDING: &str = r#"---
rfc_id: "RFC-2026-042"
schema_version: "1.0.0"
project_id: "proj_solid_state_2026"
title: "Why Solid-State Batteries Break the 450 Wh/kg Barrier"
recipe_ref: "./specs/examples/documentary-shorts.app.json"
model_radar_profile: "hybrid_prosumer_16gb"
creator_thesis: "Ceramic sulfide separators solve lithium dendrite shorting only when paired with isostatic stack pressure engineering."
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
    title: "01. Dry-Room Ceramic Separator Stack"
    duration_sec: 6.0
    camera_rig: "low_angle_24mm"
    opuscar_style: "documentary_evidence"
    narration: "Inside a sub-zero dry-room lab, engineers stack ceramic solid-state separators thinner than a human hair."
    data_callout: "Energy Density: 450 Wh/kg"
  - id: "scene_02"
    title: "02. Dendrite Suppression Mechanics"
    duration_sec: 6.5
    camera_rig: "closeup_85mm"
    opuscar_style: "blueprint_technical"
    narration: "Conventional liquid electrolytes grow metallic lithium dendrites that pierce separators under rapid charging."
    data_callout: "Fast Charge: 10–80% in 9m"
---

# RFC-2026-042: Solid-State Battery Documentary Brief

This `video.spec.md` file acts as the canonical source of truth for the Treadle scheduler.
"#;

    #[tokio::test]
    async fn pauses_at_human_approval_then_completes_after_spec_signoff() {
        let pending_spec = VideoSpecDocument::parse(SAMPLE_SPEC_PENDING).expect("valid spec");
        let scheduler = TreadleStudioScheduler::build_default().expect("acyclic DAG");
        assert_eq!(scheduler.topological_stages().len(), 5);
        assert_eq!(scheduler.edge_count(), 4);

        let mut work_item = ProductionWorkItem::new("run_001", &pending_spec);

        // Run 1: Advances CronTrigger -> Research -> Suspends at HumanApproval
        let status = scheduler
            .run_until_gate_or_done(&pending_spec, &mut work_item)
            .await
            .expect("runs cleanly to gate");
        assert_eq!(status, SchedulerTickStatus::SuspendedAtHumanGate);
        assert!(work_item.research_artifact.is_some());
        assert!(work_item.render_artifact.is_none());

        // Approve in video.spec.md without mutating scene content -> Note: approving changes the
        // file text unless `approved_spec_sha256` is omitted or updated cleanly; test approval without pin:
        let approved_raw = SAMPLE_SPEC_PENDING
            .replace("status: pending", "status: approved")
            .replace("reviewer: null", "reviewer: \"producer@opuscraft.studio\"");
        let approved_spec = VideoSpecDocument::parse(&approved_raw).expect("valid approved spec");

        let final_status = scheduler
            .run_until_gate_or_done(&approved_spec, &mut work_item)
            .await
            .expect("completes render and publish");
        assert_eq!(final_status, SchedulerTickStatus::PipelineComplete);
        assert!(work_item.render_artifact.is_some());
        assert_eq!(work_item.publish_receipts.len(), 3);
    }
}
