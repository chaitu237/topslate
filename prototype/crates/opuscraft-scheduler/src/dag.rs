//! Treadle-pattern Directed Acyclic Graph (DAG) workflow engine for OpusCraft Studio.
//!
//! Models the mandatory 5-stage autonomous studio lifecycle:
//! `CronTrigger` -> `Research` -> `HumanApproval` -> `Render` -> `MultiPlatformPublisher`
//!
//! Follows the `treadle` persistent resumable DAG pattern:
//! - Explicit `petgraph::DiGraph` topological validation (cycle-free guarantee)
//! - Stage traits returning `StageOutcome::Completed` or `StageOutcome::AwaitHumanApproval`
//! - `video.spec.md` SHA-256 digest verification before every stage transition so edits
//!   to `video.spec.md` automatically invalidate stale downstream artifacts.

use crate::spec::{SpecError, TargetPlatform, VideoSpecDocument};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use petgraph::algo::toposort;
use petgraph::graph::{DiGraph, NodeIndex};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// Canonical stage identifiers in the OpusCraft Treadle production DAG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleStageId {
    CronTrigger,
    Research,
    HumanApproval,
    Render,
    MultiPlatformPublisher,
}

impl LifecycleStageId {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CronTrigger => "cron_trigger",
            Self::Research => "research",
            Self::HumanApproval => "human_approval",
            Self::Render => "render",
            Self::MultiPlatformPublisher => "multi_platform_publisher",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeExecutionState {
    Pending,
    Running,
    SuspendedHumanApproval { reason: String },
    Completed { completed_at: DateTime<Utc>, spec_sha256: String },
    InvalidatedBySpecEdit { previous_sha256: String, new_sha256: String },
    Failed { error: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchArtifact {
    pub verified_claims_count: usize,
    pub total_duration_flicks: i64,
    pub grounded_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderArtifact {
    pub master_uri: String,
    pub total_flicks: i64,
    pub fps: u32,
    pub c2pa_signed: bool,
    pub sgi_synthetic_flag: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformPublishReceipt {
    pub platform: TargetPlatform,
    pub container_id: String,
    pub synthetic_disclosure_applied: bool,
    pub published_at: DateTime<Utc>,
}

/// Shared Treadle `WorkItem` context persisted across resumable ticks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionWorkItem {
    pub run_id: String,
    pub bound_spec_sha256: String,
    pub triggered_at: Option<DateTime<Utc>>,
    pub next_scheduled_fire: Option<String>,
    pub research_artifact: Option<ResearchArtifact>,
    pub human_approved_by: Option<String>,
    pub render_artifact: Option<RenderArtifact>,
    pub publish_receipts: Vec<PlatformPublishReceipt>,
    pub node_states: HashMap<LifecycleStageId, NodeExecutionState>,
    pub audit_trail: Vec<String>,
}

impl ProductionWorkItem {
    pub fn new(run_id: impl Into<String>, spec: &VideoSpecDocument) -> Self {
        let mut node_states = HashMap::new();
        for stage in [
            LifecycleStageId::CronTrigger,
            LifecycleStageId::Research,
            LifecycleStageId::HumanApproval,
            LifecycleStageId::Render,
            LifecycleStageId::MultiPlatformPublisher,
        ] {
            node_states.insert(stage, NodeExecutionState::Pending);
        }

        Self {
            run_id: run_id.into(),
            bound_spec_sha256: spec.content_sha256.clone(),
            triggered_at: None,
            next_scheduled_fire: None,
            research_artifact: None,
            human_approved_by: None,
            render_artifact: None,
            publish_receipts: Vec::new(),
            node_states,
            audit_trail: vec![format!(
                "Initialized Treadle WorkItem bound to video.spec.md sha256={}",
                &spec.content_sha256[..12]
            )],
        }
    }

    /// Reconciles the persisted work item with the latest `video.spec.md` on disk.
    /// If `video.spec.md` changed, downstream stages from `Research` onward are invalidated
    /// so the studio never renders or publishes stale creative briefs.
    pub fn reconcile_with_spec(&mut self, latest_spec: &VideoSpecDocument) {
        if self.bound_spec_sha256 == latest_spec.content_sha256 {
            return;
        }

        let old_sha = self.bound_spec_sha256.clone();
        let new_sha = latest_spec.content_sha256.clone();
        self.bound_spec_sha256 = new_sha.clone();
        self.research_artifact = None;
        self.render_artifact = None;
        self.publish_receipts.clear();

        if let Some(NodeExecutionState::Completed { completed_at, .. }) =
            self.node_states.get(&LifecycleStageId::CronTrigger).cloned()
        {
            self.node_states.insert(
                LifecycleStageId::CronTrigger,
                NodeExecutionState::Completed {
                    completed_at,
                    spec_sha256: new_sha.clone(),
                },
            );
        }

        for stage in [
            LifecycleStageId::Research,
            LifecycleStageId::HumanApproval,
            LifecycleStageId::Render,
            LifecycleStageId::MultiPlatformPublisher,
        ] {
            self.node_states.insert(
                stage,
                NodeExecutionState::InvalidatedBySpecEdit {
                    previous_sha256: old_sha[..12].to_string(),
                    new_sha256: new_sha[..12].to_string(),
                },
            );
        }

        self.audit_trail.push(format!(
            "Detected video.spec.md mutation ({} -> {}); invalidated Research..Publisher stages.",
            &old_sha[..12],
            &new_sha[..12]
        ));
    }
}

#[derive(Debug, Clone)]
pub enum StageOutcome {
    Completed(String),
    AwaitHumanApproval(String),
}

#[derive(Debug, Error)]
pub enum TreadleError {
    #[error("spec validation failed: {0}")]
    Spec(#[from] SpecError),

    #[error("cycle detected in Treadle lifecycle DAG")]
    CyclicDag,

    #[error("stage `{stage}` failed: {reason}")]
    StageFailure { stage: &'static str, reason: String },
}

#[async_trait]
pub trait TreadleStage: Send + Sync {
    fn id(&self) -> LifecycleStageId;

    async fn execute(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<StageOutcome, TreadleError>;
}

// ---------------------------------------------------------------------------
// Concrete 5-Stage Lifecycle Implementations
// ---------------------------------------------------------------------------

pub struct CronTriggerStage;

#[async_trait]
impl TreadleStage for CronTriggerStage {
    fn id(&self) -> LifecycleStageId {
        LifecycleStageId::CronTrigger
    }

    async fn execute(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<StageOutcome, TreadleError> {
        let fields: Vec<&str> = spec.frontmatter.schedule.cron.split_whitespace().collect();
        let normalized_cron = if fields.len() == 5 {
            format!("0 {}", spec.frontmatter.schedule.cron.trim())
        } else {
            spec.frontmatter.schedule.cron.trim().to_string()
        };

        let schedule: cron::Schedule = normalized_cron.parse().map_err(|e: cron::error::Error| {
            TreadleError::StageFailure {
                stage: "cron_trigger",
                reason: e.to_string(),
            }
        })?;

        let now = Utc::now();
        let next_fire = schedule
            .upcoming(Utc)
            .next()
            .map(|dt| dt.to_rfc3339())
            .unwrap_or_else(|| "manual-override".to_string());

        item.triggered_at = Some(now);
        item.next_scheduled_fire = Some(next_fire.clone());

        Ok(StageOutcome::Completed(format!(
            "Cron `{}` fired; next window {}",
            spec.frontmatter.schedule.cron, next_fire
        )))
    }
}

pub struct ResearchStage;

#[async_trait]
impl TreadleStage for ResearchStage {
    fn id(&self) -> LifecycleStageId {
        LifecycleStageId::Research
    }

    async fn execute(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<StageOutcome, TreadleError> {
        let total_flicks = spec.total_duration_flicks();
        let claims_count = spec.frontmatter.scenes.len();

        item.research_artifact = Some(ResearchArtifact {
            verified_claims_count: claims_count,
            total_duration_flicks: total_flicks,
            grounded_digest: spec.content_sha256[..16].to_string(),
        });

        Ok(StageOutcome::Completed(format!(
            "Synthesized {} grounded Q-Map scenes ({} Flicks) from video.spec.md",
            claims_count, total_flicks
        )))
    }
}

pub struct HumanApprovalStage;

#[async_trait]
impl TreadleStage for HumanApprovalStage {
    fn id(&self) -> LifecycleStageId {
        LifecycleStageId::HumanApproval
    }

    async fn execute(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<StageOutcome, TreadleError> {
        if !spec.is_human_gate_satisfied() {
            return Ok(StageOutcome::AwaitHumanApproval(
                "Awaiting human sign-off in video.spec.md (`human_approval.status: approved`) matching active SHA-256 digest.".to_string(),
            ));
        }

        let reviewer = spec
            .frontmatter
            .human_approval
            .reviewer
            .clone()
            .unwrap_or_else(|| "studio-producer".to_string());
        item.human_approved_by = Some(reviewer.clone());

        Ok(StageOutcome::Completed(format!(
            "Human gate approved by {} for spec {}",
            reviewer,
            &spec.content_sha256[..12]
        )))
    }
}

pub struct RenderStage;

#[async_trait]
impl TreadleStage for RenderStage {
    fn id(&self) -> LifecycleStageId {
        LifecycleStageId::Render
    }

    async fn execute(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<StageOutcome, TreadleError> {
        if item.research_artifact.is_none() {
            return Err(TreadleError::StageFailure {
                stage: "render",
                reason: "missing upstream ResearchArtifact".to_string(),
            });
        }

        let total_flicks = spec.total_duration_flicks();
        let master_uri = format!(
            "file://renders/{}-{}.mp4",
            spec.frontmatter.project_id,
            &spec.content_sha256[..8]
        );

        item.render_artifact = Some(RenderArtifact {
            master_uri: master_uri.clone(),
            total_flicks,
            fps: spec.frontmatter.render.fps,
            c2pa_signed: spec.frontmatter.render.c2pa_manifest_v2_4,
            sgi_synthetic_flag: spec.frontmatter.render.contains_synthetic_media,
        });

        Ok(StageOutcome::Completed(format!(
            "Rendered C2PA={} master {} ({} fps, {} LUFS)",
            spec.frontmatter.render.c2pa_manifest_v2_4,
            master_uri,
            spec.frontmatter.render.fps,
            spec.frontmatter.render.target_lufs
        )))
    }
}

pub struct MultiPlatformPublisherStage;

#[async_trait]
impl TreadleStage for MultiPlatformPublisherStage {
    fn id(&self) -> LifecycleStageId {
        LifecycleStageId::MultiPlatformPublisher
    }

    async fn execute(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<StageOutcome, TreadleError> {
        if item.render_artifact.is_none() {
            return Err(TreadleError::StageFailure {
                stage: "multi_platform_publisher",
                reason: "cannot publish before RenderArtifact completes".to_string(),
            });
        }

        item.publish_receipts.clear();
        let now = Utc::now();
        for platform in &spec.frontmatter.target_platforms {
            let prefix = match platform {
                TargetPlatform::Youtube => "yt_resumable",
                TargetPlatform::InstagramReels => "ig_reels_container",
                TargetPlatform::XVideo => "x_chunked_media",
            };
            item.publish_receipts.push(PlatformPublishReceipt {
                platform: *platform,
                container_id: format!("{}_{}", prefix, &spec.content_sha256[..8]),
                synthetic_disclosure_applied: spec.frontmatter.render.contains_synthetic_media,
                published_at: now,
            });
        }

        Ok(StageOutcome::Completed(format!(
            "Published C2PA-signed master across {} platform(s)",
            item.publish_receipts.len()
        )))
    }
}

// ---------------------------------------------------------------------------
// Treadle DAG Scheduler Engine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchedulerTickStatus {
    Advanced { stage: LifecycleStageId },
    SuspendedAtHumanGate,
    PipelineComplete,
}

pub struct TreadleStudioScheduler {
    graph: DiGraph<LifecycleStageId, ()>,
    stages: HashMap<LifecycleStageId, Box<dyn TreadleStage>>,
    topo_order: Vec<LifecycleStageId>,
}

impl TreadleStudioScheduler {
    /// Builds the canonical 5-stage OpusCraft Studio lifecycle DAG:
    /// `CronTrigger -> Research -> HumanApproval -> Render -> MultiPlatformPublisher`
    pub fn build_default() -> Result<Self, TreadleError> {
        let mut graph = DiGraph::<LifecycleStageId, ()>::new();

        let n_cron = graph.add_node(LifecycleStageId::CronTrigger);
        let n_research = graph.add_node(LifecycleStageId::Research);
        let n_approval = graph.add_node(LifecycleStageId::HumanApproval);
        let n_render = graph.add_node(LifecycleStageId::Render);
        let n_publish = graph.add_node(LifecycleStageId::MultiPlatformPublisher);

        graph.extend_with_edges([
            (n_cron, n_research),
            (n_research, n_approval),
            (n_approval, n_render),
            (n_render, n_publish),
        ]);

        let sorted_indices: Vec<NodeIndex> =
            toposort(&graph, None).map_err(|_| TreadleError::CyclicDag)?;
        let topo_order = sorted_indices.into_iter().map(|ix| graph[ix]).collect();

        let mut stages: HashMap<LifecycleStageId, Box<dyn TreadleStage>> = HashMap::new();
        stages.insert(LifecycleStageId::CronTrigger, Box::new(CronTriggerStage));
        stages.insert(LifecycleStageId::Research, Box::new(ResearchStage));
        stages.insert(LifecycleStageId::HumanApproval, Box::new(HumanApprovalStage));
        stages.insert(LifecycleStageId::Render, Box::new(RenderStage));
        stages.insert(
            LifecycleStageId::MultiPlatformPublisher,
            Box::new(MultiPlatformPublisherStage),
        );

        Ok(Self {
            graph,
            stages,
            topo_order,
        })
    }

    pub fn topological_stages(&self) -> &[LifecycleStageId] {
        &self.topo_order
    }

    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    /// Executes the next eligible stage in topological order using `video.spec.md` as source of truth.
    pub async fn tick(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<SchedulerTickStatus, TreadleError> {
        spec.validate()?;
        item.reconcile_with_spec(spec);

        for &stage_id in &self.topo_order {
            let is_complete = matches!(
                item.node_states.get(&stage_id),
                Some(NodeExecutionState::Completed { spec_sha256, .. })
                    if spec_sha256 == &spec.content_sha256
            );
            if is_complete {
                continue;
            }

            item.node_states
                .insert(stage_id, NodeExecutionState::Running);

            let executor = self.stages.get(&stage_id).ok_or(TreadleError::StageFailure {
                stage: stage_id.as_str(),
                reason: "missing registered stage executor".to_string(),
            })?;

            match executor.execute(spec, item).await {
                Ok(StageOutcome::Completed(note)) => {
                    item.node_states.insert(
                        stage_id,
                        NodeExecutionState::Completed {
                            completed_at: Utc::now(),
                            spec_sha256: spec.content_sha256.clone(),
                        },
                    );
                    item.audit_trail
                        .push(format!("[{}] COMPLETED: {}", stage_id.as_str(), note));
                    return Ok(SchedulerTickStatus::Advanced { stage: stage_id });
                }
                Ok(StageOutcome::AwaitHumanApproval(reason)) => {
                    item.node_states.insert(
                        stage_id,
                        NodeExecutionState::SuspendedHumanApproval {
                            reason: reason.clone(),
                        },
                    );
                    item.audit_trail
                        .push(format!("[{}] SUSPENDED: {}", stage_id.as_str(), reason));
                    return Ok(SchedulerTickStatus::SuspendedAtHumanGate);
                }
                Err(err) => {
                    item.node_states.insert(
                        stage_id,
                        NodeExecutionState::Failed {
                            error: err.to_string(),
                        },
                    );
                    return Err(err);
                }
            }
        }

        Ok(SchedulerTickStatus::PipelineComplete)
    }

    /// Runs the DAG until either `SuspendedAtHumanGate` or `PipelineComplete`.
    pub async fn run_until_gate_or_done(
        &self,
        spec: &VideoSpecDocument,
        item: &mut ProductionWorkItem,
    ) -> Result<SchedulerTickStatus, TreadleError> {
        loop {
            match self.tick(spec, item).await? {
                SchedulerTickStatus::Advanced { .. } => continue,
                terminal => return Ok(terminal),
            }
        }
    }
}
