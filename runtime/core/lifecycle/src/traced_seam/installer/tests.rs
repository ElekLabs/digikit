use super::*;

/// One code for each error, written as a `match`: a new variant stops this from compiling until it has a code in `status_of`.
fn expected(e: InstallError) -> i32 {
    match e {
        InstallError::TableFull => 1001,
        InstallError::OwnerOutOfRange => 1002,
        InstallError::AlreadyInstalled => 1003,
        InstallError::Partial => 1004,
        InstallError::Backend(s) => s,
        InstallError::Busy { .. } => E_BUSY,
    }
}

#[test]
fn status_of_covers_every_error() {
    for e in [
        InstallError::TableFull,
        InstallError::OwnerOutOfRange,
        InstallError::AlreadyInstalled,
        InstallError::Partial,
        InstallError::Backend(-7),
        InstallError::Busy { task: Some(1) },
    ] {
        assert_eq!(status_of(&Err(e)), expected(e));
    }
    assert_eq!(status_of(&Ok(())), 0);
}
