//! The per-entry boot lock: `.<entry>.booting` in the store root, created atomically (a hard link of a written temp file, so a
//! reader never sees a half-written lock) and holding `pid host start-unix-seconds`. Dot-prefixed, so eviction never counts it.
//!
//! `claim` is called before a cold boot that will publish the entry. Held by another live process, it waits for the entry to
//! appear (the caller restores it as a hit). An entry that already exists with no lock held is not a hit: the caller decided to boot
//! (a forced fresh boot, a bad cache retried), so it claims the lock and boots; only a wait on another process ends in a restore. Held by a dead process (same host, pid gone) or for longer than the deadline, the
//! lock is stale and is taken over. Every path ends at the deadline and falls back to booting without the lock, as before.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long a claim waits, and how often it looks.
#[derive(Clone, Copy)]
pub struct BootWait {
    pub poll: Duration,
    pub deadline: Duration,
}

impl BootWait {
    /// 250 ms polls; the deadline is `DIGI_SNAPSHOT_BOOT_WAIT_S`. Default 3600, a last-resort backstop, not the limit of a boot: a holder
    /// whose pid is gone is taken over at once, and a live holder is a boot that moves, since the daemon's no-progress watchdog (the
    /// test rig's, `DIGI_NO_PROGRESS_MS`) ends a stalled one. A cold boot took 85 to 117 s on a busy machine and 629 s at host load 30,
    /// so a wall deadline of that size made waiters take over a boot that was still advancing.
    pub fn from_env() -> Self {
        let secs = std::env::var("DIGI_SNAPSHOT_BOOT_WAIT_S")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(3600);
        Self {
            poll: Duration::from_millis(250),
            deadline: Duration::from_secs(secs),
        }
    }
}

/// A held boot lock; dropping it releases the lock (when it is still ours).
pub struct BootLock {
    path: PathBuf,
    token: String,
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
pub fn claim_boot(
    entry: &Path,
    wait: BootWait,
    ready: impl Fn() -> bool,
    cancel: &AtomicBool,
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
                if let Some(seen) = stale_content(&lock_path, wait.deadline) {
                    take_over(&lock_path, &seen);
                    continue;
                }
                waited_on_other = true;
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
) -> BootClaim {
    if fresh {
        return BootClaim::Unlocked {
            waited: Duration::ZERO,
        };
    }
    claim_boot(entry, wait, ready, cancel)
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
        }),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(Create::Held),
        Err(e) => Err(Create::Unwritable(e)),
    }
}

/// The content of a stale lock: dead holder (this host, pid gone), older than the deadline, or unreadable for as long. A lock that
/// vanished is not stale.
fn stale_content(lock: &Path, deadline: Duration) -> Option<String> {
    let content = fs::read_to_string(lock).ok()?;
    is_stale_content(&content, deadline).then_some(content)
}

fn is_stale_content(content: &str, deadline: Duration) -> bool {
    let mut parts = content.split_whitespace();
    let (pid, host_name, started) = (
        parts.next().and_then(|p| p.parse::<i32>().ok()),
        parts.next(),
        parts.next().and_then(|t| t.parse::<u64>().ok()),
    );
    if started.is_none_or(|t| Duration::from_secs(now_secs().saturating_sub(t)) >= deadline) {
        return true;
    }
    match (pid, host_name) {
        (Some(pid), Some(h)) if h == host() => !pid_alive(pid),
        (None, _) => true,
        _ => false,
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
/// files older than the deadline. Run when the store is pruned, so the load path scans nothing.
pub(super) fn clean_leftovers(root: &Path, deadline: Duration) {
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
            if let Some(seen) = stale_content(&path, deadline) {
                take_over(&path, &seen);
            }
        } else if (name.contains(".tmp-") || name.contains(".stale-"))
            && item.metadata().is_ok_and(|m| m.is_file())
            && item
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age >= deadline)
        {
            let _ = fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests;
