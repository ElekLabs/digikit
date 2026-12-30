//! The time a capture may take with a checkpoint: the quit has one deadline over the read, the checkpoint and stopping a late job, and a
//! Save waits for a late checkpoint to be stopped so the card and the document agree.
use super::*;
use crate::workspace::{
    bundle::tests::{Card, controller_checkpoint, document, edited},
    document::Document,
    resume::{Clock, Deadline, Patience, QUIT_PATIENCE},
    working_card::Controller,
};
use digi_control::{
    cards::PRIVATE_CARD_MARKER,
    proto::{RpcError, RpcResult, code},
};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

/// A clock that moves only when a scripted call waits out its limit.
struct Fake {
    base: Instant,
    spent: Cell<Duration>,
}

impl Fake {
    fn new() -> Self {
        Self {
            base: Instant::now(),
            spent: Cell::new(Duration::ZERO),
        }
    }
}

impl Clock for Fake {
    fn now(&self) -> Instant {
        self.base + self.spent.get()
    }
}

/// A controller that answers from a script: `hang` methods wait out their limit and time out, as a controller that is busy would.
#[derive(Default)]
struct Scripted<'a> {
    clock: Option<&'a Fake>,
    hang: &'static [&'static str],
    fail: &'static [&'static str],
    calls: RefCell<Vec<(String, Option<Duration>)>>,
}

impl Scripted<'_> {
    fn limit_of(&self, method: &str) -> Option<Duration> {
        self.calls
            .borrow()
            .iter()
            .find(|(m, _)| m == method)
            .and_then(|(_, limit)| *limit)
    }
}

impl Controller for Scripted<'_> {
    fn call_within(&self, method: &str, params: Value, limit: Option<Duration>) -> RpcResult {
        self.calls.borrow_mut().push((method.into(), limit));
        if self.hang.contains(&method) {
            let limit = limit.expect("a call that can hang is given a limit");
            let clock = self.clock.expect("a call that hangs has a clock to spend");
            clock.spent.set(clock.spent.get() + limit);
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
            "checkpoint" => {
                Ok(json!({"resume": "t", "main": "m", "core": "c", "dir": "/no/such/store"}))
            }
            _ => Ok(json!({"cancelled": null})),
        }
    }
}

const QUIT: Patience = Patience {
    total: Duration::from_secs(1),
    reserve: Duration::from_millis(500),
    grace: Duration::ZERO,
};

fn pin() -> Firmware {
    document().emulator().unwrap().firmware().clone()
}

fn overlay_bytes(captured: &Capture) -> Vec<u8> {
    fs::read(captured.overlay.as_ref().unwrap().file.path()).unwrap()
}

#[test]
fn a_quit_with_a_hanging_checkpoint_and_a_hanging_cancel_ends_by_its_deadline_with_the_overlay_kept()
 {
    let clock = Fake::new();
    let card = Scripted {
        clock: Some(&clock),
        hang: &["checkpoint", "job.cancel"],
        ..Default::default()
    };
    let captured = capture_on(
        &clock,
        &card,
        Path::new("live"),
        Mode::Snapshot,
        &pin(),
        Some(QUIT),
    )
    .unwrap()
    .unwrap();
    assert!(
        clock.spent.get() < QUIT.total,
        "the quit ends by its deadline, took {:?}",
        clock.spent.get()
    );
    assert_eq!(
        overlay_bytes(&captured),
        [1, 2, 3],
        "the overlay read first is kept"
    );
    assert!(captured.snapshot.is_none());
    assert!(
        card.limit_of("job.cancel").unwrap() <= Duration::from_millis(50),
        "at quit the late job is told to stop without waiting for it"
    );
}

#[test]
fn a_quit_bounds_the_read_of_the_card_by_the_same_deadline() {
    let clock = Fake::new();
    let card = Scripted {
        clock: Some(&clock),
        hang: &["card.overlay"],
        ..Default::default()
    };
    assert!(
        capture_on(
            &clock,
            &card,
            Path::new("live"),
            Mode::Overlay,
            &pin(),
            Some(QUIT)
        )
        .is_err()
    );
    assert!(clock.spent.get() < QUIT.total);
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
    let mount = tempfile::tempdir().unwrap();
    // an earlier checkpoint names the card, and the late one rewrote the token meanwhile
    fs::write(mount.path().join(RESUME_KEY), "late-token").unwrap();
    let patience = Patience {
        total: Duration::from_millis(200),
        reserve: Duration::ZERO,
        grace: Duration::from_secs(5),
    };
    let clock = Fake::new();
    let card = Scripted {
        clock: Some(&clock),
        hang: &["checkpoint"],
        ..Default::default()
    };
    let captured = capture_on(
        &clock,
        &card,
        &mount.path().join("card.img"),
        Mode::Snapshot,
        &pin(),
        Some(patience),
    )
    .unwrap()
    .unwrap();
    assert!(
        card.limit_of("job.cancel").unwrap() > Duration::from_secs(4),
        "a Save gives the stop the grace after the deadline"
    );
    assert!(
        !mount.path().join(RESUME_KEY).exists(),
        "the live card no longer names a checkpoint the document does not hold"
    );
    assert!(captured.snapshot.is_none());
    assert_eq!(overlay_bytes(&captured), [1, 2, 3]);
}

#[test]
fn a_failed_checkpoint_still_captures_the_overlay_and_leaves_the_card_as_it_is() {
    let mount = tempfile::tempdir().unwrap();
    fs::write(mount.path().join(RESUME_KEY), "earlier").unwrap();
    let card = Scripted {
        fail: &["checkpoint"],
        ..Default::default()
    };
    let captured = capture(
        &card,
        &mount.path().join("card.img"),
        Mode::Snapshot,
        &pin(),
        Some(QUIT),
    )
    .unwrap()
    .unwrap();
    assert_eq!(overlay_bytes(&captured), [1, 2, 3]);
    assert!(captured.snapshot.is_none());
    assert!(
        mount.path().join(RESUME_KEY).exists(),
        "an answer says the job ended: nothing wrote meanwhile"
    );
    assert!(card.calls.borrow().iter().all(|(m, _)| m != "job.cancel"));
}

#[test]
fn the_overlay_is_the_one_the_checkpoint_wrote_and_the_pair_is_read_back_from_the_store() {
    let mount = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let identity = RefCell::new(String::new());
    let card = Card::new(&"1".repeat(64), &[9, 9]);
    let (m, s) = (mount.path().to_path_buf(), store.path().to_path_buf());
    *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(
            &m,
            &s,
            &[1, 2, 3],
            (b"cf", b"dsp"),
            &identity,
        ))
    }));
    let captured = capture(
        &card,
        &mount.path().join("card.img"),
        Mode::Snapshot,
        &pin(),
        Some(QUIT),
    )
    .unwrap()
    .unwrap();
    assert_eq!(overlay_bytes(&captured), [1, 2, 3]);
    let pair = captured.snapshot.as_ref().unwrap();
    assert_eq!(pair.token, "token-1");
    let plain = tempfile::NamedTempFile::new().unwrap();
    gzip::expand(pair.snap.path(), plain.path()).unwrap();
    assert_eq!(fs::read(plain.path()).unwrap(), b"cf");
    gzip::expand(pair.dsp.path(), plain.path()).unwrap();
    assert_eq!(fs::read(plain.path()).unwrap(), b"dsp");
    assert_eq!(
        fs::read_to_string(mount.path().join(PRIVATE_CARD_MARKER)).unwrap(),
        "used"
    );
}

#[test]
fn a_capture_of_the_same_overlay_leaves_the_running_state_belonging_to_the_card() {
    let mount = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let (m, s) = (mount.path().to_path_buf(), store.path().to_path_buf());
    let identity = RefCell::new(String::new());
    *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(
            &m,
            &s,
            &[1, 2, 3],
            (b"cf", b"dsp"),
            &identity,
        ))
    }));
    let image = mount.path().join("card.img");
    let mut doc: Document = document();
    capture(&card, &image, Mode::Snapshot, &pin(), Some(QUIT))
        .unwrap()
        .unwrap()
        .apply(&mut doc)
        .unwrap();
    assert!(doc.resume().is_some());
    // an autosave of the same card: the overlay is the same blob, so the pair is still its own
    capture(&card, &image, Mode::Overlay, &pin(), None)
        .unwrap()
        .unwrap()
        .apply(&mut doc)
        .unwrap();
    assert!(doc.resume().is_some());
    // the card moved on
    card.write(&[7]);
    capture(&card, &image, Mode::Overlay, &pin(), None)
        .unwrap()
        .unwrap()
        .apply(&mut doc)
        .unwrap();
    assert!(
        doc.resume().is_none(),
        "the snapshot is not the state of the new overlay"
    );
}

#[test]
fn a_capture_writes_only_the_machine_fields() {
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let before = document();
    let mut after = before.clone();
    capture(&card, Path::new("live"), Mode::Overlay, &pin(), None)
        .unwrap()
        .unwrap()
        .apply(&mut after)
        .unwrap();
    assert_ne!(
        after.emulator().unwrap().machine(),
        before.emulator().unwrap().machine()
    );
    assert!(
        !crate::workspace::document::user_edited(&before, &after),
        "every other field is as the document had it, the runtime and DSP choices included"
    );
}

#[test]
fn a_card_that_runs_another_runtime_or_dsp_choice_keeps_its_checkpoint_and_no_running_state() {
    // the card runs a patched image with the DSP on, as `Card` reports; the document says otherwise
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let with_resume = |runtime: bool, dsp: bool| {
        edited(&document(), |v| {
            v["emulator"]["firmware"]["runtime"] = runtime.into();
            v["emulator"]["firmware"]["dsp"] = dsp.into();
            v["emulator"]["resume"] = json!({"overlay": sha256_hex(&[1, 2, 3]), "token": "t", "main": "m", "core": "c", "savedMs": 1});
        })
    };
    for (runtime, dsp, resumed) in [
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        let mut doc = with_resume(runtime, dsp);
        let pin = doc.emulator().unwrap().firmware().clone();
        capture(&card, Path::new("live"), Mode::Overlay, &pin, None)
            .unwrap()
            .unwrap()
            .apply(&mut doc)
            .unwrap();
        let machine = doc.emulator().unwrap().machine();
        assert_eq!(doc.resume().is_some(), resumed, "{runtime} {dsp}");
        assert!(
            serde_json::to_value(&machine).unwrap()["checkpoint"].is_string(),
            "{runtime} {dsp}: the checkpoint is kept"
        );
    }
}

#[test]
fn a_card_of_another_base_is_refused() {
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let other = edited(&document(), |v| {
        v["emulator"]["firmware"]["sha256"] = "9".repeat(64).into();
        v["emulator"]["firmware"]["imageSha256"] = Value::Null;
    });
    let refused = capture(
        &card,
        Path::new("live"),
        Mode::Overlay,
        other.emulator().unwrap().firmware(),
        None,
    )
    .err()
    .unwrap_or_default();
    assert!(refused.contains("firmware"), "{refused}");
}

#[test]
fn a_quit_whose_controller_hangs_on_the_card_and_its_read_ends_by_one_deadline() {
    let clock = Fake::new();
    let card = Scripted {
        clock: Some(&clock),
        hang: &["status", "card.overlay"],
        ..Default::default()
    };
    let began = clock.now();
    assert!(card.path_by(&Deadline::start(QUIT, &clock)).is_err());
    let patience = QUIT.after(clock.now() - began);
    assert!(
        capture_on(
            &clock,
            &card,
            Path::new("live"),
            Mode::Overlay,
            &pin(),
            Some(patience)
        )
        .is_err()
    );
    assert!(
        clock.spent.get() < QUIT.total,
        "took {:?}",
        clock.spent.get()
    );
}

#[test]
fn the_exit_fallbacks_waits_leave_time_to_write() {
    let clock = Fake::new();
    let card = Scripted {
        clock: Some(&clock),
        hang: &["checkpoint", "job.cancel"],
        ..Default::default()
    };
    capture_on(
        &clock,
        &card,
        Path::new("live"),
        Mode::Snapshot,
        &pin(),
        Some(QUIT_PATIENCE),
    )
    .unwrap();
    assert!(
        clock.spent.get() + Duration::from_secs(3) <= QUIT_PATIENCE.total,
        "waited {:?}",
        clock.spent.get()
    );
}
