//! Finding the sidecars of `data/sidecars.toml` on this computer, and the limits they run under.

use std::path::{Path, PathBuf};
use std::time::Duration;

use topslate_data::{Data, SidecarEntry, SidecarKind};
use topslate_providers::sidecar::SidecarConfig;
use topslate_sidecar::Limits;

use crate::output::Failure;

/// The memory this computer has, in megabytes, when it can be found out.
fn installed_memory_mb() -> Option<u64> {
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        let kb: u64 = text
            .lines()
            .find(|l| l.starts_with("MemTotal:"))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
        return Some(kb / 1024);
    }
    let output = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    let bytes: u64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .ok()?;
    Some(bytes / (1024 * 1024))
}

/// The limits every sidecar runs under: the data file's, and a share of this computer's memory.
/// When the memory cannot be found out, 4 GB is assumed, so that a large model is refused rather
/// than let run on a machine nothing is known about.
pub(super) fn limits(data: &Data) -> Limits {
    let file = &data.sidecars;
    let installed = installed_memory_mb().unwrap_or(4096);
    Limits {
        start: Duration::from_secs(u64::from(file.start_seconds)),
        floor: Duration::from_secs(u64::from(file.request_floor_seconds)),
        slack: file.slack,
        max_answer_bytes: file.max_answer_bytes as usize,
        memory_available_mb: (installed as f64 * file.memory_share) as u64,
    }
}

/// Where a sidecar's program is: this program for `@topslate`; an absolute path as it is; a bare
/// name in the folder this program is in, then in `extra` (TOPSLATE_SIDECAR_DIR). `None` when it is
/// not there.
fn resolve(command: &str, this_program: &Path, extra: Option<&Path>) -> Option<PathBuf> {
    if command == "@topslate" {
        return Some(this_program.to_path_buf());
    }
    let absolute = Path::new(command);
    if absolute.is_absolute() {
        return absolute.is_file().then(|| absolute.to_path_buf());
    }
    this_program
        .parent()
        .into_iter()
        .chain(extra)
        .map(|folder| folder.join(command))
        .find(|path| path.is_file())
}

fn configured(
    entry: &SidecarEntry,
    data: &Data,
    this_program: &Path,
    extra: Option<&Path>,
    allow_unlisted_model: bool,
) -> Result<SidecarConfig, Failure> {
    let program = resolve(&entry.command, this_program, extra).ok_or_else(|| {
        Failure::Failed(format!(
            "The sidecar `{}` is not installed: its program `{}` was not found. {} Nothing was made and nothing was spent.",
            entry.name, entry.command, entry.install
        ))
    })?;
    Ok(SidecarConfig {
        name: entry.name.clone(),
        program,
        args: entry.args.clone(),
        limits: limits(data),
        seconds_per_audio_minute: entry.seconds_per_audio_minute,
        install: entry.install.clone(),
        known_models: data
            .models
            .models
            .iter()
            .map(|m| m.sha256.clone())
            .collect(),
        allow_unlisted_model,
    })
}

fn this_program() -> Result<PathBuf, Failure> {
    std::env::current_exe()
        .map_err(|e| Failure::Failed(format!("this program cannot find itself: {e}")))
}

fn extra_folder() -> Option<PathBuf> {
    std::env::var_os("TOPSLATE_SIDECAR_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// The folder local model files are kept in: `TOPSLATE_MODELS_DIR`, else
/// `~/Library/Application Support/TopSlate/models`.
pub(super) fn models_folder() -> PathBuf {
    match std::env::var_os("TOPSLATE_MODELS_DIR").map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => dir,
        _ => std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Library/Application Support/TopSlate/models"),
    }
}

/// The script of the Indic Parler-TTS sidecar, built into the program so the one that runs is always
/// the one that was tested with it.
const PARLER_SCRIPT: &str = include_str!("../../../../tools/parler/sidecar.py");

/// The folder sidecar environments are kept in: `TOPSLATE_SIDECARS_DIR`, else
/// `~/Library/Application Support/TopSlate/sidecars`.
fn sidecars_folder() -> PathBuf {
    match std::env::var_os("TOPSLATE_SIDECARS_DIR").map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => dir,
        _ => std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Library/Application Support/TopSlate/sidecars"),
    }
}

/// Runs the Indic Parler-TTS sidecar: writes its script into its folder, and replaces this process
/// with its Python running it, offline. When that cannot be done, answers every request with why.
pub(super) fn parler(speakers: &[String], known: &[String], data: &Data) {
    use std::os::unix::process::CommandExt;
    let folder = sidecars_folder().join("parler");
    let python = std::env::var_os("TOPSLATE_PARLER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| folder.join(".venv/bin/python"));
    let not_installed = |why: String| {
        topslate_sidecar::standin::refuse_all(&format!(
            "the Indic Parler-TTS voice is not installed ({why}); tools/parler/README.md says how to set it up"
        ));
    };
    let script = folder.join("sidecar.py");
    let current = std::fs::read_to_string(&script).ok();
    if current.as_deref() != Some(PARLER_SCRIPT) {
        let written =
            std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&script, PARLER_SCRIPT));
        if let Err(e) = written {
            return not_installed(format!("its script could not be written: {e}"));
        }
    }
    let description = data.prompts.parler.text.trim().to_string();
    let mut command = std::process::Command::new(&python);
    command
        .arg(&script)
        .arg("--model")
        .arg(models_folder().join("indic-parler-tts"))
        .arg("--description")
        .arg(description)
        .env("HF_HOME", folder.join("hf"))
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1")
        .env("HF_HUB_DISABLE_TELEMETRY", "1");
    for speaker in speakers {
        command.arg("--speaker").arg(speaker);
    }
    for names in known {
        command.arg("--known").arg(names);
    }
    // Only returns if the program could not be started.
    let error = command.exec();
    not_installed(format!(
        "{} could not be started: {error}",
        python.display()
    ));
}

/// The whisper.cpp sidecar, with the model file named, and the media helper to make a recording
/// into what `whisper-cli` reads.
pub(super) fn whisper(model: &str) -> topslate_sidecar::whisper::WhisperSidecar {
    // A name only: the file is always in the models folder.
    let name = Path::new(model)
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    topslate_sidecar::whisper::WhisperSidecar {
        program: topslate_sidecar::whisper::find_whisper_cli(
            std::env::var_os("TOPSLATE_WHISPER_CLI").map(PathBuf::from),
        ),
        model: models_folder().join(&name),
        model_name: name,
        convert: Box::new(|from, to| {
            let ffmpeg = topslate_media::Ffmpeg::locate().map_err(|e| e.to_string())?;
            let status = ffmpeg
                .command()
                .arg("-y")
                .arg("-i")
                .arg(from)
                .args(["-vn", "-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le"])
                .arg(to)
                .stdin(std::process::Stdio::null())
                .status()
                .map_err(|e| format!("the media helper could not be started: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("the recording could not be read ({status})"))
            }
        }),
    }
}

/// How to run the sidecar a person named, which must be of this kind.
pub(super) fn config(
    name: &str,
    kind: SidecarKind,
    data: &Data,
    allow_unlisted_model: bool,
) -> Result<SidecarConfig, Failure> {
    let (option, what) = match kind {
        SidecarKind::Speech => ("--voice-provider", "voice"),
        SidecarKind::Transcribe => ("--recogniser", "recogniser"),
    };
    let known = data.sidecars.names(kind).join(", ");
    let entry = data
        .sidecars
        .entry(name)
        .filter(|entry| entry.kind == kind)
        .ok_or_else(|| {
            Failure::Usage(format!(
                "`{name}` is not a {what} sidecar this program knows. For `{option}` the ones in data/sidecars.toml are: {known}; `default` means the provider's own."
            ))
        })?;
    configured(
        entry,
        data,
        &this_program()?,
        extra_folder().as_deref(),
        allow_unlisted_model,
    )
}

/// Every sidecar in the data file with how to run it, or why it cannot be run. For `doctor`.
pub(super) fn all(data: &Data) -> Vec<(SidecarEntry, Result<SidecarConfig, String>)> {
    data.sidecars
        .sidecars
        .iter()
        .map(|entry| {
            let config = this_program()
                .and_then(|exe| configured(entry, data, &exe, extra_folder().as_deref(), false))
                .map_err(|f| f.message());
            (entry.clone(), config)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(command: &str) -> SidecarEntry {
        SidecarEntry {
            name: "hindi-voice".into(),
            kind: SidecarKind::Speech,
            command: command.into(),
            args: vec![],
            seconds_per_audio_minute: 20.0,
            install: "Get it from example.org and put it beside studio.".into(),
        }
    }

    #[test]
    fn a_program_is_found_beside_this_one_then_in_the_extra_folder_and_never_elsewhere() {
        let tmp = tempfile::tempdir().unwrap();
        let (bin, extra) = (tmp.path().join("bin"), tmp.path().join("extra"));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&extra).unwrap();
        let studio = bin.join("topslate");
        std::fs::write(&studio, "").unwrap();
        assert_eq!(resolve("@topslate", &studio, None), Some(studio.clone()));
        // Not there at all, even though a program of that name is on the PATH of any computer.
        assert_eq!(resolve("ls", &studio, Some(&extra)), None);
        std::fs::write(extra.join("voice"), "").unwrap();
        assert_eq!(
            resolve("voice", &studio, Some(&extra)),
            Some(extra.join("voice"))
        );
        assert_eq!(resolve("voice", &studio, None), None);
        std::fs::write(bin.join("voice"), "").unwrap();
        assert_eq!(
            resolve("voice", &studio, Some(&extra)),
            Some(bin.join("voice"))
        );
        let absolute = extra.join("voice");
        assert_eq!(
            resolve(absolute.to_str().unwrap(), &studio, None),
            Some(absolute)
        );
        assert_eq!(resolve("/no/such/program", &studio, None), None);
    }

    #[test]
    fn a_sidecar_that_is_not_installed_says_what_to_install_and_that_nothing_was_spent() {
        let data = topslate_data::load().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let studio = tmp.path().join("topslate");
        let failure =
            configured(&entry("hindi-voice-sidecar"), &data, &studio, None, false).unwrap_err();
        let said = failure.message();
        assert!(matches!(failure, Failure::Failed(_)), "{said}");
        assert!(
            said.contains("hindi-voice") && said.contains("not installed"),
            "{said}"
        );
        assert!(said.contains("Get it from example.org"), "{said}");
        assert!(said.contains("nothing was spent"), "{said}");
    }

    #[test]
    fn the_limits_are_the_data_files_and_a_share_of_this_computers_memory() {
        let data = topslate_data::load().unwrap();
        let limits = limits(&data);
        assert_eq!(limits.start, Duration::from_secs(120));
        assert_eq!(limits.floor, Duration::from_secs(60));
        assert_eq!(limits.max_answer_bytes, 4_000_000);
        // This computer has memory, and a sidecar may not have all of it.
        let installed = installed_memory_mb().expect("the memory of this computer");
        assert!(installed >= 1024, "{installed}");
        assert_eq!(limits.memory_available_mb, (installed as f64 * 0.6) as u64);
    }
}
