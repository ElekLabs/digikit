use super::*;
use crate::controller::{card_identity, overlay_path};
use std::path::PathBuf;

struct Store {
    root: PathBuf,
    card: PathBuf,
}

impl Store {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("digi-resume-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("store")).unwrap();
        std::fs::create_dir_all(dir.join("card")).unwrap();
        let card = dir.join("card/card.img");
        std::fs::write(&card, vec![0u8; 1024]).unwrap();
        std::fs::write(dir.join("card/card.key"), "workbench:w:base").unwrap();
        std::fs::write(overlay_path(&card), b"overlay").unwrap();
        Self {
            root: dir.join("store"),
            card,
        }
    }

    /// The pair key: the card's identity, the MAIN and the core (the real key hashes both).
    fn key(&self, main: &str, core: &str) -> Result<String, String> {
        let identity = card_identity(&self.card).unwrap();
        Ok(format!("{identity}-{main}-{core}").replace(['/', ':'], "_"))
    }

    fn plan(&self, start: &str, unusable: bool, (main, core): (&str, &str)) -> ResumeLoad {
        plan_resume(
            &self.root,
            Some(&self.card),
            start,
            unusable,
            (main, core),
            None,
            || self.key(main, core),
        )
        .unwrap()
    }

    /// A pair offered from outside the store, saved on `main` and `core`, whose files hold `snap` and `dsp`.
    fn offer(&self, (main, core): (&str, &str), token: Option<&str>) -> ImportPair {
        let dir = self.root.parent().unwrap().join("outside");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m5.snap"), b"snap").unwrap();
        std::fs::write(dir.join("m5.dsp"), b"dsp").unwrap();
        ImportPair {
            token: token.map_or_else(|| pair_token(b"snap", b"dsp"), str::to_string),
            main: main.into(),
            core: core.into(),
            snap: dir.join("m5.snap"),
            dsp: dir.join("m5.dsp"),
        }
    }

    fn plan_with(&self, pair: &ImportPair, (main, core): (&str, &str)) -> ResumeLoad {
        plan_resume(
            &self.root,
            Some(&self.card),
            "auto",
            false,
            (main, core),
            Some(pair),
            || self.key(main, core),
        )
        .unwrap()
    }

    fn token(&self) -> Option<String> {
        resume_token(&self.card)
    }

    /// The controller's checkpoint: the token on the card, then an entry with its marker under the key the next load computes.
    fn checkpoint(&self, token: &str) {
        std::fs::write(self.card.with_file_name(RESUME_KEY), token).unwrap();
        self.publish(Some(token));
    }

    /// An entry under the card's current key: a checkpoint (with its marker), or a ready pair (a cold boot's).
    fn publish(&self, token: Option<&str>) {
        let dir = self.root.join(self.key("main", "core").unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(SNAPSHOT), b"snap").unwrap();
        if let Some(token) = token {
            std::fs::write(dir.join(MARKER), marker_bytes(token, "main", "core")).unwrap();
        }
    }

    fn evict(&self) {
        std::fs::remove_dir_all(&self.root).unwrap();
        std::fs::create_dir_all(&self.root).unwrap();
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
    }
}

#[test]
fn a_checkpoint_entry_is_a_checkpoint_hit() {
    let store = Store::new("hit");
    store.checkpoint("tok");
    let load = store.plan("auto", false, ("main", "core"));
    assert!(load.hit);
    assert_eq!(load.report["kind"], "checkpoint");
    assert_eq!(load.report["reason"], Value::Null);
    assert_eq!(store.token().as_deref(), Some("tok"), "the token stays");
}

#[test]
fn an_evicted_checkpoint_boots_cold_and_the_next_load_is_a_ready_hit_not_a_checkpoint() {
    let store = Store::new("evicted");
    store.checkpoint("tok");
    store.evict();
    let miss = store.plan("auto", false, ("main", "core"));
    assert!(!miss.hit);
    assert_eq!(miss.report["reason"], "evicted");
    assert_eq!(miss.report["token"], "tok", "the load saw the token");
    assert_eq!(store.token(), None, "a cold boot drops the token");
    // the cold boot publishes its ready pair under the key the plan gave
    let dir = store.root.join(&miss.stem);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(SNAPSHOT), b"snap").unwrap();
    let next = store.plan("auto", false, ("main", "core"));
    assert!(next.hit);
    assert_eq!(next.report["kind"], "ready", "not a checkpoint hit");
    assert_eq!(next.report["token"], Value::Null);
}

#[test]
fn a_cold_start_drops_the_token_and_the_checkpoint_stays_unused() {
    let store = Store::new("cold");
    store.checkpoint("tok");
    let load = store.plan("cold", false, ("main", "core"));
    assert!(!load.hit);
    assert_eq!(load.report["reason"], "cold");
    assert_eq!(store.token(), None);
}

#[test]
fn an_unusable_entry_says_so() {
    let store = Store::new("unusable");
    store.checkpoint("tok");
    store.evict(); // what the controller's retry sees: the bad entry was moved aside
    let load = store.plan("cold", true, ("main", "core"));
    assert_eq!(load.report["reason"], "unusable");
}

#[test]
fn a_miss_names_what_changed_since_the_checkpoint() {
    for (what, expected) in [("card", "card"), ("main", "firmware"), ("core", "core")] {
        let store = Store::new(what);
        store.checkpoint("tok");
        let (main, core) = match what {
            "main" => ("other-main", "core"),
            "core" => ("main", "other-core"),
            _ => ("main", "core"),
        };
        if what == "card" {
            std::fs::write(overlay_path(&store.card), b"more").unwrap();
        }
        let load = store.plan("auto", false, (main, core));
        assert!(!load.hit, "{what}");
        assert_eq!(load.report["reason"], expected, "{what}");
        assert_eq!(store.token(), None, "{what}");
    }
}

#[test]
fn a_card_without_a_token_says_none_and_a_snapshot_start_keeps_the_token() {
    let store = Store::new("plain");
    assert_eq!(
        store.plan("auto", false, ("main", "core")).report["reason"],
        "no-token"
    );
    store.checkpoint("tok");
    store.evict();
    let load = store.plan("snapshot", false, ("main", "core"));
    assert!(!load.hit);
    assert_eq!(store.token().as_deref(), Some("tok"), "nothing boots");
}

#[test]
fn a_pair_under_a_token_key_without_its_marker_is_not_a_checkpoint() {
    let store = Store::new("stale");
    std::fs::write(store.card.with_file_name(RESUME_KEY), "tok").unwrap();
    store.publish(None); // what an earlier build's cold boot published under the token key
    let load = store.plan("auto", false, ("main", "core"));
    assert!(!load.hit);
    assert_eq!(load.report["reason"], "evicted");
    assert_eq!(store.token(), None);
}

#[test]
fn an_offered_pair_is_published_and_planned_as_a_checkpoint_hit() {
    let store = Store::new("import-hit");
    let pair = store.offer(("main", "core"), None);
    let load = store.plan_with(&pair, ("main", "core"));
    assert!(load.hit);
    assert_eq!(load.report["kind"], "checkpoint");
    assert_eq!(load.report["reason"], Value::Null);
    assert_eq!(load.report["imported"], true);
    assert_eq!(store.token().as_deref(), Some(pair.token.as_str()));
    let entry = store.root.join(&load.stem);
    assert_eq!(std::fs::read(entry.join(SNAPSHOT)).unwrap(), b"snap");
    assert_eq!(
        std::fs::read(entry.join("digi-audio-m5.snap.dsp")).unwrap(),
        b"dsp"
    );
    // the next plan without the pair hits the published entry
    let next = store.plan("auto", false, ("main", "core"));
    assert!(next.hit);
    assert_eq!(next.report["kind"], "checkpoint");
}

#[test]
fn an_offered_pair_of_another_main_or_core_or_token_is_refused_and_boots_cold() {
    for (reason, saved_on, token) in [
        ("firmware", ("other", "core"), None),
        ("core", ("main", "other"), None),
        ("token", ("main", "core"), Some("0".repeat(32))),
    ] {
        let store = Store::new(&format!("import-{reason}"));
        let pair = store.offer(saved_on, token.as_deref());
        let load = store.plan_with(&pair, ("main", "core"));
        assert!(!load.hit, "{reason}");
        assert_eq!(load.report["reason"], reason);
        assert_eq!(load.report["imported"], false);
        assert_eq!(store.token(), None, "{reason}: a cold boot leaves no token");
        assert_eq!(
            std::fs::read_dir(&store.root).unwrap().count(),
            0,
            "{reason}: nothing is published"
        );
    }
}

#[test]
fn a_refused_offered_pair_does_not_resume_the_pair_of_an_older_key() {
    let store = Store::new("import-stale");
    store.checkpoint("old-token");
    let pair = store.offer(("other", "core"), None);
    let load = store.plan_with(&pair, ("main", "core"));
    assert!(!load.hit);
    assert_eq!(load.report["reason"], "firmware");
    assert_eq!(store.token(), None);
}

#[test]
fn a_failed_publish_keeps_the_previous_resume_key() {
    let store = Store::new("import-publish-fails");
    let key_file = store.card.with_file_name(RESUME_KEY);
    let pair = store.offer(("main", "core"), None);
    // a file where the pair directory belongs under the offered token's key: the publish cannot land
    std::fs::write(&key_file, &pair.token).unwrap();
    std::fs::write(store.root.join(store.key("main", "core").unwrap()), b"x").unwrap();
    std::fs::write(&key_file, "old-token").unwrap();
    let result = pair.admit(&store.root, Some(&store.card), ("main", "core"), &|| {
        store.key("main", "core")
    });
    assert_eq!(result, Err("card"));
    assert_eq!(store.token().as_deref(), Some("old-token"));
    assert_eq!(
        std::fs::read_dir(&store.root).unwrap().count(),
        1,
        "staging is removed"
    );
}
