use super::*;
use std::sync::atomic::AtomicUsize;

fn claim(entry: &Path, wait: BootWait, ready: impl Fn() -> bool, cancel: &AtomicBool) -> BootClaim {
    claim_boot(entry, wait, ready, cancel)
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
    let second = std::thread::scope(|s| {
        let waiter = s.spawn(|| claim(&entry, quick(5000), ready_of(&entry), &cancel));
        std::thread::sleep(Duration::from_millis(100));
        publish(&entry);
        drop(lock);
        waiter.join().unwrap()
    });
    match second {
        BootClaim::Ready { waited } => assert!(waited >= Duration::from_millis(50)),
        _ => panic!("expected a restore"),
    }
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

#[test]
fn a_lock_older_than_the_deadline_is_taken_over_even_with_a_live_pid() {
    let dir = root("old");
    let entry = dir.join("k");
    write_lock(&entry, std::process::id() as i32, now_secs() - 1000);
    let cancel = AtomicBool::new(false);
    assert!(matches!(
        claim(&entry, quick(5000), ready_of(&entry), &cancel),
        BootClaim::Boot(_)
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_live_holder_that_booted_for_ten_minutes_keeps_its_lock() {
    // A slow cold boot under host load: the holder is alive, so a waiter keeps waiting; a dead one is taken over at once.
    let live = format!("{} {} {}", std::process::id(), host(), now_secs() - 700);
    assert!(!is_stale_content(&live, Duration::from_secs(3600)));
    let dead = format!("{} {} {}", dead_pid(), host(), now_secs() - 5);
    assert!(is_stale_content(&dead, Duration::from_secs(3600)));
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
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(
                || match claim(&entry, quick(5000), ready_of(&entry), &cancel) {
                    BootClaim::Boot(lock) => {
                        boots.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(150));
                        publish(&entry);
                        drop(lock);
                    }
                    BootClaim::Ready { .. } => {}
                    BootClaim::Unlocked { .. } => panic!("no one should time out"),
                },
            );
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
    let got = claim_boot_for(true, &entry, quick(500), ready_of(&entry), &cancel);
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
