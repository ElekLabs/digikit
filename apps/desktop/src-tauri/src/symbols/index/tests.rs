use std::path::PathBuf;

use rusqlite::Connection;
use tempfile::TempDir;

use super::release_database::DatabaseState;
use super::response::{How, Responder};
use super::*;
use crate::symbols::unique_port;

pub(super) struct Release {
    _dir: TempDir,
    port: &'static PortFingerprint,
    pub(super) dsp: PathBuf,
    pub(super) main: PathBuf,
}

impl Release {
    pub(super) fn new() -> Self {
        let port = unique_port(|p| p.id == "dt2-1.17").unwrap().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let release = Self {
            port,
            dsp: dir.path().join("dsp.sqlite"),
            main: dir.path().join("main.sqlite"),
            _dir: dir,
        };
        for (path, sql, hash) in [
            (
                &release.dsp,
                include_str!("fixtures/dsp.sql"),
                port.dsp.unwrap(),
            ),
            (&release.main, include_str!("fixtures/main.sql"), port.main),
        ] {
            let db = Connection::open(path).unwrap();
            db.execute_batch(include_str!("fixtures/schema.sql"))
                .unwrap();
            db.execute_batch(sql).unwrap();
            db.execute(
                "UPDATE xr_meta SET value = ?1 WHERE key = 'image_sha256'",
                [hash],
            )
            .unwrap();
        }
        release
    }

    pub(super) fn index(&self) -> FirmwareIndex {
        FirmwareIndex::open(
            self.port,
            self._dir.path(),
            Some(self.dsp.clone()),
            Some(self.main.clone()),
        )
    }

    pub(super) fn change(&self, sql: &str) {
        Connection::open(&self.dsp)
            .unwrap()
            .execute_batch(sql)
            .unwrap();
    }

    /// The first page of what `text` leaves.
    pub(super) fn search(&self, text: &str) -> Page {
        self.index()
            .list(&Query {
                text: text.into(),
                limit: 20,
                ..Query::default()
            })
            .unwrap()
    }

    fn parameter_id(&self, text: &str) -> String {
        self.search(text).via.expect("one parameter")
    }
}

#[test]
fn names_a_function_from_its_fields() {
    let release = Release::new();
    let found = |entry| {
        let page = release
            .index()
            .function(Processor::Sharc, entry, None)
            .unwrap();
        page.unwrap().function
    };
    let carried = found(0x1500);
    let from = carried.carried_from.unwrap();
    assert_eq!(
        (carried.mark.as_deref(), &*from.device, &*from.firmware),
        (Some("guess"), "dt2", "1.16")
    );
    let labelled = found(0x1300);
    assert_eq!(
        (labelled.name, labelled.label.as_deref()),
        (None, Some("envelope or gain"))
    );
}

#[test]
fn describes_a_function_and_counts_what_is_unknown() {
    let release = Release::new();
    let page = release
        .index()
        .function(Processor::Sharc, 0x1100, None)
        .unwrap()
        .unwrap();
    assert_eq!(page.reads.unwrap()[0].parameter.name, "Frequency");
    assert_eq!(page.callers.functions[0].function.entry, 0x1000);
    assert_eq!(page.callers_outside, 1);
    assert_eq!(page.callees.functions.len(), 1);
    assert_eq!(page.callees.functions[0].sites, 2);
    assert_eq!((page.unknown_calls, page.unknown_jumps), (1, 0));
    let outside: Vec<_> = page.outside.iter().map(|o| (o.address, o.jump)).collect();
    assert_eq!(outside, [(0x9999, false)]);
    let pair = page.pair.unwrap();
    let port = unique_port(|p| p.id == "dn2-1.12").unwrap().unwrap();
    assert_eq!(
        (pair.device.as_str(), pair.sha256),
        ("dn2", Some(port.stock))
    );
    assert_eq!(page.evidence.len(), 1);
    assert!(
        release
            .index()
            .function(Processor::Sharc, 0x1101, None)
            .unwrap()
            .is_none()
    );
}

#[test]
fn draws_the_path_of_the_parameter_on_its_page_and_on_a_function_page() {
    let release = Release::new();
    let id = release.parameter_id("Frequency");
    let steps = |path: parameter_path::ParameterPath| {
        let entries: Vec<_> = path.steps.iter().map(|s| s.function.entry).collect();
        (path.parameter.name, entries, path.sound, path.tests)
    };
    let index = release.index();
    let own = index.parameter(&id).unwrap().unwrap().path.map(steps);
    assert_eq!(
        own,
        Some(("Frequency".into(), vec![0x1100, 0x1300, 0x1200], true, 2))
    );
    // a function with two parameters draws the one the person came from, and none without it
    let page = |via| {
        let found = index.function(Processor::Sharc, 0x1200, via).unwrap();
        found.unwrap().path.map(steps)
    };
    assert_eq!(page(Some(id.as_str())), own);
    assert_eq!(page(None), None);
}

#[test]
fn says_that_no_run_is_recorded_where_the_database_holds_none() {
    let release = Release::new();
    release.change(
        "DELETE FROM xr_responds; \
         INSERT INTO xr_meta VALUES ('missing:x_responds', 'none found in this database')",
    );
    let index = release.index();
    let id = "Filter/Q@38";
    let none = Some("No emulator run is recorded for this device.".to_string());
    assert_eq!(index.parameter(id).unwrap().unwrap().responds_note, none);
    let function = index.function(Processor::Sharc, 0x1400, None).unwrap();
    assert_eq!(function.unwrap().responds_note, none);
}

#[test]
fn keeps_observed_responses_apart_from_loads() {
    let release = Release::new();
    let index = release.index();
    let page = index
        .function(Processor::Sharc, 0x1200, None)
        .unwrap()
        .unwrap();
    assert_eq!(page.reads.map(|reads| reads.len()), Some(0));
    // derived state first; of the two cases the earlier time
    let responds: Vec<_> = page
        .responds
        .iter()
        .flatten()
        .map(|r| (r.parameter.name.as_str(), r.how, r.first_ms))
        .collect();
    assert_eq!(
        responds,
        [
            ("Frequency", How::Derives, Some(5.0)),
            ("Q", How::Signal, None)
        ]
    );
    let id = &release.parameter_id("Frequency");
    let parameter = index.parameter(id).unwrap().unwrap();
    let entries = |list: &[Responder]| list.iter().map(|r| r.function.entry).collect::<Vec<_>>();
    assert_eq!(entries(&parameter.derives), [0x1300, 0x1200]);
    assert_eq!(entries(&parameter.signal), [0x1500]);
}

#[test]
fn a_parameter_names_its_readers_and_a_page_leaves_out_what_its_processor_never_has() {
    let release = Release::new();
    let index = release.index();
    let id = &release.parameter_id("Frequency");
    let parameter = index.parameter(id).unwrap().unwrap();
    assert_eq!(parameter.alias.as_deref(), Some("cutoff"));
    assert_eq!(parameter.readers[0].entry, 0x1100);
    assert!(index.parameter("none").unwrap().is_none());
    let main = index
        .function(Processor::Coldfire, 0x40001000, None)
        .unwrap()
        .unwrap();
    assert!(main.cost.is_none() && main.reads.is_none() && main.responds.is_none());
    assert!(main.reads_note.is_none() && main.responds_note.is_none());
    assert_eq!(
        main.calls_note.as_deref(),
        Some("Some calls through a register are not in this list.")
    );
}

#[test]
fn an_answer_reads_one_snapshot_of_the_database() {
    let release = Release::new();
    let builder = Connection::open(&release.dsp).unwrap();
    builder.execute_batch("PRAGMA journal_mode = WAL;").unwrap();
    let index = release.index();
    builder
        .execute_batch("DELETE FROM xr_function WHERE entry = 4352")
        .unwrap();
    let found = |index: &FirmwareIndex| index.function(Processor::Sharc, 0x1100, None).unwrap();
    assert!(found(&index).is_some());
    assert!(found(&release.index()).is_none());
}

#[test]
fn a_parameter_says_that_nothing_could_be_looked_at_without_the_dsp_database() {
    let release = Release::new();
    let id = release.parameter_id("Frequency");
    let notes = || {
        let parameter = release.index().parameter(&id).unwrap().unwrap();
        (parameter.readers_note, parameter.responds_note)
    };
    assert_eq!(notes(), (None, None));
    std::fs::remove_file(&release.dsp).unwrap();
    let missing = Some("No DSP database. Nothing was looked at.".to_string());
    assert_eq!(notes(), (missing.clone(), missing));
}

#[test]
fn says_why_a_database_cannot_be_read_and_which_command_fixes_it() {
    let release = Release::new();
    let state = || {
        let database = release.index().databases().swap_remove(0);
        (database.state, database.command)
    };
    assert_eq!(state(), (DatabaseState::Ready, None));

    for (change, expected, command_is) in [
        (
            "INSERT INTO xr_meta VALUES ('stale', 'changed')",
            DatabaseState::Stale,
            "tools.firmware.add_reader_views '",
        ),
        (
            "UPDATE xr_meta SET value = '2' WHERE key = 'views_version'",
            DatabaseState::OtherVersion,
            "--core dsp --other dn2-1.12",
        ),
    ] {
        release.change(change);
        let (found, command) = state();
        assert_eq!(found, expected);
        assert!(command.unwrap().contains(command_is));
        release.change("DELETE FROM xr_meta WHERE key = 'stale'");
        release.change("UPDATE xr_meta SET value = '3' WHERE key = 'views_version'");
    }

    release.change("UPDATE xr_meta SET value = 'dn2-1.12' WHERE key = 'release'");
    let (found, command) = state();
    assert_eq!(found, DatabaseState::WrongRelease);
    assert_eq!(
        command.unwrap(),
        "uv run python -m tools.coldfire.fw build --device dt2 --firmware 1.17 --core dsp --other dn2-1.12"
    );

    let message = release.index().databases().swap_remove(0).message.unwrap();
    assert!(message.contains("Firmware settings chose this file"));

    release.change("DROP VIEW x_meta; CREATE TABLE functions (entry)");
    assert_eq!(state().0, DatabaseState::NoViews);

    std::fs::remove_file(&release.dsp).unwrap();
    assert_eq!(state().0, DatabaseState::Missing);
    assert!(
        release
            .index()
            .function(Processor::Sharc, 0x1100, None)
            .is_err()
    );
    assert_eq!(
        release.search("filter").sections[2].count,
        1,
        "the other processor still answers"
    );
    assert!(!release.dsp.exists());
}
