//! What an open does with a saved running state whose pair is nowhere to be found (a folder that lost its snapshot files): the document
//! is returned without it and `checkpoint_dropped` says so, so the next start is cold and the next persist does not refuse a pair it
//! cannot copy. The running state is machine state: dropping it is not an edit of the user's. Nothing is written.
use super::{blob::Blob, bundle::OpenWorkspace, working::Places};

pub(super) fn settle(opened: &mut OpenWorkspace, places: &Places) {
    let Ok(emulator) = opened.document.emulator_mut() else {
        return;
    };
    let Some(token) = emulator.resume().map(|r| r.token().to_string()) else {
        return;
    };
    let blob = Blob::Snapshot(token);
    if places.search().iter().any(|at| at.has(&blob)) {
        return;
    }
    emulator.drop_resume();
    opened.checkpoint_dropped = true;
}

#[cfg(test)]
mod tests;
