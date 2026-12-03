//! The time a save may take with a checkpoint: the quit has one deadline over the read, the checkpoint and stopping a late job, and
//! a Save waits for a late checkpoint to be stopped so the card and the document agree.
use super::*;
use crate::workspace::{resume::Patience, working_card::Controller};
use digi_control::proto::{RpcError, RpcResult, code};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use super::tests::{Card, controller_checkpoint, fixture};

/// A controller that answers from a script: `hang` methods wait out their limit and time out, as a controller that is busy would.
#[derive(Default)]
struct Scripted {
    hang: &'static [&'static str],
    fail: &'static [&'static str],
    calls: RefCell<Vec<(String, Option<Duration>)>>,
}

impl Scripted {
    fn limit_of(&self, method: &str) -> Option<Duration> {
        self.calls
            .borrow()
            .iter()
            .find(|(m, _)| m == method)
            .and_then(|(_, limit)| *limit)
    }
}

impl Controller for Scripted {
    fn call_within(&self, method: &str, params: Value, limit: Option<Duration>) -> RpcResult {
        self.calls.borrow_mut().push((method.into(), limit));
        if self.hang.contains(&method) {
            std::thread::sleep(limit.expect("a call that can hang is given a limit"));
            return Err(RpcError::new(code::TIMEOUT, format!("{method} timed out")));
        }
        if self.fail.contains(&method) {
            return Err(RpcError::new(code::GUEST_FAULT, format!("{method} failed")));
        }
        match method {
            "card.overlay" => {
                fs::write(params["path"].as_str().unwrap(), [1, 2, 3]).unwrap();
                Ok(
                    json!({"syx_sha256": "1".repeat(64), "base_sha256": "0".repeat(64), "dsp_enabled": true}),
                )
            }
            "checkpoint" => Ok(json!({"resume": "t", "main": "m", "core": "c"})),
            _ => Ok(json!({"cancelled": null})),
        }
    }
}

const QUIT: Patience = Patience {
    total: Duration::from_secs(1),
    reserve: Duration::from_millis(500),
    grace: Duration::ZERO,
};

fn saved_overlay(saved: &OpenWorkspace) -> Vec<u8> {
    fs::read(saved.document.overlay(&saved.root).unwrap().unwrap()).unwrap()
}

#[test]
fn a_quit_with_a_hanging_checkpoint_and_a_hanging_cancel_ends_by_its_deadline_with_the_overlay_saved()
 {
    let folder = fixture();
    let card = Scripted {
        hang: &["checkpoint", "job.cancel"],
        ..Default::default()
    };
    let started = Instant::now();
    let saved = save_resumable(
        &card,
        folder.path(),
        Some(Path::new("live")),
        "",
        Some(QUIT),
    )
    .unwrap();
    assert!(
        started.elapsed() < QUIT.total,
        "the quit ends by its deadline, overlay written, took {:?}",
        started.elapsed()
    );
    assert_eq!(
        saved_overlay(&saved),
        [1, 2, 3],
        "the overlay read first is saved"
    );
    assert!(saved.document.resume().is_none());
    assert!(
        card.limit_of("job.cancel").unwrap() <= Duration::from_millis(50),
        "at quit the late job is told to stop without waiting for it"
    );
}

#[test]
fn a_quit_bounds_the_read_of_the_card_by_the_same_deadline() {
    let folder = fixture();
    let card = Scripted {
        hang: &["card.overlay"],
        ..Default::default()
    };
    let started = Instant::now();
    assert!(
        save_resumable(
            &card,
            folder.path(),
            Some(Path::new("live")),
            "",
            Some(QUIT)
        )
        .is_err()
    );
    assert!(started.elapsed() < QUIT.total);
    assert!(
        card.limit_of("card.overlay").unwrap() <= QUIT.total - QUIT.reserve,
        "the read is given what the deadline has"
    );
    assert!(
        !card.calls.borrow().iter().any(|(m, _)| m == "checkpoint"),
        "no checkpoint is asked of a card that could not be read"
    );
}

#[test]
fn a_save_waits_for_a_late_checkpoint_to_be_stopped_and_the_card_stops_naming_it() {
    let folder = fixture();
    let workspace = open(folder.path()).unwrap();
    let (mount_dir, image) = mount(&workspace).unwrap();
    // an earlier checkpoint names the card, and the late one rewrote the token meanwhile
    fs::write(mount_dir.path().join(RESUME_KEY), "late-token").unwrap();
    let patience = Patience {
        total: Duration::from_millis(200),
        reserve: Duration::ZERO,
        grace: Duration::from_secs(5),
    };
    let card = Scripted {
        hang: &["checkpoint"],
        ..Default::default()
    };
    let saved = save_resumable(&card, folder.path(), Some(&image), "", Some(patience)).unwrap();
    assert!(
        card.limit_of("job.cancel").unwrap() > Duration::from_secs(4),
        "a Save gives the stop the grace after the deadline"
    );
    assert!(
        !mount_dir.path().join(RESUME_KEY).exists(),
        "the live card no longer names a checkpoint the document does not hold"
    );
    assert!(saved.document.resume().is_none());
    assert_eq!(saved_overlay(&saved), [1, 2, 3]);
}

#[test]
fn a_failed_checkpoint_still_writes_the_overlay_and_leaves_the_card_as_it_is() {
    let folder = fixture();
    let workspace = open(folder.path()).unwrap();
    let (mount_dir, image) = mount(&workspace).unwrap();
    fs::write(mount_dir.path().join(RESUME_KEY), "earlier").unwrap();
    let card = Scripted {
        fail: &["checkpoint"],
        ..Default::default()
    };
    let saved = save_resumable(&card, folder.path(), Some(&image), "", Some(QUIT)).unwrap();
    assert_eq!(saved_overlay(&saved), [1, 2, 3]);
    assert!(saved.document.resume().is_none());
    assert!(
        mount_dir.path().join(RESUME_KEY).exists(),
        "an answer says the job ended: nothing wrote meanwhile"
    );
    assert!(
        card.calls.borrow().iter().all(|(m, _)| m != "job.cancel"),
        "nothing is cancelled for a checkpoint that answered"
    );
}

#[test]
fn an_autosave_of_an_unchanged_overlay_keeps_the_checkpoint_valid() {
    let folder = fixture();
    let identity = RefCell::new(String::new());
    let working = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let workspace = open(folder.path()).unwrap();
    let (mount_dir, image) = mount(&workspace).unwrap();
    let mount_path = mount_dir.path().to_path_buf();
    *working.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(&mount_path, &[1, 2, 3], &identity))
    }));
    let checkpointed =
        save_resumable(&working, folder.path(), Some(&image), "", Some(QUIT)).unwrap();
    assert!(checkpointed.document.live_resume().is_some());
    let autosaved = save(&working, folder.path(), Some(&image), "").unwrap();
    assert_eq!(
        autosaved.document.checkpoint(),
        checkpointed.document.checkpoint()
    );
    assert!(
        autosaved.document.live_resume().is_some(),
        "the same overlay is the same card"
    );
}

#[test]
fn a_save_never_hashes_the_base_card_only_an_open_does() {
    let folder = fixture();
    let card = Scripted::default();
    let saved = save_resumable(
        &card,
        folder.path(),
        Some(Path::new("live")),
        "",
        Some(QUIT),
    )
    .unwrap();
    assert!(
        saved.document.base_sha256().is_none(),
        "a document from before the field is left as it is by a save"
    );
    assert!(
        open(folder.path())
            .unwrap()
            .document
            .base_sha256()
            .is_some()
    );
}
