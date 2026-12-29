//! What the voice rows and the type numbers make the service do, recorded in order: every word on the DSP link (window, word, bytes), every `log`, every read and write
//! of the settings, and what the MODULES reply reads after each step. The recording was taken before the owners of the numbers and the rows were built and holds them to
//! it: claim, release, clear, park, make room and the end of a reload, with and without a write the DSP refuses, a row publication the DSP refuses, and what a reload of
//! the service carries to its next copy. It drives the loader's steps and the service's `State` only, so that it does not depend on how the service keeps its state. `DK_RECORD=1` writes `tests/recorded/` again: only for a change of behaviour that is meant.
mod fixture;

use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{PH_IDLE, ROW_STEPS};
use dkrt_abi::link::{Owner, Sequence};
use dkrt_abi::profiles::{DN2, DT2};
use dkrt_abi::provider::State;
use dkrt_abi::service::tick_phase;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::module_report::module_info;
use dkrt_test_support::contract::{locked, Fixture, Lifecycle};
use dkrt_test_support::{subject, Driver, FakeCore, Provided};
pub use fixture::file::*;
use fixture::*;
use std::fmt::Write;

type Run<'a> = Lifecycle<'a, Provided<MachinesRecipe>>;

/// The recording of one run: the lines of the journal under the name of the step that made them.
struct Tape<'a> {
    l: Run<'a>,
    out: String,
}

impl Tape<'_> {
    fn step(&mut self, name: &str) {
        let _ = writeln!(self.out, "== {name}");
        for line in self.l.core.journal_take() {
            let _ = writeln!(self.out, "{line}");
        }
        for owner in 1..=5u8 {
            let m = module_info(&self.l.core, owner);
            if m.rows != 0 || m.nt != 0 {
                let types = &m.types[..m.nt as usize];
                let _ = writeln!(self.out, "view {owner}: rows {:#x} types {types:?}", m.rows);
            }
        }
    }

    fn tick(&self) {
        unsafe { self.l.driver.tick(&self.l.core, tick_phase::LAST) };
    }

    /// The end of a reload.
    fn reload_done(&self) {
        unsafe { self.l.driver.live_done(&self.l.core) };
    }

    fn clear(&self, rec: usize) -> bool {
        unsafe { self.l.driver.dsp_clear(&self.l.core, rec) }
    }

    fn release(&self, rec: usize) {
        unsafe { self.l.driver.dsp_release(&self.l.core, rec) };
    }

    /// The loader's publication of the row module record `rec` claimed, as one sequence with its undo words and its mark (the runtime's `dsp_step`), with the write of
    /// step `at` refused.
    fn publish_refused(&self, rec: usize, at: u32) {
        let mut seq = Sequence::new();
        for step in 0..ROW_STEPS {
            let mut want = step;
            let w = unsafe {
                self.l
                    .driver
                    .dsp_row_step(&self.l.core, rec, &mut want, true)
            }
            .expect("the row is claimed");
            if w.has_undo {
                seq.push_undo(w.win, w.word, w.value, w.undo);
            } else {
                seq.push(w.win, w.word, w.value);
            }
            if let Some(mark) = w.published {
                seq.set_mark(mark as *mut u8, step as usize);
            }
        }
        {
            let mut link = self.l.core.link.borrow_mut();
            link.t.script.extend((0..at).map(|_| None));
            link.t.script.push_back(Some(92));
        }
        assert!(!unsafe { self.l.core.link_run(Owner::Loader, &seq) });
    }

    /// The next transfer of the link ends in an error.
    fn refuse_next_write(&self) {
        self.l.core.link.borrow_mut().t.script.push_back(Some(92));
    }
}

/// A tape over a core of its own, its boot the first step.
fn tape<'a>(f: &'a Fixture) -> Tape<'a> {
    let mut tape = Tape {
        l: Lifecycle::with_image(f, |c| c.journal_start()),
        out: String::new(),
    };
    tape.step("boot");
    tape
}

/// Run `run` on each device and hold the whole recording to `tests/recorded/<name>.txt`.
fn record(name: &str, run: impl Fn(&Fixture) -> String) {
    let _g = locked();
    let mut all = String::new();
    for dev in [DT2.id, DN2.id] {
        let f = fixture(dev);
        let _ = writeln!(all, "=== device {dev}\n{}", run(&f));
    }
    let path = format!("{}/tests/recorded/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("DK_RECORD").is_some() {
        std::fs::write(&path, &all).expect("write the recording");
    }
    let want = std::fs::read_to_string(&path).expect("the recording");
    for (n, (got, want)) in all.lines().zip(want.lines()).enumerate() {
        assert_eq!(got, want, "{name}: line {}", n + 1);
    }
    assert_eq!(all.len(), want.len(), "{name}: another length");
}

/// `record` of a run over one copy of the service.
fn check(name: &str, run: impl Fn(&mut Tape<'_>, &Fixture)) {
    record(name, |f| {
        let mut t = tape(f);
        run(&mut t, f);
        t.out
    });
}

/// The bytes the owner hands to its next copy.
fn export(core: &FakeCore) -> Vec<u8> {
    core.as_service(|| {
        subject::<Machines, _>(|m| {
            let mut out = vec![0; State::<FakeCore>::export_max(m, core)];
            let n = State::<FakeCore>::export(m, core, &mut out);
            out.truncate(n);
            out
        })
    })
}

#[test]
fn a_row_publication_the_dsp_refuses_is_undone_and_marked() {
    check("publication_refused", |t, f| {
        // a fresh row: the type word makes it live, and only its refusal leaves the mark (the DSP may hold the word), so only then does `clear` write
        for (name, at) in [("a range word", 3), ("the type word", ROW_STEPS - 1)] {
            t.l.claim_only(0, &f.a);
            t.publish_refused(0, at);
            t.step(&format!("{name} of a fresh row is refused"));
            assert!(t.clear(0));
            t.release(0);
            t.step("clear and release");
        }
        // a row that takes a placeholder over is live one step earlier: the type write after it can fail with the mark set
        for (name, at) in [
            ("the disabled word", ROW_STEPS - 2),
            ("the type word", ROW_STEPS - 1),
        ] {
            assert_eq!(t.l.load(0, &f.a), dkrt_sdk::OK);
            t.l.core.live_op.set(1);
            t.l.unload(0);
            t.step("a goes for a reload");
            t.l.claim_only(0, &f.a);
            t.publish_refused(0, at);
            t.step(&format!("{name} of a reused row is refused"));
            assert!(t.clear(0));
            t.step("clear");
            t.release(0);
            t.reload_done();
            t.l.core.live_op.set(0);
            t.step("release and end of the reload");
        }
    });
}

#[test]
fn a_reload_of_the_service_carries_the_map_and_the_missing_rows() {
    record("carry", |f| {
        let mut old = tape(f);
        // numbers in another order than a first boot gives them
        forget_numbers_but(&old.l, &[&f.b]);
        old.l.settle_over(&[&f.a, &f.b]);
        assert_eq!(old.l.load(0, &f.a), dkrt_sdk::OK);
        assert_eq!(old.l.load(1, &f.b), dkrt_sdk::OK);
        old.step("b is numbered first");
        old.l.core.live_op.set(1);
        old.l.unload(0);
        old.step("a goes for a reload");
        let bytes = export(&old.l.core);
        let mut out = old.out.clone();
        let _ = writeln!(out, "carried {bytes:02x?}");
        drop(old);
        // the next copy: a new core without the settings key
        let mut new = tape(f);
        new.l.core.as_service(|| {
            subject::<Machines, _>(|m| {
                State::<FakeCore>::import(m, &new.l.core, Some(&bytes)).expect("takes the carry")
            })
        });
        new.step("import");
        // the export reads the rows that are MISSING: the import held them again
        let mut held = String::new();
        let _ = writeln!(held, "after the import {:02x?}", export(&new.l.core));
        new.out += &held;
        new.l.settle_over(&[&f.a, &f.b]);
        new.step("the plan takes the carried map");
        assert_eq!(new.l.load(0, &f.a), dkrt_sdk::OK);
        assert_eq!(new.l.load(1, &f.b), dkrt_sdk::OK);
        new.step("both load");
        new.l.settle_over(&[&f.a, &f.b]);
        new.step("the plan after it reads the settings key");
        out + &new.out
    });
}

#[test]
fn claim_publish_park_and_take_back() {
    check("reload", |t, f| {
        assert_eq!(t.l.load(0, &f.a), dkrt_sdk::OK);
        t.step("load a");
        assert_eq!(t.l.load(1, &f.b), dkrt_sdk::OK);
        t.step("load b");
        t.l.core.live_op.set(1);
        t.l.unload(0);
        t.step("a goes for a reload");
        t.l.claim_only(0, &f.a);
        t.step("a claims its placeholder");
        assert!(t.clear(0));
        t.release(0);
        t.step("the claim is given up");
        assert_eq!(t.l.load(0, &f.a), dkrt_sdk::OK);
        t.step("a loads over its placeholder");
        t.reload_done();
        t.l.core.live_op.set(0);
        t.step("end of the reload");
        t.l.unload(0);
        t.step("a unloads");
        t.l.unload(1);
        t.step("b unloads");
    });
}

#[test]
fn release_of_rows_never_published_and_the_unload_of_a_pinned_number() {
    check("release", |t, f| {
        t.l.claim_only(0, &f.a);
        t.step("a claims");
        assert!(t.clear(0));
        t.step("clear");
        t.release(0);
        t.step("release");
        forget_numbers_but(&t.l, &[]);
        t.step("the numbers are forgotten");
        let pinned = module(0, keys_pinned, sine_two, 1);
        assert_eq!(t.l.load(0, &pinned), dkrt_sdk::OK);
        t.step("load a pinned number");
        t.refuse_next_write();
        assert!(!t.clear(0));
        t.step("a clear the DSP refuses");
        t.l.unload(0);
        t.step("unload");
    });
}

#[test]
fn park_absent_numbers_and_make_room_for_real_loads() {
    check("park_and_make_room", |t, _| {
        t.l.core.dsp().phase = PH_IDLE + 1;
        t.tick();
        t.step("the loader is busy");
        t.l.core.dsp().phase = PH_IDLE;
        t.refuse_next_write();
        t.tick();
        t.step("a placeholder the DSP refuses");
        t.tick();
        t.step("the absent numbers are parked");
        let p1 = module(2, keys_pinned_other, sine, 3);
        assert_eq!(t.l.load(2, &p1), dkrt_sdk::OK);
        t.step("a load takes a free row");
        let p2 = module(3, keys_pinned_third, sine, 3);
        assert_eq!(t.l.load(3, &p2), dkrt_sdk::OK);
        t.step("a load takes the last free row");
        let p3 = module(4, keys_pinned_last, sine, 3);
        t.refuse_next_write();
        assert_eq!(t.l.load(4, &p3), dkrt_sdk::E_BUSY);
        t.step("a placeholder the DSP does not give up");
        assert_eq!(t.l.load(4, &p3), dkrt_sdk::OK);
        t.step("a placeholder gives way");
        t.tick();
        t.step("no row is free");
        t.l.unload(4);
        t.tick();
        t.step("a row frees and is parked again");
        t.l.unload(3);
        t.l.unload(2);
        t.tick();
        t.step("the rest unload");
    });
}

#[test]
fn the_end_of_a_reload_frees_the_placeholders_the_map_no_longer_holds() {
    check("reload_over", |t, f| {
        assert_eq!(t.l.load(0, &f.a), dkrt_sdk::OK);
        assert_eq!(t.l.load(1, &f.b), dkrt_sdk::OK);
        t.step("load");
        t.l.core.live_op.set(1);
        t.l.unload(0);
        t.l.unload(1);
        t.step("both go");
        forget_numbers_but(&t.l, &[&f.b]);
        t.step("only b keeps its number");
        t.refuse_next_write();
        t.reload_done();
        t.step("a free the DSP refuses");
        t.reload_done();
        t.step("end of the reload");
        t.l.core.live_op.set(0);
        t.tick();
        t.step("tick");
    });
}
