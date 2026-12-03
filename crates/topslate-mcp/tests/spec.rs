//! Reading and writing a project's spec file, and nothing else.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use topslate_mcp::spec::{read, write};
use topslate_mcp::{CallError, MAX_SPEC_BYTES, Roots};
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

struct Setup {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    project: PathBuf,
    roots: Roots,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let root = base.join("work");
    let project = root.join("batteries.topslate");
    fs::create_dir_all(&root).unwrap();
    ProjectStore::create(&project, &VideoSpec::parse(SPEC).unwrap()).unwrap();
    let roots = Roots::new(&[root]).unwrap();
    Setup {
        _tmp: tmp,
        base,
        project,
        roots,
    }
}

fn spec_path(s: &Setup) -> PathBuf {
    s.project.join("video.spec.md")
}

fn leftovers(s: &Setup) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(&s.project)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.') || n.ends_with(".writing") || n.contains("tmp"))
        .collect();
    names.sort();
    names
}

#[test]
fn the_spec_is_read_as_it_is_on_disk() {
    let s = setup();
    let project = s.roots.project("batteries.topslate").unwrap();
    assert_eq!(
        read(&s.roots, &project).unwrap(),
        fs::read_to_string(spec_path(&s)).unwrap()
    );
}

#[test]
fn a_valid_spec_is_written_whole_and_leaves_nothing_behind() {
    let s = setup();
    let project = s.roots.project("batteries.topslate").unwrap();
    let edited = SPEC.replacen(
        "Conventional liquid electrolytes",
        "Ordinary liquid electrolytes",
        1,
    );
    assert_ne!(edited, SPEC);
    let before = leftovers(&s);
    write(&s.roots, &project, &edited).unwrap();
    assert_eq!(fs::read_to_string(spec_path(&s)).unwrap(), edited);
    assert_eq!(leftovers(&s), before, "a temporary file was left behind");
}

#[test]
fn text_that_is_not_a_spec_is_refused_and_the_file_is_untouched() {
    let s = setup();
    let project = s.roots.project("batteries.topslate").unwrap();
    let before = fs::read(spec_path(&s)).unwrap();
    for bad in [
        "",
        "not a spec at all",
        "---\nrfc_id: 1\n---\n",
        &SPEC[..SPEC.len() / 2],
    ] {
        let error = write(&s.roots, &project, bad).unwrap_err();
        assert!(matches!(error, CallError::Refused(_)), "{bad:?}: {error:?}");
        assert_eq!(fs::read(spec_path(&s)).unwrap(), before);
    }
    assert!(leftovers(&s).is_empty() || leftovers(&s).iter().all(|n| !n.contains("writing")));
}

#[test]
fn a_spec_over_the_size_limit_is_refused_whole() {
    let s = setup();
    let project = s.roots.project("batteries.topslate").unwrap();
    let before = fs::read(spec_path(&s)).unwrap();
    let huge = format!("{SPEC}\n{}", "x".repeat(MAX_SPEC_BYTES));
    assert!(matches!(
        write(&s.roots, &project, &huge).unwrap_err(),
        CallError::Refused(_)
    ));
    assert_eq!(fs::read(spec_path(&s)).unwrap(), before);
}

#[test]
fn a_spec_file_that_is_a_link_to_a_file_outside_the_project_is_neither_read_nor_replaced() {
    let s = setup();
    let project = s.roots.project("batteries.topslate").unwrap();
    let private = s.base.join("notes.txt");
    fs::write(&private, "private notes").unwrap();
    fs::remove_file(spec_path(&s)).unwrap();
    symlink(&private, spec_path(&s)).unwrap();
    assert!(read(&s.roots, &project).is_err());
    assert!(write(&s.roots, &project, SPEC).is_err());
    assert_eq!(fs::read_to_string(&private).unwrap(), "private notes");
}

#[test]
fn a_project_swapped_for_a_link_is_neither_read_nor_written() {
    let s = setup();
    let project = s.roots.project("batteries.topslate").unwrap();
    let outside = s.base.join("secret.topslate");
    ProjectStore::create(&outside, &VideoSpec::parse(SPEC).unwrap()).unwrap();
    let secret_before = fs::read(outside.join("video.spec.md")).unwrap();
    fs::rename(&s.project, s.project.with_file_name("moved.topslate")).unwrap();
    symlink(&outside, &s.project).unwrap();
    assert!(read(&s.roots, &project).is_err());
    let edited = SPEC.replacen("Conventional", "Ordinary", 1);
    assert!(write(&s.roots, &project, &edited).is_err());
    assert_eq!(
        fs::read(outside.join("video.spec.md")).unwrap(),
        secret_before
    );
}

#[test]
fn a_link_left_at_the_temporary_name_is_not_followed_out_of_the_folder() {
    let s = setup();
    let project = s.roots.project("batteries.topslate").unwrap();
    // Something with write access to the project folder plants a link where the write will go.
    let outside = s.base.join("not-yours.txt");
    fs::write(&outside, "precious").unwrap();
    symlink(&outside, s.project.join(".video.spec.md.writing")).unwrap();
    let edited = SPEC.replacen("Conventional liquid", "Ordinary liquid", 1);
    // The write may succeed or be refused; either way the file outside is untouched, and a good
    // write replaces the spec itself.
    let result = write(&s.roots, &project, &edited);
    assert_eq!(fs::read_to_string(&outside).unwrap(), "precious");
    if result.is_ok() {
        assert_eq!(fs::read_to_string(spec_path(&s)).unwrap(), edited);
    } else {
        assert_eq!(fs::read_to_string(spec_path(&s)).unwrap(), SPEC);
    }
}
