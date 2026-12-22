//! The per-entry boot lock: `.<entry>.booting` in the store root, created atomically (a hard link of a written temp file, so a
//! reader never sees a half-written lock) and holding `pid host start-unix-seconds`. Dot-prefixed, so eviction never counts it.
//!
//! `claim` is called before a cold boot that will publish the entry. Held by another live process, it waits for the entry to
//! appear (the caller restores it as a hit). An entry that already exists with no lock held is not a hit: the caller decided to boot
//! (a forced fresh boot, a bad cache retried), so it claims the lock and boots; only a wait on another process ends in a restore.
//! The holder refreshes the lock file's mtime as its boot advances (`BootLock::progress`, rate limited), so a waiter keeps waiting
//! while the mtime is fresh and takes the lock over when it has not changed for `STALE_S` (a stalled holder), or at once when the
//! holder's pid is gone (same host). `DIGI_SNAPSHOT_BOOT_WAIT_S` only caps a whole wait (unset: no cap); at the cap the claim boots
//! without the lock.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A held lock whose file has not been touched for this long is a stalled boot: its waiters take it over.
pub const STALE_S: u64 = 60;
/// The holder touches its lock at most this often while its boot advances (well inside `STALE_S`).
const TOUCH_EVERY: Duration = Duration::from_secs(3);
/// A `.tmp-*` or `.stale-*` leftover of a killed process is removed by a prune after this age.
const LEFTOVER_AGE: Duration = Duration::from_secs(3600);

/// How long a claim waits, and how often it looks.
#[derive(Clone, Copy)]
pub struct BootWait {
    pub poll: Duration,
    /// A cap on the whole wait; `Duration::MAX` is none (the boot of a live holder takes as long as it advances).
    pub deadline: Duration,
    /// How long a lock file may stay untouched before its holder counts as stalled.
    pub stale: Duration,
}

impl BootWait {
    /// 250 ms polls; the cap on a whole wait is `DIGI_SNAPSHOT_BOOT_WAIT_S` when set, else none.
    pub fn from_env() -> Self {
        let deadline = std::env::var("DIGI_SNAPSHOT_BOOT_WAIT_S")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map_or(Duration::MAX, Duration::from_secs);
        Self {
            poll: Duration::from_millis(250),
            deadline,
            stale: Duration::from_secs(STALE_S),
        }
    }
}

/// A held boot lock; dropping it releases the lock (when it is still ours).
pub struct BootLock {
    path: PathBuf,
    token: String,
    last_touch: Mutex<Instant>,
}

impl BootLock {
    /// The boot advanced: refresh the lock file's mtime (at most every `TOUCH_EVERY`), so waiters see a holder that moves.
    pub fn progress(&self) {
        let mut last = self.last_touch.lock().unwrap_or_else(|e| e.into_inner());
        if last.elapsed() < TOUCH_EVERY {
            return;
        }
        *last = Instant::now();
        touch(&self.path);
    }
}

fn touch(path: &Path) {
    if let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

impl Drop for BootLock {
    fn drop(&mut self) {
        if fs::read_to_string(&self.path).is_ok_and(|c| c == self.token) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// What a claim gives.
pub enum BootClaim {
    /// This process boots and publishes; the lock stays held until dropped.
    Boot(BootLock),
    /// The entry appeared while another process booted it: restore it. `waited` is how long this claim waited.
    Ready { waited: Duration },
    /// No lock (deadline passed, cancelled, or the store is unwritable): boot as without the lock.
    Unlocked { waited: Duration },
}

/// Claim the right to boot `entry` of the store. `ready` tells whether the entry is published; `cancel` ends a wait early.
/// `on_wait` is called on every look while another process holds the lock, with how far its boot has advanced: the lock file's
/// mtime in milliseconds since the epoch, which grows each time the holder touches it and stops when the holder does.
pub fn claim_boot(
    entry: &Path,
    wait: BootWait,
    ready: impl Fn() -> bool,
    cancel: &AtomicBool,
    on_wait: impl Fn(u64),
) -> BootClaim {
    let Some(lock_path) = lock_path(entry) else {
        return BootClaim::Unlocked {
            waited: Duration::ZERO,
        };
    };
    let started = Instant::now();
    // Set once this claim has seen a lock held by another process and slept on it: only then is a published entry that process's.
    let mut waited_on_other = false;
    loop {
        let waited = started.elapsed();
        if waited_on_other && ready() {
            return BootClaim::Ready { waited };
        }
        match try_create(&lock_path) {
            Ok(lock) => {
                // The holder may have published and released between the last check and the create.
                if waited_on_other && ready() {
                    drop(lock);
                    return BootClaim::Ready { waited };
                }
                return BootClaim::Boot(lock);
            }
            Err(Create::Held) => {
                if let Some(seen) = stale_content(&lock_path, wait.stale) {
                    take_over(&lock_path, &seen);
                    continue;
                }
                waited_on_other = true;
                on_wait(holder_advance(&lock_path));
            }
            Err(Create::Unwritable(e)) => {
                eprintln!(
                    "snapshot: cannot take the boot lock {}: {e}; booting without it",
                    lock_path.display()
                );
                return BootClaim::Unlocked { waited };
            }
        }
        if waited >= wait.deadline || cancel.load(Ordering::Relaxed) {
            return BootClaim::Unlocked { waited };
        }
        std::thread::sleep(wait.poll);
    }
}

/// `claim_boot` for a load: one that forces a fresh boot (`fresh`: an explicit cold start, a card overlay or kept RAM to apply)
/// claims nothing and never restores, so only the loads that can publish for others claim.
pub fn claim_boot_for(
    fresh: bool,
    entry: &Path,
    wait: BootWait,
    ready: impl Fn() -> bool,
    cancel: &AtomicBool,
    on_wait: impl Fn(u64),
) -> BootClaim {
    if fresh {
        return BootClaim::Unlocked {
            waited: Duration::ZERO,
        };
    }
    claim_boot(entry, wait, ready, cancel, on_wait)
}

/// How far the holder's boot has advanced: the lock file's mtime in milliseconds since the epoch (0 when it cannot be read).
fn holder_advance(lock: &Path) -> u64 {
    fs::metadata(lock)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

fn lock_path(entry: &Path) -> Option<PathBuf> {
    let name = entry.file_name()?.to_string_lossy().into_owned();
    Some(entry.with_file_name(format!(".{name}.booting")))
}

enum Create {
    Held,
    /// The lock cannot be written at all (the store dir cannot be made, a read-only store): the reason, for the log.
    Unwritable(std::io::Error),
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A name part no other call shares, in this process or another: two daemons in one process (a test) must not collide on a temp name.
fn unique() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

fn host() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: the buffer is valid for its length; gethostname writes at most that many bytes.
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len() - 1) };
    if rc != 0 {
        return "unknown".into();
    }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).replace(char::is_whitespace, "_")
}

fn try_create(lock: &Path) -> Result<BootLock, Create> {
    let token = format!("{} {} {}", std::process::id(), host(), now_secs());
    // The store dir does not exist before its first entry: the lock is the first thing written there.
    if let Some(parent) = lock.parent() {
        fs::create_dir_all(parent).map_err(Create::Unwritable)?;
    }
    let tmp = lock.with_extension(format!("tmp-{}", unique()));
    fs::write(&tmp, &token).map_err(Create::Unwritable)?;
    let linked = fs::hard_link(&tmp, lock);
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(BootLock {
            path: lock.to_path_buf(),
            token,
            last_touch: Mutex::new(Instant::now()),
        }),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(Create::Held),
        Err(e) => Err(Create::Unwritable(e)),
    }
}

/// The content of a stale lock: dead holder (this host, pid gone), untouched for `stale` (its boot stopped advancing), or unreadable.
/// A lock that vanished is not stale.
fn stale_content(lock: &Path, stale: Duration) -> Option<String> {
    let content = fs::read_to_string(lock).ok()?;
    let untouched = fs::metadata(lock)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_none_or(|age| age >= stale);
    is_stale_content(&content, untouched).then_some(content)
}

/// `untouched`: the lock file's mtime is older than the stale window.
fn is_stale_content(content: &str, untouched: bool) -> bool {
    let mut parts = content.split_whitespace();
    let (pid, host_name) = (
        parts.next().and_then(|p| p.parse::<i32>().ok()),
        parts.next(),
    );
    match (pid, host_name) {
        (None, _) => true,
        (Some(pid), Some(h)) if h == host() && !pid_alive(pid) => true,
        _ => untouched,
    }
}

fn pid_alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks the process exists.
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Rename the stale lock aside (one taker wins the rename), then remove it. The rename takes whatever is at the path, which may be
/// a fresh lock a faster taker created after the stale file was inspected: when the renamed file is not the one inspected, put it
/// back (a hard link, which fails only when yet another lock exists) instead of removing it.
fn take_over(lock: &Path, seen: &str) {
    let aside = lock.with_extension(format!("stale-{}", unique()));
    if fs::rename(lock, &aside).is_err() {
        return;
    }
    if fs::read_to_string(&aside).is_ok_and(|c| c != seen) {
        let _ = fs::hard_link(&aside, lock);
    }
    let _ = fs::remove_file(&aside);
}

/// Remove what a dead or stuck boot left in the store root: a stale `.<entry>.booting` and `.<entry>.tmp-*` or `.<entry>.stale-*`
/// files older than `LEFTOVER_AGE`. Run when the store is pruned, so the load path scans nothing.
pub(super) fn clean_leftovers(root: &Path, stale: Duration) {
    let Ok(dir) = fs::read_dir(root) else {
        return;
    };
    for item in dir.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let path = item.path();
        if !name.starts_with('.') {
            continue;
        }
        if name.ends_with(".booting") {
            if let Some(seen) = stale_content(&path, stale) {
                take_over(&path, &seen);
            }
        } else if (name.contains(".tmp-") || name.contains(".stale-"))
            && item.metadata().is_ok_and(|m| m.is_file())
            && item
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age >= LEFTOVER_AGE)
        {
            let _ = fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests;
