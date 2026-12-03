import test from 'node:test';
import assert from 'node:assert/strict';
import {
  buildWordCuesFromNarration,
  clampEvenDimensions,
  computeCognitiveReadTimeSec,
  FLICKS_PER_SECOND,
  flicksToSeconds,
  formatSmpteTimecode,
  framesToFlicks,
  secondsToFlicks,
} from './flicks';
import { createInitialSeedProject } from './seedProject';
import {
  applyDeleteClipRipple,
  applyMoveClip,
  applySplitAtFlicks,
  applyTrimClip,
  evaluatePublishingCompliance,
  exportOpenTimelineIO,
  getTotalDurationFlicks,
} from './timelineStore';
import { check180DegreeContinuity, evaluateSceneCamerasBaseline } from './directorSim';
import {
  computeMemoryGovernorBudget,
  INITIAL_MODEL_CATALOG,
} from './memoryGovernor';
import {
  cloneExternalWorkflow,
  executeMcpToolCall,
  SAMPLE_N8N_WORKFLOW_JSON,
} from './workflowCloner';
import { AspectRatio, CameraRigId, HardwareTier } from './types';

test('Flicks master clock divides standard frame rates and sample rates with zero remainder', () => {
  for (const rate of [24, 25, 30, 48, 50, 60, 100, 120, 44100, 48000, 96000]) {
    assert.equal(FLICKS_PER_SECOND % rate, 0, `Rate ${rate} must divide FLICKS_PER_SECOND evenly`);
  }
  const twoSec = secondsToFlicks(2.5);
  assert.equal(flicksToSeconds(twoSec), 2.5);
  assert.equal(formatSmpteTimecode(framesToFlicks(25, 24), 24), '00:00:01:01');
});

test('EvenDimensions clamps odd widths and heights for hardware YUV420p encoders', () => {
  assert.deepEqual(clampEvenDimensions(1081, 1921), { width: 1080, height: 1920 });
  assert.deepEqual(clampEvenDimensions(1920, 1080), { width: 1920, height: 1080 });
});

test('Grapheme-safe word cues preserve Indic Devanagari and emoji clusters cleanly', () => {
  const cues = buildWordCuesFromNarration('बैटरी क्षमता 🚀 450 Wh/kg', 4.0);
  assert.ok(cues.length >= 3);
  assert.equal(cues[0].word, 'बैटरी');
  assert.ok(cues[cues.length - 1].endOffsetSec <= 4.0);
  assert.ok(computeCognitiveReadTimeSec('Short line') >= 1.8);
});

test('Timeline split, trim, reorder, and ripple delete preserve contiguous Flicks invariants', () => {
  const initial = createInitialSeedProject();
  const initialTotal = getTotalDurationFlicks(initial);
  assert.equal(initial.clips.length, 4);

  // Split inside first 5.5s clip at 2.6s
  const splitResult = applySplitAtFlicks(initial, secondsToFlicks(2.6));
  assert.equal(splitResult.splitSucceeded, true);
  assert.equal(splitResult.next.clips.length, 5);
  assert.equal(getTotalDurationFlicks(splitResult.next), initialTotal);
  assert.equal(splitResult.next.videoRevision, initial.videoRevision + 1);

  // Verify zero gaps / overlaps
  let expectedStart = 0;
  for (const clip of splitResult.next.clips) {
    assert.equal(clip.startFlicks, expectedStart);
    expectedStart += clip.durationFlicks;
  }

  // Trim +1.0s and ripple delete
  const trimmed = applyTrimClip(splitResult.next, splitResult.next.clips[0].id, 1.0);
  assert.equal(getTotalDurationFlicks(trimmed), initialTotal + secondsToFlicks(1.0));

  const moved = applyMoveClip(trimmed, trimmed.clips[0].id, 'right');
  assert.equal(moved.clips[1].id, trimmed.clips[0].id);

  const deleted = applyDeleteClipRipple(moved, moved.clips[0].id);
  assert.equal(deleted.deleted, true);
  assert.equal(deleted.next.clips.length, 4);

  const otio = exportOpenTimelineIO(deleted.next);
  assert.equal(otio.OTIO_SCHEMA, 'Timeline.1');
});

test('6-camera ShotBench evaluator scores rigs and flags 180-degree eyeline crossings', () => {
  const project = createInitialSeedProject();
  const ranked = evaluateSceneCamerasBaseline(
    project.clips[1],
    project.clips[0],
    project.clips[2]
  );
  assert.equal(ranked.length, 6);
  assert.ok(ranked[0].overallScore >= ranked[5].overallScore);
  assert.equal(ranked[0].dimensions.length, 8);

  // DutchTension28 has right-to-left eyeline while clip[0] is left-to-right -> must flag 180° axis cross
  const continuity = check180DegreeContinuity(
    project.clips[0],
    CameraRigId.DutchTension28,
    project.clips[2]
  );
  assert.equal(continuity.ok, false);
});

test('MemoryGovernor enforces sequential VRAM ceiling and triggers cloud burst on low-VRAM tiers', () => {
  const tier1Budget = computeMemoryGovernorBudget(HardwareTier.Tier1EntryGpu, INITIAL_MODEL_CATALOG);
  assert.ok(tier1Budget.sequentialPeakVramGb <= tier1Budget.governorCeilingGb);
  assert.equal(tier1Budget.cloudFallbackTriggered, true);
  assert.ok(tier1Budget.savedVramGb > 20);

  const tier3Budget = computeMemoryGovernorBudget(HardwareTier.Tier3CreatorRig, INITIAL_MODEL_CATALOG);
  assert.equal(tier3Budget.fitsLocallyWithoutOom, true);
});

test('2026 SGI compliance classifier detects synthetic provenance and 9:16 HUD safe-zone overlap', () => {
  const project = createInitialSeedProject();
  const unsafeVertical = {
    ...project,
    aspectRatio: AspectRatio.Vertical,
    captionYPercent: 86,
  };
  const report = evaluatePublishingCompliance(unsafeVertical);
  assert.equal(report.requiresSyntheticDisclosure, true);
  assert.equal(report.safeZoneCollision, true);
  assert.equal(report.shortsDurationCompliant, true);
});

test('Workflow cloner scrubs leaked n8n secrets into keyring handles and MCP enforces optimistic locking', () => {
  const cloned = cloneExternalWorkflow(SAMPLE_N8N_WORKFLOW_JSON);
  assert.equal(cloned.valid, true);
  assert.equal(cloned.hasCycle, false);
  assert.equal(cloned.nodes.length, 5);
  assert.ok(cloned.scrubbedCount >= 3);
  assert.ok(
    cloned.nodes.some((n) => n.scrubbedSecrets.some((s) => s.startsWith('secret://keyring_')))
  );

  // MCP stale base_revision conflict test
  const project = { ...createInitialSeedProject(), videoRevision: 5 };
  const conflict = executeMcpToolCall(project, 'timeline.split_at_sec', {
    base_revision: 2,
    timestamp_sec: 2.5,
  });
  assert.equal(conflict.result.ok, false);
  assert.ok(conflict.result.conflictError?.includes('RevisionConflict'));

  // Valid revision succeeds
  const validSplit = executeMcpToolCall(project, 'timeline.split_at_sec', {
    base_revision: 5,
    timestamp_sec: 2.5,
  });
  assert.equal(validSplit.result.ok, true);
  assert.equal(validSplit.nextProject.videoRevision, 6);
});

test('Treadle 5-stage DAG scheduler enforces video.spec.md source-of-truth, suspends at Human Approval, and invalidates on spec edits', async () => {
  const fs = await import('node:fs/promises');
  const rawDiskSpec = await fs.readFile(new URL('../../video.spec.md', import.meta.url), 'utf-8');
  const {
    applyVideoSpecToProject,
    createInitialTreadleRunState,
    parseVideoSpecMd,
    setVideoSpecApprovalInMarkdown,
    stepTreadleSchedulerTick,
    TreadleStageId,
  } = await import('./treadleScheduler');

  const parsedPending = parseVideoSpecMd(rawDiskSpec);
  assert.equal(parsedPending.valid, true);
  assert.equal(parsedPending.approvalStatus, 'pending');
  assert.equal(parsedPending.scenes.length, 4);

  let runState = createInitialTreadleRunState(parsedPending);

  // Tick 1 -> Cron Trigger completes
  const t1 = stepTreadleSchedulerTick(runState, parsedPending);
  assert.equal(t1.outcome, 'advanced');
  assert.equal(t1.activeStage, TreadleStageId.CronTrigger);
  runState = t1.nextState;

  // Tick 2 -> Research completes
  const t2 = stepTreadleSchedulerTick(runState, parsedPending);
  assert.equal(t2.outcome, 'advanced');
  assert.equal(t2.activeStage, TreadleStageId.Research);
  runState = t2.nextState;

  // Tick 3 -> Suspends cleanly at Human Approval because video.spec.md status is pending
  const t3 = stepTreadleSchedulerTick(runState, parsedPending);
  assert.equal(t3.outcome, 'suspended_human_approval');
  assert.equal(t3.activeStage, TreadleStageId.HumanApproval);
  runState = t3.nextState;

  // Sign off human_approval in video.spec.md -> contentDigest stays identical so Research is preserved
  const approvedRaw = setVideoSpecApprovalInMarkdown(rawDiskSpec, true, 'lead@opuscraft.studio');
  const parsedApproved = parseVideoSpecMd(approvedRaw);
  assert.equal(parsedApproved.contentDigest, parsedPending.contentDigest);

  // Tick 4, 5, 6 -> HumanApproval -> Render -> MultiPlatformPublisher complete!
  const t4 = stepTreadleSchedulerTick(runState, parsedApproved);
  assert.equal(t4.activeStage, TreadleStageId.HumanApproval);
  const t5 = stepTreadleSchedulerTick(t4.nextState, parsedApproved);
  assert.equal(t5.activeStage, TreadleStageId.Render);
  const t6 = stepTreadleSchedulerTick(t5.nextState, parsedApproved);
  assert.equal(t6.outcome, 'completed');
  assert.equal(t6.nextState.publishReceipts.length, 3);

  // Mutating creative title in video.spec.md changes contentDigest and invalidates Research..Publisher
  const mutatedRaw = approvedRaw.replace(
    'Why Solid-State Batteries Break the 450 Wh/kg Barrier',
    'Updated RFC Title: Solid-State Manufacturing Yield'
  );
  const parsedMutated = parseVideoSpecMd(mutatedRaw);
  assert.notEqual(parsedMutated.contentDigest, parsedApproved.contentDigest);

  const afterMutate = stepTreadleSchedulerTick(t6.nextState, parsedMutated);
  assert.equal(afterMutate.activeStage, TreadleStageId.Research);

  const syncedProject = applyVideoSpecToProject(createInitialSeedProject(), parsedMutated);
  assert.equal(syncedProject.title, 'Updated RFC Title: Solid-State Manufacturing Yield');
});

test('Foundational app.json recipe validator and 7-dimensional model-radar.json dynamic scoring rank models by hardware & profile', async () => {
  const {
    DEFAULT_APP_RECIPE,
    scoreModelsWithRadar7D,
    validateAppRecipeJson,
  } = await import('./treadleScheduler');

  const recipeCheck = validateAppRecipeJson(JSON.stringify(DEFAULT_APP_RECIPE));
  assert.equal(recipeCheck.valid, true, recipeCheck.errors.join('; '));
  assert.equal(recipeCheck.stageCount, 5);

  const laptopRanking = scoreModelsWithRadar7D(
    'offline_zero_credit_laptop',
    HardwareTier.Tier1EntryGpu
  );
  const cinemaRanking = scoreModelsWithRadar7D(
    'flagship_cinema_master',
    HardwareTier.Tier4Workstation
  );

  assert.ok(laptopRanking.length >= 8);
  assert.ok(laptopRanking[0].compositeScore >= laptopRanking[laptopRanking.length - 1].compositeScore);

  // On Tier 1 (10 GB VRAM -> 8.5 GB ceiling), 20 GB Qwen-Image-2512 exceeds tier fit while on Tier 4 (64 GB) it fits
  const qwenTier1 = laptopRanking.find((m) => m.id === 'qwen_image_2512');
  const qwenTier4 = cinemaRanking.find((m) => m.id === 'qwen_image_2512');
  assert.equal(qwenTier1?.fitsCurrentTier, false);
  assert.equal(qwenTier4?.fitsCurrentTier, true);
  assert.ok((qwenTier4?.compositeScore ?? 0) > (qwenTier1?.compositeScore ?? 0));
});

test('Git-style named snapshots compute accurate structural clip, camera, narration, and duration diffs', async () => {
  const { computeSnapshotDiff, createProjectSnapshot } = await import('./studioOps');
  const baseProject = createInitialSeedProject();
  const snapV1 = createProjectSnapshot(baseProject, 'v1 · Initial Rough Cut');

  // Split clip 0 (+1 clip), change camera on clip 1, and trim +1.5s
  const split = applySplitAtFlicks(baseProject, secondsToFlicks(3.0)).next;
  const trimmed = applyTrimClip(split, split.clips[0].id, 1.5);
  const camEdited = {
    ...trimmed,
    clips: trimmed.clips.map((c, idx) =>
      idx === 2 ? { ...c, cameraRig: CameraRigId.BirdsEye18 } : c
    ),
  };

  const diff = computeSnapshotDiff(snapV1.state, camEdited);
  assert.ok(diff.addedClips >= 1);
  assert.equal(diff.modifiedCameras, 1);
  assert.equal(diff.deltaDurationSec, 1.5);
  assert.ok(diff.summary.includes('+1.5s'));
});

test('Accessibility WebVTT, SRT, WCAG 1.2.5 Audio Descriptions, Cinema Shot Packet, and Companion Guide exports format cleanly', async () => {
  const {
    compileCinemaShotPacket,
    exportAudioDescriptionTrackVtt,
    exportCompanionStudyGuideMd,
    exportSrtCaptions,
    exportWebVttCaptions,
  } = await import('./studioOps');

  const project = createInitialSeedProject();
  const vtt = exportWebVttCaptions(project);
  assert.ok(vtt.startsWith('WEBVTT\n'));
  assert.ok(vtt.includes('00:00:00.000 --> 00:00:06.500'));

  const srt = exportSrtCaptions(project);
  assert.ok(srt.includes('00:00:00,000 --> 00:00:06,500'));

  const adVtt = exportAudioDescriptionTrackVtt(project);
  assert.ok(adVtt.includes('Kind: descriptions'));
  assert.ok(adVtt.includes('On-screen metric reads'));

  const packet = compileCinemaShotPacket(
    project.clips[0],
    CameraRigId.DutchTension28,
    AspectRatio.Landscape
  );
  assert.equal(packet.focalLengthMm, 28);
  assert.ok(packet.compiledPrompt.includes('Dutch tension roll'));

  const guide = exportCompanionStudyGuideMd(project);
  assert.ok(guide.includes('## Verified Primary Sources (CREDITS)'));
});

test('All studio app.json recipes pass schema invariants and sequential VRAM stage waterfall respects 85% ceiling', async () => {
  const { computeVramStageWaterfall, STUDIO_RECIPE_LIBRARY } = await import('./studioOps');
  const { validateAppRecipeJson } = await import('./treadleScheduler');

  assert.equal(STUDIO_RECIPE_LIBRARY.length, 3);
  for (const recipe of STUDIO_RECIPE_LIBRARY) {
    const check = validateAppRecipeJson(JSON.stringify(recipe.rawObject));
    assert.equal(check.valid, true, `Recipe ${recipe.recipeId} failed: ${check.errors.join(', ')}`);
  }

  const tier1Waterfall = computeVramStageWaterfall(HardwareTier.Tier1EntryGpu);
  const tier4Waterfall = computeVramStageWaterfall(HardwareTier.Tier4Workstation);
  // Tier 1 (8.5 GB ceiling): Parakeet 2 GB fits locally, 16 GB SeedVR2 bursts to cloud
  assert.equal(tier1Waterfall[0].fitsCeiling, true);
  assert.equal(tier1Waterfall[3].fitsCeiling, false);
  assert.equal(tier1Waterfall[3].executionTarget, 'Cloud Burst Proxy');
  // Tier 4 (54.4 GB ceiling): All stages run locally
  assert.ok(tier4Waterfall.every((s) => s.fitsCeiling));
});

test('Canonical root app.json, RFC video.spec.md template, and 7D multimodal model-radar.json validate cleanly with unique catalog IDs', async () => {
  const fs = await import('node:fs/promises');
  const {
    parseVideoSpecMd,
    scoreModelsWithRadar7D,
    validateAppRecipeJson,
  } = await import('./treadleScheduler');

  const rootAppJson = await fs.readFile(new URL('../../app.json', import.meta.url), 'utf-8');
  const rootCheck = validateAppRecipeJson(rootAppJson);
  assert.equal(rootCheck.valid, true, rootCheck.errors.join('; '));
  assert.equal(rootCheck.stageCount, 5);

  const rfcTemplateMd = await fs.readFile(
    new URL('../../specs/templates/video.spec.md', import.meta.url),
    'utf-8'
  );
  const parsedTemplate = parseVideoSpecMd(rfcTemplateMd);
  assert.equal(parsedTemplate.valid, true, parsedTemplate.error);
  assert.ok(parsedTemplate.scenes.length >= 3);

  // Verify zero duplicate IDs in INITIAL_MODEL_CATALOG
  const uniqueIds = new Set(INITIAL_MODEL_CATALOG.map((m) => m.id));
  assert.equal(uniqueIds.size, INITIAL_MODEL_CATALOG.length);

  // Verify 7D scoring covers all 13 models including Nano Banana 2.1, Omni 1.2 Flash, Lyria 3, and Gemini 3.5 Transcribe
  const scored = scoreModelsWithRadar7D('hybrid_prosumer_16gb', HardwareTier.Tier2Prosumer);
  assert.equal(scored.length, 13);
  for (const requiredId of [
    'gemini_nano_banana_2_1',
    'gemini_omni_1_2_flash',
    'lyria_3_pro_preview',
    'gemini_3_5_transcribe',
  ]) {
    assert.ok(
      scored.some((m) => m.id === requiredId),
      `Expected ${requiredId} in 7D model-radar.json catalog`
    );
  }
});

test('Premiere Pro Rolling Edit preserves total sequence Flicks, Paper-Edit strips verbal fillers, and SMPTE markers stay sorted', async () => {
  const {
    addSequenceMarker,
    applyRollTrim,
    cleanTranscriptFillerWords,
    removeSequenceMarker,
  } = await import('./timelineStore');

  const initial = createInitialSeedProject();
  const initialTotal = getTotalDurationFlicks(initial);
  const clip0Before = initial.clips[0].durationFlicks;
  const clip1Before = initial.clips[1].durationFlicks;

  const rolled = applyRollTrim(initial, initial.clips[0].id, 0.4);
  assert.equal(rolled.rolled, true);
  assert.equal(getTotalDurationFlicks(rolled.next), initialTotal);
  assert.equal(rolled.next.clips[0].durationFlicks, clip0Before + secondsToFlicks(0.4));
  assert.equal(rolled.next.clips[1].durationFlicks, clip1Before - secondsToFlicks(0.4));

  // Inject verbal fillers and verify Paper-Edit cleaner removes them & reflows contiguously
  const withFillers = {
    ...initial,
    clips: initial.clips.map((c, i) =>
      i === 0
        ? {
            ...c,
            narration: 'Um, basically solid-state cells, you know, hit 450 Wh/kg.',
          }
        : c
    ),
  };
  const cleaned = cleanTranscriptFillerWords(withFillers);
  assert.ok(cleaned.removedCount >= 3);
  assert.ok(!/\b(um|basically|you know)\b/i.test(cleaned.next.clips[0].narration));
  assert.ok(cleaned.next.clips[0].durationFlicks < withFillers.clips[0].durationFlicks);

  // Verify markers sort chronologically by timeFlicks
  const m1 = addSequenceMarker(initial, secondsToFlicks(8.0), 'Midpoint Chart', 'chapter');
  const m2 = addSequenceMarker(m1, secondsToFlicks(1.5), 'VVSA Hook Beat', 'hook');
  assert.equal(m2.markers?.length, 2);
  assert.equal(m2.markers?.[0].label, 'VVSA Hook Beat');
  assert.equal(m2.markers?.[1].label, 'Midpoint Chart');

  const m3 = removeSequenceMarker(m2, m2.markers![0].id);
  assert.equal(m3.markers?.length, 1);
});

test('Analytical Remotion-compatible spring() solver is stateless, starts at zero, and settles smoothly to 1.0', async () => {
  const { evaluateSpringPhysics } = await import('./motionSkillsAndCraft');

  assert.equal(evaluateSpringPhysics(0, 24, { stiffness: 160, damping: 16 }), 0);
  const midSpring = evaluateSpringPhysics(6, 24, { stiffness: 160, damping: 14 });
  assert.ok(midSpring > 0.5 && midSpring <= 1.25);

  const settled = evaluateSpringPhysics(48, 24, { stiffness: 160, damping: 16 });
  assert.ok(Math.abs(settled - 1.0) < 0.02, `Expected settled spring near 1.0, got ${settled}`);
});

test('Premiere FCPXML v1.10, CMX 3600 EDL, Remotion Composition TSX, Claude beats.json, and SKILL.md export cleanly', async () => {
  const {
    exportBeatsJsonContract,
    exportClaudeVideoSkillMd,
    exportCmx3600Edl,
    exportPremiereFcpxml,
    exportRemotionCompositionTsx,
  } = await import('./motionSkillsAndCraft');

  const project = createInitialSeedProject();
  const fcpxml = exportPremiereFcpxml(project);
  assert.ok(fcpxml.includes('<fcpxml version="1.10">'));
  assert.ok(fcpxml.includes('frameDuration="1/24s"'));

  const edl = exportCmx3600Edl(project);
  assert.ok(edl.includes('FCM: NON-DROP FRAME'));
  assert.ok(edl.includes('001  AX       V     C'));

  const remotionTsx = exportRemotionCompositionTsx(project);
  assert.ok(remotionTsx.includes("from 'remotion'"));
  assert.ok(remotionTsx.includes('<Composition'));

  const beats = exportBeatsJsonContract(project) as { beats: unknown[] };
  assert.equal(beats.beats.length, project.clips.length);

  const skillMd = exportClaudeVideoSkillMd(project);
  assert.ok(skillMd.includes('name: opuscraft-video-motion-skill'));
});

test('6-Agent /swarm fanout lifts VVSA Hook & Loop scores, binds motion/color/SFX layers, pins markers, and builds MonetizationKit', async () => {
  const { runAutonomousSwarmFanout } = await import('./swarmOrchestrator');

  const initial = createInitialSeedProject();
  const res = runAutonomousSwarmFanout(initial);

  assert.equal(res.agentReports.length, 6);
  assert.ok(res.afterAudit.vvsaHookScore >= res.beforeAudit.vvsaHookScore);
  assert.ok(res.afterAudit.seamlessLoopScore > res.beforeAudit.seamlessLoopScore);
  assert.ok(res.afterAudit.overallRetentionScore > res.beforeAudit.overallRetentionScore);
  assert.ok(Boolean(res.nextProject.monetization?.leadMagnetTitle));
  assert.ok((res.nextProject.monetization?.leadMagnetOutline.length ?? 0) >= 4);
  assert.equal(res.nextProject.markers?.length, 3);
  assert.ok(res.nextProject.clips.every((c) => Boolean(c.motionSkill) && Boolean(c.colorLut)));
});

test('ArtCraft Rust creative suite bridge generates synchronized CLI and MCP stdio specs for all 6 apps', async () => {
  const { buildArtCraftSuiteBridge } = await import('./motionSkillsAndCraft');

  const project = { ...createInitialSeedProject(), videoRevision: 9 };
  const suite = buildArtCraftSuiteBridge(project);
  assert.equal(suite.length, 6);
  assert.deepEqual(
    suite.map((a) => a.appId),
    ['filmcraft', 'soundcraft', 'effectcraft', 'photocraft', 'vectorcraft', 'wordcraft']
  );
  assert.ok(suite[0].cliCommand.includes('--base-rev 9'));
  assert.ok(suite[0].mcpServerCmd.includes('mcp --stdio'));
});

