//! Writes a project's cut as an OpenTimelineIO file or a CMX3600 EDL, so it
//! can be finished in another editor. Both are written by hand: OTIO is plain
//! JSON, and an EDL is plain text.

use std::path::PathBuf;

use serde_json::{Value, json};
use topslate_core::{AssetHash, Flicks, Project};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum TimelineError {
    #[error("{0}")]
    Refused(String),
}

/// Where the files a timeline points at are.
pub struct Sources<'a> {
    /// The imported video for a footage scene.
    pub footage: &'a dyn Fn(&AssetHash) -> Option<PathBuf>,
    /// The rendered piece for the made scene at this position, if there is one.
    pub piece: &'a dyn Fn(usize) -> Option<PathBuf>,
}

/// One scene as the timeline needs it: where it starts in the video it plays
/// (in frames; zero for a made piece), how long it is, and where it records.
struct Cut {
    source_in: i64,
    frames: i64,
    record_in: i64,
}

fn cuts(project: &Project) -> Result<Vec<Cut>, TimelineError> {
    let fps = project.fps;
    let mut record = 0;
    let mut out = Vec::new();
    for scene in &project.sequence.scenes {
        // A clip made from a talk starts where a word starts, which is rarely on a frame. It is
        // written at the nearest frame: at most half a frame from where it plays.
        let source_in = scene.footage.as_ref().map_or(0, |footage| {
            let frame = Flicks::from_frames(1, fps).0;
            (footage.source_in.0 + frame / 2).div_euclid(frame)
        });
        let frames = scene.duration.to_frames(fps);
        out.push(Cut {
            source_in,
            frames,
            record_in: record,
        });
        record += frames;
    }
    Ok(out)
}

fn time(frames: i64, rate: f64) -> Value {
    json!({ "OTIO_SCHEMA": "RationalTime.1", "rate": rate, "value": frames as f64 })
}

/// OpenTimelineIO JSON: one video track of clips. Footage clips point at the
/// imported video; a made scene points at its rendered piece, named by file
/// name so the piece can sit beside the timeline file.
pub fn otio(project: &Project, sources: &Sources<'_>) -> Result<String, TimelineError> {
    let rate = project.fps.as_i64() as f64;
    let mut clips = Vec::new();
    for (index, (scene, cut)) in project
        .sequence
        .scenes
        .iter()
        .zip(cuts(project)?)
        .enumerate()
    {
        let (url, name) = match &scene.footage {
            Some(footage) => {
                let path = (sources.footage)(&footage.asset).ok_or_else(|| {
                    TimelineError::Refused(format!(
                        "the video for scene {} is missing from the project.",
                        scene.id
                    ))
                })?;
                (path.to_string_lossy().into_owned(), footage.file.clone())
            }
            None => {
                let path = (sources.piece)(index).ok_or_else(|| {
                    TimelineError::Refused(format!(
                        "scene {} is a made scene and its rendered piece is not written yet.",
                        scene.id
                    ))
                })?;
                let file = path.file_name().map(|n| n.to_string_lossy().into_owned());
                (file.unwrap_or_default(), scene.title.clone())
            }
        };
        clips.push(json!({
            "OTIO_SCHEMA": "Clip.1",
            "name": name,
            "source_range": {
                "OTIO_SCHEMA": "TimeRange.1",
                "duration": time(cut.frames, rate),
                "start_time": time(cut.source_in, rate),
            },
            "media_reference": { "OTIO_SCHEMA": "ExternalReference.1", "target_url": url, "metadata": {} },
            "metadata": { "topslate": {
                "scene": scene.id.to_string(),
                "record_in": cut.record_in,
                "record_out": cut.record_in + cut.frames,
            } },
        }));
    }
    let timeline = json!({
        "OTIO_SCHEMA": "Timeline.1",
        "name": project.title,
        "global_start_time": null,
        "tracks": {
            "OTIO_SCHEMA": "Stack.1",
            "name": "tracks",
            "children": [{
                "OTIO_SCHEMA": "Track.1",
                "name": "Video 1",
                "kind": "Video",
                "children": clips,
                "source_range": null,
                "metadata": {},
            }],
            "metadata": {},
        },
        "metadata": {},
    });
    Ok(serde_json::to_string_pretty(&timeline).expect("a JSON value always serialises") + "\n")
}

/// A CMX3600 EDL. It can say only "this part of that file, here": a made
/// scene has no file to point at, so a project with one is refused.
pub fn edl(project: &Project) -> Result<String, TimelineError> {
    if let Some(scene) = project.sequence.scenes.iter().find(|s| s.footage.is_none()) {
        return Err(TimelineError::Refused(format!(
            "an EDL can only list footage, and scene {} is a made scene. Export OTIO instead, or cut the made scenes out.",
            scene.id
        )));
    }
    let fps = project.fps;
    // Editors expect a sequence to start at one hour.
    let hour = 3_600 * fps.as_i64();
    let code = |frames: i64| Flicks::from_frames(frames, fps).timecode(fps);
    let mut text = format!("TITLE: {}\nFCM: NON-DROP FRAME\n\n", project.title);
    for (n, (scene, cut)) in project
        .sequence
        .scenes
        .iter()
        .zip(cuts(project)?)
        .enumerate()
    {
        let name = scene.footage.as_ref().map_or("", |f| f.file.as_str());
        text += &format!(
            "{:03}  AX       V     C        {} {} {} {}\n* FROM CLIP NAME: {name}\n",
            n + 1,
            code(cut.source_in),
            code(cut.source_in + cut.frames),
            code(hour + cut.record_in),
            code(hour + cut.record_in + cut.frames),
        );
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use topslate_core::testing::seed_project;
    use topslate_core::{AssetHash, Flicks, Footage, Fps};

    fn hash(c: char) -> AssetHash {
        AssetHash::parse(&c.to_string().repeat(64)).unwrap()
    }

    /// Scenes 1, 2 and 4 are footage; scene 3 is made.
    fn mixed(fps: Fps) -> Project {
        let mut p = seed_project();
        p.fps = fps;
        for (i, scene) in p.sequence.scenes.iter_mut().enumerate() {
            let n = fps.as_i64();
            scene.duration = Flicks::from_frames(n * (i as i64 + 2), fps);
            if i != 2 {
                scene.footage = Some(Footage {
                    file: format!("clip{i}.mp4"),
                    asset: hash(char::from(b'a' + i as u8)),
                    source_in: Flicks::from_frames(n * 10 + i as i64, fps),
                    source_length: Flicks::from_frames(n * 600, fps),
                    reframe: vec![],
                });
            }
        }
        p
    }

    fn sources() -> Sources<'static> {
        Sources {
            footage: &|h| Some(PathBuf::from(format!("/media/{h}"))),
            piece: &|i| Some(PathBuf::from(format!("/out/cut.scene-{i}.mp4"))),
        }
    }

    fn time(v: &serde_json::Value) -> i64 {
        assert_eq!(v["OTIO_SCHEMA"], "RationalTime.1");
        v["value"].as_f64().unwrap() as i64
    }

    #[test]
    fn otio_clips_match_the_projects_frames() {
        for fps in [Fps::F24, Fps::F25, Fps::F30] {
            let p = mixed(fps);
            let json: serde_json::Value =
                serde_json::from_str(&otio(&p, &sources()).unwrap()).unwrap();
            assert_eq!(json["OTIO_SCHEMA"], "Timeline.1");
            let track = &json["tracks"]["children"][0];
            assert_eq!(track["kind"], "Video");
            let clips = track["children"].as_array().unwrap();
            assert_eq!(clips.len(), 4);
            let mut record = 0;
            for (i, (clip, scene)) in clips.iter().zip(&p.sequence.scenes).enumerate() {
                let range = &clip["source_range"];
                let frames = scene.duration.to_frames(fps);
                assert_eq!(
                    range["duration"]["rate"].as_f64().unwrap(),
                    fps.as_i64() as f64
                );
                assert_eq!(time(&range["duration"]), frames);
                let start = scene
                    .footage
                    .as_ref()
                    .map_or(0, |f| f.source_in.to_frames(fps));
                assert_eq!(time(&range["start_time"]), start);
                assert_eq!(
                    clip["metadata"]["topslate"]["record_in"].as_i64().unwrap(),
                    record
                );
                record += frames;
                assert_eq!(
                    clip["metadata"]["topslate"]["record_out"].as_i64().unwrap(),
                    record
                );
                let url = clip["media_reference"]["target_url"].as_str().unwrap();
                if i == 2 {
                    assert_eq!(url, "cut.scene-2.mp4");
                } else {
                    assert!(url.starts_with("/media/"), "{url}");
                }
            }
        }
    }

    #[test]
    fn edl_timecodes_at_24_25_and_30() {
        for (fps, n) in [(Fps::F24, 24), (Fps::F25, 25), (Fps::F30, 30)] {
            let mut p = mixed(fps);
            p.sequence.scenes.remove(2);
            let text = edl(&p).unwrap();
            let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("00")).collect();
            assert_eq!(lines.len(), 3, "{text}");
            // Scene 0: source from 10 s + 0 frames, 2 s long; recorded from 01:00:00:00.
            let a = lines[0].split_whitespace().collect::<Vec<_>>();
            assert_eq!(
                a[4..],
                ["00:00:10:00", "00:00:12:00", "01:00:00:00", "01:00:02:00"]
            );
            // Scene 1: source 10 s + 1 frame, 3 s long; recorded from 2 s in.
            let b = lines[1].split_whitespace().collect::<Vec<_>>();
            assert_eq!(
                b[4..],
                ["00:00:10:01", "00:00:13:01", "01:00:02:00", "01:00:05:00"]
            );
            assert!(text.starts_with("TITLE: "));
            assert!(text.contains("FCM: NON-DROP FRAME"));
            assert!(n > 0);
        }
    }

    #[test]
    fn edl_refuses_a_made_scene_and_says_why() {
        let e = edl(&mixed(Fps::F24)).unwrap_err().to_string();
        assert!(e.contains("scene_03") && e.contains("made"), "{e}");
    }

    #[test]
    fn a_clip_that_starts_between_frames_is_written_at_the_nearest_frame() {
        // Clips made from a talk start where a word starts, which is rarely on a frame.
        let fps = Fps::F24;
        let frame = Flicks::from_frames(1, fps).0;
        for (extra, expected) in [(frame * 4 / 10, 240), (frame * 6 / 10, 241)] {
            let mut p = mixed(fps);
            p.sequence.scenes[0].footage.as_mut().unwrap().source_in =
                Flicks(Flicks::from_frames(240, fps).0 + extra);
            let json: serde_json::Value =
                serde_json::from_str(&otio(&p, &sources()).unwrap()).unwrap();
            let clip = &json["tracks"]["children"][0]["children"][0];
            assert_eq!(time(&clip["source_range"]["start_time"]), expected);
        }
    }
}
