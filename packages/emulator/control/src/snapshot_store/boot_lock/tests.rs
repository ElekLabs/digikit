use super::*;
use std::sync::atomic::AtomicUsize;

fn claim(entry: &Path, wait: BootWait, ready: impl Fn() -> bool, cancel: &AtomicBool) -> BootClaim {
    claim_boot(entry, wait, ready, cancel, |_| {})
}

fn root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("digi-boot-lock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn quick(deadline_ms: u64) -> BootWait {
    BootWait {
        poll: Duration::from_millis(10),
        deadline: Duration::from_millis(deadline_ms),
        stale: Duration::from_secs(STALE_S),
    }
}

fn publish(entry: &Path) {
    fs::create_dir_all(entry).unwrap();
    fs::write(entry.join("digi-audio-m5.snap"), b"x").unwrap();
}

fn ready_of(entry: &Path) -> impl Fn() -> bool {
    let snap = entry.join("digi-audio-m5.snap");
    move || snap.is_file()
}

fn write_lock(entry: &Path, pid: i32, started: u64) {
    let host = host();
    fs::write(lock_path(entry).unwrap(), format!("{pid} {host} {started}")).unwrap();
}

/// A pid that is not running: a child that was waited for.
fn dead_pid() -> i32 {
    let mut child = std::process::Command::new("true").spawn().unwrap();
    let pid = child.id() as i32;
    child.wait().unwrap();
    pid
}

#[test]
fn the_first_claim_boots_and_the_drop_releases() {
    let dir = root("acquire");
    let entry = dir.join("k");
    let cancel = AtomicBool::new(false);
    let BootClaim::Boot(lock) = claim(&entry, quick(500), ready_of(&entry), &cancel) else {
        panic!("expected to boot");
    };
    assert!(lock_path(&entry).unwrap().exists());
    drop(lock);
    assert!(!lock_path(&entry).unwrap().exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_claim_behind_a_live_boot_waits_and_restores() {
    let dir = root("wait");
    let entry = dir.join("k");
    let cancel = AtomicBool::new(false);
    let BootClaim::Boot(lock) = claim(&entry, quick(5000), ready_of(&entry), &cancel) else {
        panic!();
    };
    let (looked, first_look) = std::sync::mpsc::channel::<()>();
    let looked = Mutex::new(looked);
    let second = std::thread::scope(|s| {
        let waiter = s.spawn(|| {
            claim_boot(&entry, quick(5000), ready_of(&entry), &cancel, |_| {
                let _ = looked.lock().unwrap().send(());
            })
        });
        // Publish only once the waiter has seen the lock held.
        first_look.recv().unwrap();
        publish(&entry);
        drop(lock);
        waiter.join().unwrap()
    });
    assert!(
        matches!(second, BootClaim::Ready { .. }),
        "expected a restore"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_existing_entry_with_no_lock_held_is_booted_not_restored() {
    let dir = root("exists");
    let entry = dir.join("k");
    publish(&entry);
    let cancel = AtomicBool::new(false);
    let got = claim(&entry, quick(500), ready_of(&entry), &cancel);
    assert!(matches!(got, BootClaim::Boot(_)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_lock_of_a_dead_process_is_taken_over() {
    let dir = root("dead");
    let entry = dir.join("k");
    write_lock(&entry, dead_pid(), now_secs());
    let cancel = AtomicBool::new(false);
    assert!(matches!(
        claim(&entry, quick(5000), ready_of(&entry), &cancel),
        BootClaim::Boot(_)
    ));
    let _ = fs::remove_dir_all(&dir);
}

/// Set the mtime of a lock file `age` ago.
fn age_lock(entry: &Path, age: Duration) {
    let file = fs::OpenOptions::new()
        .write(true)
        .open(lock_path(entry).unwrap())
        .unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
}

#[test]
fn a_lock_a_live_holder_keeps_touching_means_wait() {
    // A boot that started long ago but advanced just now: the file is fresh, so a waiter does not take the lock.
    let dir = root("fresh");
    let entry = dir.join("k");
    write_lock(&entry, std::process::id() as i32, now_secs() - 1000);
    age_lock(&entry, Duration::from_secs(STALE_S - 30));
    let cancel = AtomicBool::new(false);
    assert!(matches!(
        claim(&entry, quick(200), ready_of(&entry), &cancel),
        BootClaim::Unlocked { .. }
    ));
    assert!(
        lock_path(&entry).unwrap().exists(),
        "the holder's lock stays"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_lock_untouched_for_the_stale_window_is_taken_over_even_with_a_live_pid() {
    let dir = root("stalled");
    let entry = dir.join("k");
    write_lock(&entry, std::process::id() as i32, now_secs());
    age_lock(&entry, Duration::from_secs(STALE_S + 30));
    let cancel = AtomicBool::new(false);
    assert!(matches!(
        claim(&entry, quick(5000), ready_of(&entry), &cancel),
        BootClaim::Boot(_)
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dead_pid_is_taken_over_at_once_whatever_the_mtime() {
    let content = format!("{} {} {}", dead_pid(), host(), now_secs());
    assert!(is_stale_content(&content, false));
    let live = format!("{} {} {}", std::process::id(), host(), now_secs());
    assert!(!is_stale_content(&live, false));
    assert!(is_stale_content(&live, true));
}

#[test]
fn progress_refreshes_the_lock_mtime_at_a_bounded_rate() {
    let dir = root("progress");
    let entry = dir.join("k");
    let cancel = AtomicBool::new(false);
    let BootClaim::Boot(lock) = claim(&entry, quick(500), ready_of(&entry), &cancel) else {
        panic!("expected to boot");
    };
    let mtime = || {
        fs::metadata(lock_path(&entry).unwrap())
            .unwrap()
            .modified()
            .unwrap()
    };
    age_lock(&entry, Duration::from_secs(STALE_S + 30));
    lock.progress(); // inside TOUCH_EVERY of the claim: not recorded
    assert!(mtime().elapsed().unwrap() >= Duration::from_secs(STALE_S));
    *lock.last_touch.lock().unwrap() = Instant::now() - TOUCH_EVERY;
    lock.progress();
    assert!(mtime().elapsed().unwrap() < Duration::from_secs(5));
    assert!(stale_content(&lock_path(&entry).unwrap(), Duration::from_secs(STALE_S)).is_none());
    drop(lock);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_wait_past_the_deadline_boots_without_the_lock() {
    let dir = root("deadline");
    let entry = dir.join("k");
    write_lock(&entry, std::process::id() as i32, now_secs() + 60); // whole-second stamp: a later start keeps it fresh across a second boundary
    let cancel = AtomicBool::new(false);
    assert!(matches!(
        claim(&entry, quick(80), ready_of(&entry), &cancel),
        BootClaim::Unlocked { .. }
    ));
    assert!(
        lock_path(&entry).unwrap().exists(),
        "the live holder's lock stays"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_cancelled_wait_gives_up() {
    let dir = root("cancel");
    let entry = dir.join("k");
    write_lock(&entry, std::process::id() as i32, now_secs());
    let cancel = AtomicBool::new(true);
    assert!(matches!(
        claim(&entry, quick(5000), ready_of(&entry), &cancel),
        BootClaim::Unlocked { .. }
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn racing_claims_boot_once() {
    let dir = root("race");
    let entry = dir.join("k");
    let boots = AtomicUsize::new(0);
    let cancel = AtomicBool::new(false);
    // The winner publishes only once the five others have each seen the lock held.
    let (looked, looks) = std::sync::mpsc::channel::<std::thread::ThreadId>();
    let looked = Mutex::new(looked);
    let looks = Mutex::new(looks);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                let got = claim_boot(&entry, quick(5000), ready_of(&entry), &cancel, |_| {
                    let _ = looked.lock().unwrap().send(std::thread::current().id());
                });
                match got {
                    BootClaim::Boot(lock) => {
                        boots.fetch_add(1, Ordering::SeqCst);
                        let mut waiting = std::collections::HashSet::new();
                        let looks = looks.lock().unwrap();
                        while waiting.len() < 5 {
                            waiting.insert(looks.recv().unwrap());
                        }
                        publish(&entry);
                        drop(lock);
                    }
                    BootClaim::Ready { .. } => {}
                    BootClaim::Unlocked { .. } => panic!("no one should time out"),
                }
            });
        }
    });
    assert_eq!(boots.load(Ordering::SeqCst), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_forced_fresh_boot_takes_no_lock_and_never_restores() {
    let dir = root("cold");
    let entry = dir.join("k");
    let cancel = AtomicBool::new(false);
    publish(&entry);
    let got = claim_boot_for(true, &entry, quick(500), ready_of(&entry), &cancel, |_| {});
    assert!(matches!(got, BootClaim::Unlocked { .. }));
    assert!(!lock_path(&entry).unwrap().exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_claim_creates_a_missing_store_dir() {
    let dir = root("missing-parent");
    let entry = dir.join("store").join("k");
    let cancel = AtomicBool::new(false);
    let BootClaim::Boot(_lock) = claim(&entry, quick(500), ready_of(&entry), &cancel) else {
        panic!("expected to boot with the lock");
    };
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn temp_names_differ_within_one_process() {
    assert_ne!(unique(), unique());
}

#[test]
fn take_over_puts_back_a_lock_that_is_not_the_one_inspected() {
    let dir = root("takeover");
    let entry = dir.join("k");
    let lock = lock_path(&entry).unwrap();
    fs::write(&lock, "fresh").unwrap();
    take_over(&lock, "the stale content");
    assert_eq!(fs::read_to_string(&lock).unwrap(), "fresh");
    take_over(&lock, "fresh");
    assert!(!lock.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn clean_leftovers_removes_a_dead_lock_and_keeps_a_live_one() {
    let dir = root("clean");
    let (dead, live) = (dir.join("a"), dir.join("b"));
    write_lock(&dead, dead_pid(), now_secs());
    write_lock(&live, std::process::id() as i32, now_secs());
    clean_leftovers(&dir, Duration::from_secs(600));
    assert!(!lock_path(&dead).unwrap().exists());
    assert!(lock_path(&live).unwrap().exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_waiter_sees_the_advance_of_a_live_holder_and_takes_over_a_stalled_one() {
    let dir = root("advance");
    let entry = dir.join("k");
    let cancel = AtomicBool::new(false);
    let BootClaim::Boot(lock) = claim(&entry, quick(5000), ready_of(&entry), &cancel) else {
        panic!("expected to boot");
    };
    let (tx, rx) = std::sync::mpsc::channel::<u64>();
    let tx = Mutex::new(tx);
    let mtime_ms = |entry: &Path| {
        fs::metadata(lock_path(entry).unwrap())
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    };
    let mut seen = Vec::new();
    let second = std::thread::scope(|s| {
        let waiter = s.spawn(|| {
            claim_boot(&entry, quick(5000), ready_of(&entry), &cancel, |advance| {
                let _ = tx.lock().unwrap().send(advance);
            })
        });
        // The waiter has seen the lock held before anything advances.
        seen.push(rx.recv().unwrap());
        // The holder's boot advances: each touch moves the lock file's mtime, and the next touch waits until the waiter reports it.
        for _ in 0..5 {
            let before = mtime_ms(&entry);
            *lock.last_touch.lock().unwrap() = Instant::now() - TOUCH_EVERY;
            lock.progress();
            if mtime_ms(&entry) <= before {
                // The file system's mtime tick is coarser than the gap between touches: step the time explicitly.
                let file = fs::OpenOptions::new()
                    .write(true)
                    .open(lock_path(&entry).unwrap())
                    .unwrap();
                file.set_modified(UNIX_EPOCH + Duration::from_millis(before + 1000))
                    .unwrap();
            }
            let target = mtime_ms(&entry);
            loop {
                let v = rx.recv().unwrap();
                seen.push(v);
                if v >= target {
                    break;
                }
            }
        }
        publish(&entry);
        drop(lock);
        waiter.join().unwrap()
    });
    assert!(matches!(second, BootClaim::Ready { .. }));
    seen.extend(rx.try_iter());
    assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
    assert!(
        seen.first() < seen.last() && seen[0] > 0,
        "the count advances with the holder: {seen:?}"
    );

    // A holder that stops advancing: the count stands still, and the waiter takes the boot over once the lock is stale.
    // The stale window is far off; after two equal looks the test ages the lock file past it.
    let stalled = dir.join("s");
    write_lock(&stalled, std::process::id() as i32, now_secs());
    let stale = Duration::from_secs(3600);
    let wait = BootWait {
        poll: Duration::from_millis(10),
        deadline: Duration::from_secs(60),
        stale,
    };
    let seen = Mutex::new(Vec::new());
    let got = claim_boot(&stalled, wait, ready_of(&stalled), &cancel, |advance| {
        let mut seen = seen.lock().unwrap();
        seen.push(advance);
        if seen.len() == 2 {
            age_lock(&stalled, stale * 2);
        }
    });
    assert!(matches!(got, BootClaim::Boot(_)));
    let seen = seen.into_inner().unwrap();
    assert!(
        seen.len() > 1 && seen.iter().all(|v| *v == seen[0]),
        "{seen:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}
