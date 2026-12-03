---
rfc_id: "RFC-EX-003"
schema_version: "1.0.0"
project_id: "proj_example_hindi"
title: "बारिश का पानी कैसे बचाएँ"
topic: "बारिश के पानी का संचय"
recipe_ref: "default"
creator_thesis: "छत पर गिरने वाला बारिश का पानी थोड़ी सी व्यवस्था से साल भर के काम आ सकता है।"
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
    title: "छत से शुरुआत"
    duration_sec: 7
    camera_rig: "default"
    opuscar_style: "documentary_evidence"
    narration: "बारिश का पानी हर साल हमारी छतों पर गिरता है और नालियों में बह जाता है। थोड़ी सी व्यवस्था से वही पानी साल भर काम आ सकता है।"
    data_callout: "छत ही पानी का पहला स्रोत"
  - id: "scene_02"
    title: "पानी को छानना"
    duration_sec: 7
    camera_rig: "closeup_85mm"
    opuscar_style: "blueprint_technical"
    narration: "पाइप से उतरता पानी पहले एक जाली और रेत की परत से गुज़रता है, ताकि पत्ते और मिट्टी टंकी तक न पहुँचें।"
    data_callout: null
  - id: "scene_03"
    title: "टंकी या ज़मीन के नीचे"
    duration_sec: 7.5
    camera_rig: "push_in_35mm"
    opuscar_style: "data_motion"
    narration: "छना हुआ पानी टंकी में जमा होता है, या कुएँ और बोरवेल के आसपास ज़मीन में उतारा जाता है, जिससे भूजल का स्तर बना रहता है।"
    data_callout: "जमा करें या ज़मीन में उतारें"
  - id: "scene_04"
    title: "हर घर की कोशिश"
    duration_sec: 7
    camera_rig: "low_angle_24mm"
    opuscar_style: "editorial_kinetic"
    narration: "एक घर का पानी बहुत नहीं लगता, पर पूरे मोहल्ले का जुड़ जाए तो गर्मी में टैंकर की ज़रूरत कम हो जाती है।"
    data_callout: null
---

# बारिश का पानी कैसे बचाएँ

हिंदी में एक उदाहरण। पटकथा और अंश यहीं रखे जाते हैं; कार्यक्रम इस पाठ को जैसा है वैसा ही रखता है।
