use super::*;
use dkrt_sdk::*;

#[test]
fn every_error_has_the_status_a_service_is_told() {
    let all = [
        (TableError::BadDesc, E_TABLE),
        (TableError::DuplicateName, E_TABLE),
        (TableError::Missing, E_MISSING),
        (TableError::Full, E_TABLE_FULL),
        (TableError::Exists, E_EXISTS),
        (TableError::Busy, E_BUSY),
        (TableError::Range, E_RANGE),
        (TableError::NotLive, E_NOT_FOUND),
        (TableError::Size, E_RANGE),
        (TableError::Column, E_RANGE),
        (TableError::Write, E_TABLE),
        (TableError::PtrRange, E_PTR_RANGE),
        (TableError::Context, E_CONTEXT),
    ];
    assert_eq!(all.len(), STATUS.len(), "a new error needs a status");
    for (e, status) in all {
        assert_eq!(e.status(), status, "{e:?}");
    }
}
