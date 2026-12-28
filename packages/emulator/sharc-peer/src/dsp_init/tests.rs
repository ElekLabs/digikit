use super::*;
use crate::IdleLoop;
use crate::dsp_patch::{DspPatch, PatchOp};
use std::{cell::Cell, collections::HashMap, sync::Mutex};

#[derive(Debug, Default)]
struct Fake {
    entries: Mutex<HashMap<String, Vec<u8>>>,
    used: Mutex<Vec<String>>,
    refuse: bool,
}

impl DspInitStore for Fake {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.entries.lock().unwrap().get(name).cloned()
    }
    fn publish(&self, name: &str, data: &[u8]) -> Result<(), String> {
        if self.refuse {
            return Err("read-only".into());
        }
        self.entries
            .lock()
            .unwrap()
            .insert(name.into(), data.to_vec());
        Ok(())
    }
    fn used(&self, name: &str) {
        self.used.lock().unwrap().push(name.into());
    }
}

fn raw() -> EngineInputs {
    EngineInputs {
        image: vec![1, 2],
        state: vec![3],
        clock_base: 0,
        patch: Some(DspPatch::default()),
        idle: IdleLoop {
            range: (10, 20),
            head: 10,
        },
    }
}

/// `reuse_or_run` with a run that yields state `[9, 9]`; also how often it ran.
fn boot(store: &Fake, cancel: &AtomicBool) -> (EngineInputs, bool, u32) {
    let runs = Cell::new(0);
    let (ready, reused) = reuse_or_run(store, "n", raw(), cancel, |mut i| {
        runs.set(runs.get() + 1);
        i.patch = None;
        i.state = vec![9, 9];
        i.clock_base = 77;
        Ok(i)
    })
    .unwrap();
    (ready, reused, runs.get())
}

#[test]
fn a_miss_runs_and_publishes_and_the_next_boot_reuses_it() {
    let (store, cancel) = (Fake::default(), AtomicBool::new(false));
    let (first, reused, runs) = boot(&store, &cancel);
    assert!(!reused && runs == 1);
    let (second, reused, runs) = boot(&store, &cancel);
    assert!(reused && runs == 0);
    assert_eq!(
        (second.state, second.clock_base, second.image),
        (first.state, first.clock_base, first.image)
    );
    assert!(second.patch.is_none());
    assert_eq!(*store.used.lock().unwrap(), ["n"]);
}

#[test]
fn a_damaged_truncated_or_foreign_entry_is_a_miss_and_is_replaced() {
    let good = encode("n", 77, &[9, 9]);
    let mut flipped = good.clone();
    *flipped.last_mut().unwrap() ^= 1;
    let mut clock = good.clone();
    clock[8] ^= 1;
    for bad in [
        vec![],
        good[..HEADER - 1].to_vec(),
        good[..good.len() - 1].to_vec(),
        [good.clone(), vec![0]].concat(),
        flipped,
        clock,
        encode("other", 77, &[9, 9]),
    ] {
        let store = Fake::default();
        store.entries.lock().unwrap().insert("n".into(), bad);
        let (ready, reused, runs) = boot(&store, &AtomicBool::new(false));
        assert!(!reused && runs == 1);
        assert_eq!(ready.state, [9, 9]);
        assert_eq!(store.read("n").unwrap(), good);
    }
}

#[test]
fn a_cancelled_or_failed_run_publishes_nothing() {
    let store = Fake::default();
    let cancel = AtomicBool::new(false);
    let failed = reuse_or_run(&store, "n", raw(), &cancel, |_| Err("halt".into()));
    assert_eq!(failed.err().unwrap(), "halt");
    // cancelled while the run finishes
    reuse_or_run(&store, "n", raw(), &cancel, |i| {
        cancel.store(true, Ordering::Relaxed);
        Ok(i)
    })
    .unwrap();
    assert!(store.read("n").is_none());
    // cancelled before: nothing runs and a stored entry is not used
    let before = reuse_or_run(&store, "n", raw(), &cancel, |_| unreachable!());
    assert_eq!(before.err().unwrap(), "cancelled");
}

#[test]
fn an_unwritable_store_only_loses_the_reuse() {
    let store = Fake {
        refuse: true,
        ..Fake::default()
    };
    for _ in 0..2 {
        let (ready, reused, runs) = boot(&store, &AtomicBool::new(false));
        assert!(!reused && runs == 1);
        assert_eq!(ready.state, [9, 9]);
    }
}

#[test]
fn two_boots_that_both_miss_publish_the_same_bytes() {
    let store = Fake::default();
    let cancel = AtomicBool::new(false);
    let ready = |i: EngineInputs| {
        Ok(EngineInputs {
            state: vec![9],
            ..i
        })
    };
    reuse_or_run(&store, "n", raw(), &cancel, |i| {
        // the other process's boot of the same entry ends while this one runs
        reuse_or_run(&store, "n", raw(), &cancel, ready)?;
        ready(i)
    })
    .unwrap();
    assert_eq!(decode("n", &store.read("n").unwrap()), Some((0, vec![9])));
}

#[test]
fn the_name_changes_with_each_input() {
    let name = |library: u8, engine: &str, cranelift: &str, inputs: EngineInputs, env: &[u8]| {
        entry_name(&KeyParts {
            library: &[library; 32],
            engine,
            cranelift,
            inputs: &inputs,
            env,
        })
    };
    let with = |edit: fn(&mut EngineInputs)| {
        let mut inputs = raw();
        edit(&mut inputs);
        name(1, "e", "0.1", inputs, b"v")
    };
    let base = with(|_| {});
    assert_eq!(base, with(|_| {}));
    let others = [
        name(2, "e", "0.1", raw(), b"v"),
        name(1, "e2", "0.1", raw(), b"v"),
        name(1, "e", "0.2", raw(), b"v"),
        name(1, "e", "0.1", raw(), b"v2"),
        with(|i| i.image.push(0)),
        with(|i| i.state.push(0)),
        with(|i| i.clock_base = 1),
        with(|i| i.patch = None),
        with(|i| {
            i.patch.as_mut().unwrap().ops.push(PatchOp::Bytes {
                addr: 4,
                bytes: vec![1],
                was: None,
            })
        }),
        with(|i| i.idle.head = 11),
        with(|i| i.idle.range.1 = 21),
    ];
    for (n, other) in others.iter().enumerate() {
        assert_ne!(&base, other, "input {n}");
    }
}

#[test]
fn only_the_engines_environment_counts_with_the_content_of_named_files() {
    let id = |vars: &[(&str, &str)], content: &'static str| {
        env_identity(
            vars.iter().map(|(k, v)| (k.to_string(), v.to_string())),
            move |p| (p == Path::new("/list")).then(|| content.into()),
        )
    };
    let base = id(&[("SHARC_AOT", "0"), ("HOME", "/a")], "x");
    assert_eq!(base, id(&[("SHARC_AOT", "0"), ("HOME", "/b")], "x"));
    assert_ne!(base, id(&[("SHARC_AOT", "1")], "x"));
    assert_ne!(base, id(&[("SHARC_AOT", "0"), ("DSP_IDLE_SKIP", "0")], "x"));
    let list = [("SHARC_FAST_REGIONS", "@/list")];
    assert_ne!(id(&list, "1"), id(&list, "2"));
}

/// The name of an entry made with the core library at `path`.
fn name_with_library(path: &Path) -> String {
    let (_, library) =
        sharc_native::core_lib::LibraryFile::while_loading(path, || Ok(((), path.to_path_buf())))
            .unwrap();
    entry_name(&KeyParts {
        library: &library.digest(|b| Sha256::digest(b).into()).unwrap(),
        engine: "e",
        cranelift: "0.1",
        inputs: &raw(),
        env: b"",
    })
}

#[test]
fn the_name_follows_the_bytes_of_the_core_library_and_not_its_path() {
    let dir = std::env::temp_dir().join(format!("dsp-init-library-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let [a, copy, rebuilt] = ["a", "copy", "rebuilt"].map(|n| dir.join(n));
    std::fs::write(&a, b"library 1").unwrap();
    std::fs::write(&copy, b"library 1").unwrap();
    // the same image and generator version, other code
    std::fs::write(&rebuilt, b"library 2").unwrap();
    assert_eq!(name_with_library(&a), name_with_library(&copy));
    assert_ne!(name_with_library(&a), name_with_library(&rebuilt));
    // a linked core has no library: nothing is stored for it
    assert!(library_digest(&sharc_gen::CORE).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
