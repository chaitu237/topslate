//! What the remaining paid work would cost.

use topslate_core::{AssetHash, Micros};
use topslate_jobs::{JobKind, JobSpec, idempotency_key};
use topslate_providers::pricing;
use topslate_store::JobRow;

use crate::{Engine, EstimateLine, EstimateReport, Options, PipelineError};

impl Engine {
    /// The finished job that already did exactly what `spec` asks, if any.
    pub(crate) fn finished(&self, spec: &JobSpec) -> Result<Option<JobRow>, PipelineError> {
        Ok(self.lock().succeeded_job_with_key(&idempotency_key(spec))?)
    }

    /// The file an earlier run made for `spec`.
    pub(crate) fn finished_asset(
        &self,
        spec: &JobSpec,
    ) -> Result<Option<AssetHash>, PipelineError> {
        Ok(self.finished(spec)?.and_then(|row| {
            let result: serde_json::Value =
                serde_json::from_str(row.result_json.as_deref()?).ok()?;
            AssetHash::parse(result["asset"].as_str()?)
        }))
    }

    /// Counts only work that has not been done yet.
    pub fn estimate(&self, options: &Options) -> Result<EstimateReport, PipelineError> {
        // A script edited by hand counts: otherwise the price shown would be for the old words
        // and the run would then spend on the new ones.
        self.sync_spec()?;
        let (project, thesis) = {
            let store = self.lock();
            (
                store.project().clone(),
                store.spec().front.creator_thesis.clone(),
            )
        };
        let mut totals = [
            (JobKind::Image, 0_u32, Micros::ZERO),
            (JobKind::Speech, 0, Micros::ZERO),
            (JobKind::Transcribe, 0, Micros::ZERO),
            (JobKind::Music, 0, Micros::ZERO),
        ];
        let mut seconds = 0_u32;
        let mut add = |kind: JobKind, spec: &JobSpec| {
            if let Some(line) = totals.iter_mut().find(|t| t.0 == kind) {
                line.1 += 1;
                line.2 += spec.estimate.cost;
            }
            seconds = seconds.max(spec.estimate.seconds);
        };

        for scene in &project.sequence.scenes {
            // A clip of the creator's own video needs nothing made for it.
            if scene.footage.is_some() {
                continue;
            }
            let plan = self.plan_scene(scene, options, &thesis, project.aspect);
            if self.finished(&plan.image)?.is_none() {
                add(JobKind::Image, &plan.image);
            }
            let Some((speech, _)) = &plan.speech else {
                continue;
            };
            let voice = self.finished_asset(speech)?;
            if voice.is_none() {
                add(JobKind::Speech, speech);
            }
            if options.transcribe {
                let words = scene.narration.split_whitespace().count();
                let length = pricing::speech_length(&self.data.gemini, words);
                let placeholder = AssetHash::parse(&"0".repeat(64)).expect("64 digits");
                let spec = self.transcribe_spec(
                    voice.as_ref().unwrap_or(&placeholder),
                    length,
                    &options.language,
                );
                if voice.is_none() || self.finished(&spec)?.is_none() {
                    add(JobKind::Transcribe, &spec);
                }
            }
        }
        if options.music {
            let (spec, _) = self.music_plan(&project.title, &thesis);
            if self.finished(&spec)?.is_none() {
                add(JobKind::Music, &spec);
            }
        }

        let lines: Vec<EstimateLine> = totals
            .into_iter()
            .filter(|(_, count, _)| *count > 0)
            .map(|(kind, count, cost)| EstimateLine { kind, count, cost })
            .collect();
        let total = lines.iter().map(|l| l.cost).sum();
        Ok(EstimateReport {
            lines,
            total,
            seconds,
        })
    }
}
