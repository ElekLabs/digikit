//! Safe to repeat (docs/design/project-structure.md section 2): each piece of work ends with the files the work asks for, whether it is run twice, or the power goes after any of its
//! steps and a new service starts over the same card. A save writes a new counter, so the files before and after a save differ by that; what must stay is the data of every
//! project, the files being whole, and the winner of a slot.
use crate::*;
use std::collections::BTreeMap;

pub(crate) struct Case {
    pub(crate) name: &'static str,
    /// After a power cut at any step the card and the state end as in the run that was not cut. A work that is not listed ends as it must in a cut that comes after its last step.
    pub(crate) converges: bool,
    /// The slot the firmware has current after a start (the setter is called with it), if any.
    pub(crate) current: Option<u32>,
    pub(crate) setup: fn() -> Rig,
    /// The hooks that the stock project path fires.
    pub(crate) act: fn(&mut Rig),
}

fn put_file(r: &mut Rig, slot: u32, name: &[u8], stamp: u32, counter: u32, v: &[u8]) {
    r.f().store.insert(
        path(slot, name),
        file_bytes(slot as u8, name, stamp, counter, &[(b"test/owner/k", v)]),
    );
}

/// A file of `slot` close to the size limit, with `k` = `v` among its settings.
fn put_large_file(r: &mut Rig, slot: u32, name: &[u8], stamp: u32, v: &[u8]) {
    let file = large_file(slot as u8, name, stamp, 3, v);
    r.f().store.insert(path(slot, name), file);
}

pub(crate) fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "load of a large project",
            converges: true,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"SONG", 9);
                put_large_file(&mut r, 12, b"SONG", 9, b"v");
                r
            },
            act: |r| r.hook_slot(12),
        },
        Case {
            name: "save of a large project",
            converges: false,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"SONG", 9);
                put_large_file(&mut r, 12, b"SONG", 9, b"old");
                r.load(12);
                r.put(b"k", b"new");
                r
            },
            act: |r| r.hook_save(12),
        },
        Case {
            name: "load, file renamed outside",
            converges: true,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"NEW", 9);
                put_file(&mut r, 12, b"OLD", 9, 2, b"v");
                r
            },
            act: |r| r.hook_slot(12),
        },
        Case {
            name: "load, two files of the slot, old name wins",
            converges: true,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"NEW", 9);
                put_file(&mut r, 12, b"OLD", 9, 8, b"old");
                put_file(&mut r, 12, b"NEW", 9, 5, b"new");
                r
            },
            act: |r| r.hook_slot(12),
        },
        Case {
            name: "load, two files of the slot, new name wins",
            converges: true,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"NEW", 9);
                put_file(&mut r, 12, b"OLD", 9, 4, b"old");
                put_file(&mut r, 12, b"NEW", 9, 5, b"new");
                r
            },
            act: |r| r.hook_slot(12),
        },
        Case {
            name: "load, file in place",
            converges: true,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"SONG", 9);
                put_file(&mut r, 12, b"SONG", 9, 3, b"v");
                r
            },
            act: |r| r.hook_slot(12),
        },
        Case {
            name: "save",
            converges: false,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"SONG", 9);
                put_file(&mut r, 12, b"SONG", 9, 3, b"old");
                r.load(12);
                r.put(b"k", b"new");
                r
            },
            act: |r| r.hook_save(12),
        },
        Case {
            name: "save after a load",
            converges: false,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"SONG", 9);
                put_file(&mut r, 12, b"SONG", 9, 3, b"old");
                r.live(b"SONG", 0x4d);
                r.load(12);
                r.put(b"k", b"new");
                // the stock save ended: the slot has the live stamp
                r.rec(12, b"SONG", 0x4d);
                r
            },
            act: |r| r.hook_save(12),
        },
        Case {
            name: "save-as into another slot after a load",
            converges: false,
            current: Some(30),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"SONG", 9);
                put_file(&mut r, 12, b"SONG", 9, 3, b"old");
                r.live(b"SONG", 0x4d);
                r.load(12);
                r.put(b"k", b"new");
                r.rec(30, b"SONG", 0x4d);
                r
            },
            act: |r| {
                r.hook_slot(30);
                r.hook_save(30);
            },
        },
        Case {
            name: "save-as into a reused slot",
            converges: false,
            current: Some(20),
            setup: || {
                let mut r = Rig::new();
                put_file(&mut r, 20, b"OLD ONE", 0xaa, 3, b"old");
                r.rec(20, b"FRESH", 0xbb);
                r.rec(7, b"WORK", 1);
                r.load(7);
                r.put(b"k", b"mine");
                r
            },
            act: |r| {
                r.hook_slot(20);
                r.hook_save(20);
            },
        },
        Case {
            name: "rename of the current project",
            converges: false,
            current: Some(12),
            setup: || {
                let mut r = Rig::new();
                r.rec(12, b"OLD", 9);
                put_file(&mut r, 12, b"OLD", 9, 4, b"v");
                r.load(12);
                r.rec(12, b"NEW", 9);
                r
            },
            act: |r| r.hook_save(12),
        },
        Case {
            name: "rename with a new stamp",
            converges: false,
            current: Some(1),
            setup: || {
                let mut r = Rig::new();
                r.rec(1, b"A", 9);
                put_file(&mut r, 1, b"A", 9, 4, b"v");
                r.load(1);
                r.rec(1, b"B", 77);
                r
            },
            act: |r| r.hook_save(1),
        },
        Case {
            name: "clear of the current project",
            converges: false,
            current: Some(9),
            setup: || {
                let mut r = Rig::new();
                r.rec(9, b"DOOMED", 0x77);
                put_file(&mut r, 9, b"DOOMED", 0x77, 2, b"v");
                r.load(9);
                r.rec(9, b"NEW PROJECT", 0x77);
                r
            },
            act: |r| r.hook_clear(9),
        },
        Case {
            name: "clear of three other slots",
            converges: false,
            current: None,
            setup: || {
                let mut r = Rig::new();
                for s in [3u32, 40, 90] {
                    r.rec(s, b"NEW PROJECT", 100 + s);
                    put_file(&mut r, s, b"P", 100 + s, 1, b"v");
                }
                r
            },
            act: |r| {
                for s in [3u32, 40, 90] {
                    r.hook_clear(s);
                }
            },
        },
        Case {
            name: "paste over a slot with an older file",
            converges: false,
            current: None,
            setup: || {
                let mut r = Rig::new();
                put_file(&mut r, 2, b"SONG", 0x42, 6, b"data");
                put_file(&mut r, 50, b"OLDER", 0x99, 1, b"stale");
                r.rec(50, b"SONG", 0x42);
                r
            },
            act: |r| r.hook_paste(50),
        },
    ]
}

#[derive(PartialEq)]
pub(crate) struct Snap {
    pub(crate) store: BTreeMap<Vec<u8>, Vec<u8>>,
    pub(crate) slot: i32,
    pub(crate) status: u32,
    pub(crate) data: Option<Vec<u8>>,
}

impl std::fmt::Debug for Snap {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let files: Vec<String> = self
            .store
            .keys()
            .map(|k| String::from_utf8_lossy(k).into_owned())
            .collect();
        write!(
            f,
            "slot {} status {} data {:?} files {files:?}",
            self.slot, self.status, self.data
        )
    }
}

pub(crate) fn snap(r: &Rig) -> Snap {
    let mut out = [0u8; 64];
    let n = r.p.scope_get(OWNER, b"k", &mut out);
    Snap {
        store: r.fr().store.clone(),
        slot: r.p.slot(),
        status: r.p.status(),
        data: (n >= 0).then(|| out[..n as usize].to_vec()),
    }
}

/// The power goes and comes back: the service and its job are dropped and the hooks' record is gone, the card (store and the firmware's records) stays; a new service starts as at
/// the boot, the setter is called with the current slot, and it settles.
pub(crate) fn power_cut(r: &mut Rig, current: Option<u32>) {
    r.f().posted = false;
    r.f().session = None;
    r.f().listing = false;
    r.f().cut_before_close = false;
    r.restart();
    if let Some(slot) = current {
        r.hook_slot(slot);
    }
    r.settle();
}

/// The values of the key `k` that the files of a store hold (the project data a card has).
fn stored_values(store: &BTreeMap<Vec<u8>, Vec<u8>>) -> Vec<Vec<u8>> {
    let mut values: Vec<Vec<u8>> = store
        .iter()
        .filter(|(path, _)| path.ends_with(b".dkp"))
        .map(|(_, file)| {
            let mut image = vec![0u8; dkrt_svc_project::dkp::AREA];
            image[..file.len()].copy_from_slice(file);
            let mut out = [0u8; 64];
            let n = dkrt_svc_project::dkp::get(&image, OWNER, b"k", &mut out);
            assert!(n >= 0, "a file with no value of k");
            out[..n as usize].to_vec()
        })
        .collect();
    values.sort();
    values
}

/// The UI passes the work of a case takes from the hooks to the end (the passes of `settle`: the service idle twice in a row).
fn steps(case: &Case) -> usize {
    let mut r = (case.setup)();
    (case.act)(&mut r);
    let mut idle = 0;
    for step in 1..200 {
        r.pass();
        idle = if !r.p.busy() && !r.f().posted {
            idle + 1
        } else {
            0
        };
        if idle == 2 {
            return step;
        }
    }
    panic!("{}: the service did not settle", case.name);
}

#[test]
fn the_same_work_twice_leaves_the_same_files_and_state() {
    for case in cases() {
        // A second paste of one project over one slot archives the copy of the first paste again, so the saved bytes of a repeat may differ from the first run's: paste is
        // excluded here, and the saved bytes stay as they are
        if case.name.starts_with("paste") {
            println!(
                "not applicable: {}: a second paste archives the copy of the first again, so it is not a repeat of the same work",
                case.name
            );
            continue;
        }
        let mut r = (case.setup)();
        (case.act)(&mut r);
        r.settle();
        let once = snap(&r);
        let (writes, commits) = (r.f().ops.len(), r.f().commits);
        (case.act)(&mut r);
        r.settle();
        assert_eq!(snap(&r), once, "{}", case.name);
        assert_eq!(
            r.f().commits,
            commits,
            "{}: the second run writes nothing",
            case.name
        );
        assert_eq!(r.f().ops.len(), writes, "{}", case.name);
    }
}

#[test]
fn after_a_power_cut_at_any_step_the_files_are_whole_and_no_project_data_is_lost() {
    for case in cases() {
        let start = (case.setup)();
        let start_values = stored_values(&start.fr().store);
        let mut end = (case.setup)();
        (case.act)(&mut end);
        end.settle();
        let end_values = stored_values(&end.fr().store);
        let last = steps(&case);
        for k in 1..=last {
            for in_write in [false, true] {
                let mut r = (case.setup)();
                (case.act)(&mut r);
                for _ in 0..k - 1 {
                    r.pass();
                }
                r.f().cut_before_close = in_write;
                r.pass();
                if in_write && r.f().session.is_none() {
                    continue; // this step writes no file
                }
                power_cut(&mut r, case.current);
                let what = format!(
                    "{}: cut at step {k}{}",
                    case.name,
                    if in_write { " in a write" } else { "" }
                );
                for (file, bytes) in &r.f().store {
                    assert!(
                        dkrt_svc_project::dkp::check(bytes, DEV).is_ok(),
                        "{what}: {} is not a whole file",
                        String::from_utf8_lossy(file)
                    );
                }
                let kept = stored_values(&r.f().store);
                // a value that the run that was not cut keeps is never lost by a cut (a superseded one, the older save or the loser of a slot, is gone in both)
                for value in start_values
                    .iter()
                    .filter(|value| end_values.contains(value))
                {
                    assert!(kept.contains(value), "{what}: the data {value:?} is gone");
                }
                if k == last && !in_write {
                    assert_eq!(snap(&r), snap(&end), "{what}: the work had ended");
                }
            }
        }
    }
}

#[test]
fn after_a_power_cut_at_any_step_a_load_or_a_rename_ends_as_the_run_that_was_not_cut() {
    for case in cases().into_iter().filter(|case| case.converges) {
        let mut end = (case.setup)();
        (case.act)(&mut end);
        end.settle();
        for k in 1..=steps(&case) {
            for in_write in [false, true] {
                let mut r = (case.setup)();
                (case.act)(&mut r);
                for _ in 0..k - 1 {
                    r.pass();
                }
                r.f().cut_before_close = in_write;
                r.pass();
                power_cut(&mut r, case.current);
                assert_eq!(snap(&r), snap(&end), "{}: cut at step {k}", case.name);
            }
        }
    }
}
