---
rfc_id: "RFC-EX-004"
schema_version: "1.0.0"
project_id: "proj_example_marathi"
title: "पावसाचे पाणी कसे साठवावे"
topic: "पावसाच्या पाण्याची साठवण"
recipe_ref: "default"
creator_thesis: "छतावर पडणारे पावसाचे पाणी थोड्या व्यवस्थेने वर्षभर उपयोगी पडू शकते."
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
    title: "छतापासून सुरुवात"
    duration_sec: 7
    camera_rig: "default"
    opuscar_style: "documentary_evidence"
    narration: "दरवर्षी पावसाचे पाणी आपल्या छतावर पडते आणि गटारांतून वाहून जाते. थोड्या व्यवस्थेने तेच पाणी वर्षभर कामी येऊ शकते."
    data_callout: "छत हाच पाण्याचा पहिला स्रोत"
  - id: "scene_02"
    title: "पाणी गाळणे"
    duration_sec: 7
    camera_rig: "closeup_85mm"
    opuscar_style: "blueprint_technical"
    narration: "पाईपमधून खाली येणारे पाणी आधी जाळी आणि वाळूच्या थरातून जाते, म्हणजे पाने आणि माती टाकीपर्यंत पोहोचत नाहीत."
    data_callout: null
  - id: "scene_03"
    title: "टाकी किंवा जमिनीत"
    duration_sec: 7.5
    camera_rig: "push_in_35mm"
    opuscar_style: "data_motion"
    narration: "गाळलेले पाणी टाकीत साठवले जाते, किंवा विहीर आणि बोअरवेलजवळ जमिनीत मुरवले जाते, त्यामुळे भूजलाची पातळी टिकून राहते."
    data_callout: "साठवा किंवा जमिनीत मुरवा"
  - id: "scene_04"
    title: "प्रत्येक घराचा वाटा"
    duration_sec: 7
    camera_rig: "low_angle_24mm"
    opuscar_style: "editorial_kinetic"
    narration: "एका घराचे पाणी फार वाटत नाही, पण सगळ्या वसाहतीचे मिळून झाले की उन्हाळ्यात टँकरची गरज कमी होते."
    data_callout: null
---

# पावसाचे पाणी कसे साठवावे

मराठीतील एक उदाहरण. पटकथा आणि टिपा येथे ठेवल्या जातात; कार्यक्रम हा मजकूर जसा आहे तसाच ठेवतो.
