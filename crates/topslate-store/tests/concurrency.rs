mod common;

use common::{fresh, trim};
use topslate_core::Flicks;
use topslate_store::{ProjectStore, StoreError};

#[test]
fn second_writer_with_a_stale_revision_is_refused() {
    let (_tmp, dir, mut a) = fresh();
    let mut b = ProjectStore::open(&dir).unwrap();
    a.apply(trim(700), 0).unwrap();
    let err = b.apply(trim(300), 0).unwrap_err();
    assert!(matches!(
        err,
        StoreError::StaleRevision {
            expected: 0,
            actual: 1
        }
    ));
    b.reload().unwrap();
    assert_eq!(b.revision(), 1);
    b.apply(trim(300), 1).unwrap();
    a.reload().unwrap();
    assert_eq!(
        a.project().sequence.scenes[0].duration,
        Flicks::from_millis(7_000)
    );
}

#[test]
fn a_stale_store_cannot_undo_over_someone_elses_edit() {
    let (_tmp, dir, mut a) = fresh();
    a.apply(trim(700), 0).unwrap();
    let mut b = ProjectStore::open(&dir).unwrap();
    a.apply(trim(300), 1).unwrap();
    assert!(matches!(b.undo(), Err(StoreError::StaleRevision { .. })));
}
