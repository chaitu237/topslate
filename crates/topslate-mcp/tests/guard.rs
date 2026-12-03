//! The folders an agent may reach. Every refusal here is a way out of the roots.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use topslate_mcp::{GuardError, Roots};
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

/// A real project folder, made by the real store.
fn project_at(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    ProjectStore::create(path, &VideoSpec::parse(SPEC).unwrap()).unwrap();
}

struct Setup {
    _tmp: tempfile::TempDir,
    /// The folder the agent may use.
    root: PathBuf,
    /// A project inside the root.
    inside: PathBuf,
    /// A project beside the root, which the agent may not reach.
    outside: PathBuf,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let root = base.join("work");
    let inside = root.join("clips").join("batteries.topslate");
    let outside = base.join("private").join("secret.topslate");
    project_at(&inside);
    project_at(&outside);
    Setup {
        _tmp: tmp,
        root,
        inside,
        outside,
    }
}

fn refused(result: Result<topslate_mcp::Project, GuardError>) -> GuardError {
    match result {
        Err(e) => e,
        Ok(project) => panic!("accepted {}", project.path().display()),
    }
}

#[test]
fn a_project_inside_the_root_is_accepted_by_a_relative_or_an_absolute_path() {
    let s = setup();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    let relative = roots.project("clips/batteries.topslate").unwrap();
    assert_eq!(relative.path(), s.inside);
    let absolute = roots.project(s.inside.to_str().unwrap()).unwrap();
    assert_eq!(absolute.path(), s.inside);
}

#[test]
fn a_path_that_climbs_out_with_dot_dot_is_refused() {
    let s = setup();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    refused(roots.project("../private/secret.topslate"));
    refused(roots.project("clips/../../private/secret.topslate"));
}

#[test]
fn an_absolute_path_outside_the_root_is_refused() {
    let s = setup();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    refused(roots.project(s.outside.to_str().unwrap()));
    refused(roots.project("/"));
    refused(roots.project("/etc"));
}

#[test]
fn a_link_inside_the_root_that_points_outside_is_refused() {
    let s = setup();
    let link = s.root.join("shortcut.topslate");
    symlink(&s.outside, &link).unwrap();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    refused(roots.project("shortcut.topslate"));
    // A link to a folder holding the project, one step up the path, is no different.
    let folder = s.root.join("elsewhere");
    symlink(s.outside.parent().unwrap(), &folder).unwrap();
    refused(roots.project("elsewhere/secret.topslate"));
}

#[test]
fn a_folder_whose_name_starts_with_the_roots_name_is_not_inside_it() {
    let s = setup();
    let evil = s
        .root
        .parent()
        .unwrap()
        .join("work-evil")
        .join("p.topslate");
    project_at(&evil);
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    refused(roots.project(evil.to_str().unwrap()));
}

#[test]
fn a_folder_that_is_not_a_project_and_a_path_that_does_not_exist_are_refused() {
    let s = setup();
    fs::create_dir_all(s.root.join("plain")).unwrap();
    fs::write(s.root.join("file.txt"), "x").unwrap();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    refused(roots.project("plain"));
    refused(roots.project("file.txt"));
    refused(roots.project("nothing/here.topslate"));
    refused(roots.project(""));
}

#[test]
fn a_project_swapped_for_a_link_after_the_first_check_is_refused_at_the_second() {
    let s = setup();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    let checked = roots.project("clips/batteries.topslate").unwrap();
    roots.recheck(&checked).unwrap();
    // Between the two checks the project is moved away and a link to another one takes its place.
    fs::rename(&s.inside, s.root.join("clips").join("moved.topslate")).unwrap();
    symlink(&s.outside, &s.inside).unwrap();
    let error = roots.recheck(&checked).unwrap_err();
    assert!(matches!(error, GuardError::Refused(_)), "{error:?}");
}

#[test]
fn several_roots_are_each_good_and_none_or_a_missing_one_is_refused() {
    let s = setup();
    let second = s.outside.parent().unwrap().to_path_buf();
    let roots = Roots::new(&[s.root.clone(), second]).unwrap();
    roots.project("clips/batteries.topslate").unwrap();
    roots.project(s.outside.to_str().unwrap()).unwrap();
    assert!(Roots::new(&[]).is_err());
    assert!(Roots::new(&[s.root.join("does-not-exist")]).is_err());
}

#[test]
fn the_spec_file_must_be_a_file_inside_the_project() {
    let s = setup();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    let project = roots.project("clips/batteries.topslate").unwrap();
    assert_eq!(
        roots.spec_file(&project).unwrap(),
        s.inside.join("video.spec.md")
    );

    // A spec file that is a link to a file outside the project is refused.
    let stolen = s.outside.parent().unwrap().join("notes.txt");
    fs::write(&stolen, "private").unwrap();
    fs::remove_file(s.inside.join("video.spec.md")).unwrap();
    symlink(&stolen, s.inside.join("video.spec.md")).unwrap();
    assert!(roots.spec_file(&project).is_err());
}

#[test]
fn a_refusal_does_not_say_whether_a_path_outside_exists() {
    let s = setup();
    let roots = Roots::new(std::slice::from_ref(&s.root)).unwrap();
    let there = s.outside.to_str().unwrap().to_string();
    let not_there = format!("{there}-that-is-not-there");
    assert!(Path::new(&there).exists() && !Path::new(&not_there).exists());
    let said = |path: &str| {
        refused(roots.project(path))
            .to_string()
            .replace(path, "PATH")
    };
    assert_eq!(said(&there), said(&not_there));
    // The same for a path that climbs out.
    assert_eq!(said("../private"), said("../nothing-here"));
}
