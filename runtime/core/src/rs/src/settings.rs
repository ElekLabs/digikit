//! digikit's settings store at run time (docs/design/digikit-store.md, "The settings record"; the format is `dkrt_sdk::settings`).
//!
//! One record in RAM (8 KiB, `DKRT_SETTINGS`), read at the boot from the two copies on the card (the valid one with the higher `seq`). `put` and
//! `remove` change the RAM record and mark it dirty; `tick` (every UI-loop pass) writes it once nothing has changed for `DELAY_BLOCKS` blocks (2 s):
//! to the copy that is not current, with `seq + 1`, through `block_write` (the range and ownership checks of finding 46), and only the sectors the
//! record needs. A power cut in the write leaves the current copy valid. Unloaded modules keep their entries (nothing is removed but by `remove`).
//!
//! Callers: the UI task (the menu, `core/rows`) and the mailbox test commands. Not for interrupts or the MIDI task: the record is one buffer.
//! The C ABI for core modules is `dkrt_settings_put` and `dkrt_settings_flush` (the menu's).
//! A `.dkm` module uses `dk_settings_open`, `dk_settings_get`, `dk_settings_put` and `dk_settings_remove` (`module_*` below): the runtime
//! stores its keys as `<module name>/<key>`, so a module reaches its own prefix only. There is no task check: `dk_settings_put` and `dk_settings_remove`
//! must be called from the UI task (a menu, `tick`, `init`), not from a host command handler (MIDI task) or an interrupt.
use crate::{platform::block_read, block_write, card, dlog};
use core::ptr::{addr_of, addr_of_mut, read_volatile};
use dkrt_sdk::proto::*;
use dkrt_sdk::settings as set;
use dkrt_sdk::store::Io;
use dkrt_sdk::*;

/// Blocks (1500 a second) with no change before the record is written: 2 s. Without the firmware's block counter the UI-loop passes count instead
/// (`DELAY_PASSES`: about 8 s at the loop's measured 30 to 32 passes a second, docs/findings/37-boot-load.md).
pub const DELAY_BLOCKS: u32 = 3000;
const DELAY_PASSES: u32 = 240;
/// Failed writes after which the record is left dirty no more (the next change tries again).
const RETRIES: u32 = 3;
/// UI-loop passes after which a block counter that has not moved is taken for dead and the record is written anyway (as the boot counter's rule).
const DEAD_PASSES: u32 = 1800;

#[repr(C, align(16))]
pub struct Area([u8; set::AREA]);
/// The record, in RAM (a proof can peek it). The boot's card read DMAs into it, so the proofs' write-watch leaves it out, as the staging buffer.
#[no_mangle]
pub static mut DKRT_SETTINGS: Area = Area([0; set::AREA]);

#[repr(C, align(16))]
pub struct Sec([u8; 512]);
/// The first sector of a copy, read at the boot to choose the copy (a DMA target, like `DKRT_SECBUF`).
#[no_mangle]
pub static mut DKRT_SETTINGS_HDR: Sec = Sec([0; 512]);

/// The state of the record (a proof can peek it).
#[repr(C)]
pub struct State {
    /// 1 once the record is in RAM (read at the boot, or empty).
    pub loaded: u32,
    /// The copy the card's current record is in (0 = A, 1 = B, `set::NONE`: none) and its `seq`.
    pub copy: u32,
    pub card_seq: u32,
    /// 1 when the RAM record holds a change the card does not, and the time of the last change (blocks, or UI-loop passes without a block counter).
    pub dirty: u32,
    pub changed: u32,
    /// Writes done, writes that failed in a row, the last write's result and copies found damaged at the load.
    pub writes: u32,
    pub fails: u32,
    pub last_result: i32,
    pub damaged: u32,
    /// UI-loop passes (the clock when there is no block counter) and the pass of the last change.
    pub passes: u32,
    pub changed_pass: u32,
    /// 1 when the settings store is off: the store of the card reaches into the settings area (written before the area existed) or its headers do not read.
    /// Nothing is read from or written to the area then; `put` and `remove` answer `E_SET_OFF`.
    pub off: u32,
}

impl State {
    /// The state of a fresh start: nothing loaded, no copy, nothing changed. `DKRT_SET` starts as this, and a host test boots again from it.
    pub const INITIAL: State = State {
        loaded: 0,
        copy: set::NONE,
        card_seq: 0,
        dirty: 0,
        changed: 0,
        writes: 0,
        fails: 0,
        last_result: 0,
        damaged: 0,
        passes: 0,
        changed_pass: 0,
        off: 0,
    };
}

#[no_mangle]
pub static mut DKRT_SET: State = State::INITIAL;

fn state() -> &'static mut State {
    unsafe { &mut *addr_of_mut!(DKRT_SET) }
}

fn area() -> &'static mut [u8; set::AREA] {
    unsafe { &mut (*addr_of_mut!(DKRT_SETTINGS)).0 }
}

unsafe extern "C" fn rd(sector: u32, bytes: u32, buf: *mut u8) -> i32 {
    block_read(sector, bytes, buf)
}

unsafe extern "C" fn wr(sector: u32, bytes: u32, buf: *mut u8) -> i32 {
    block_write(sector, bytes, buf as *const u8)
}

fn io() -> Io {
    Io { rd, wr }
}

/// The time now and the delay in the same unit: blocks when the firmware's counter is there, else UI-loop passes.
unsafe fn clock() -> (u32, u32) {
    match crate::platform::fw_blocks() {
        Some(b) => (b, DELAY_BLOCKS),
        None => (state().passes, DELAY_PASSES),
    }
}

/// Read the card's two copies into the RAM record (the boot hook, after `card::check`). A card with no store (too small) has an empty record that
/// is never written. Logs `SETTINGS_LOAD`.
pub unsafe fn load() {
    let s = state();
    s.loaded = 1;
    s.dirty = 0;
    s.fails = 0;
    s.off = 0;
    if card::state() == CARD_TOO_SMALL {
        set::init(&mut area()[..], 0);
        s.copy = set::NONE;
        s.card_seq = 0;
        return;
    }
    // An older store (written before the settings area, with header B 32 sectors further on) may have a table or a file where the settings copies
    // and header B are now: `store::open` checks that nothing reaches into the tail (and so does every later open, before a commit). No store header
    // at all is a card with no files; a header that does not read or reaches into the tail turns the settings store off: nothing is read or written.
    let opened = if crate::store_writer::acquire() {
        let r = crate::store::open();
        crate::store_writer::unlock();
        r.map(|_| ())
    } else {
        Err(E_BUSY)
    };
    if let Err(e) = opened {
        if e == E_BUSY {
            // the store was in use (an SDK write on the I/O task) for the whole wait: not a damaged store. Nothing is decided; the next call of `ensure` loads again.
            s.loaded = 0;
            return;
        }
        if e != E_NOT_FOUND {
            set::init(&mut area()[..], 0);
            s.copy = set::NONE;
            s.card_seq = 0;
            s.off = 1;
            dlog::ev(logk::SETTINGS_LOAD, logk::F_ERROR, [4, set::NONE, 0, e as u32, 0]);
            return;
        }
    }
    let r = set::load(&io(), &crate::store::layout(), addr_of_mut!(DKRT_SETTINGS_HDR) as *mut u8, area());
    match r {
        Ok(l) => {
            s.copy = l.copy;
            s.card_seq = l.seq;
            s.damaged = l.damaged;
            let n = count_entries();
            let state = load_state(l.copy, l.damaged);
            let e = if l.damaged != 0 { logk::F_ERROR } else { dlog::INFO };
            dlog::ev(logk::SETTINGS_LOAD, e, [state, l.copy, l.seq, l.used, n]);
        }
        Err(e) => {
            s.copy = set::NONE;
            s.card_seq = 0;
            dlog::ev(logk::SETTINGS_LOAD, logk::F_ERROR, [3, set::NONE, 0, e as u32, 0]);
        }
    }
}

/// Is the settings store off (see `State::off`)?
pub unsafe fn is_off() -> bool {
    ensure();
    state().off != 0
}

unsafe fn ensure() {
    if read_volatile(addr_of!(DKRT_SET.loaded)) == 0 {
        load();
    }
}

fn count_entries() -> u32 {
    let a = area();
    let u = set::used(&a[..]);
    let mut n = 0;
    let mut it = set::iter(&a[..], u);
    while it.next().is_some() {
        n += 1;
    }
    n
}

unsafe fn touch() {
    let s = state();
    s.dirty = 1;
    s.fails = 0;
    s.changed = clock().0;
    s.changed_pass = s.passes;
}

/// Copy the value of `key` into `out`: its length, or `E_SET_NOKEY`, `E_SET_KEY`, `E_SET_VALUE` (`out` too small).
pub unsafe fn get(key: &[u8], out: &mut [u8]) -> i32 {
    ensure();
    if state().off != 0 {
        return E_SET_OFF;
    }
    set::get(&area()[..], key, out)
}

/// Set `key` to `value`: 0, or `E_SET_KEY`, `E_SET_VALUE`, `E_SET_FULL`. A value the key already has changes nothing (and writes nothing).
pub unsafe fn put(key: &[u8], value: &[u8]) -> i32 {
    ensure();
    if state().off != 0 {
        return E_SET_OFF;
    }
    match set::put(&mut area()[..], key, value) {
        Ok(true) => {
            touch();
            OK
        }
        Ok(false) => OK,
        Err(e) => e,
    }
}

/// Can the record take `key` set to a value of `value_len` bytes now? 0, or what `put` would answer (`E_SET_OFF`, `E_SET_KEY`, `E_SET_VALUE`, `E_SET_FULL`). Changes nothing.
/// `module_put` asks this before it writes the settings overlay, so the record's write that follows cannot refuse for these reasons.
pub unsafe fn fits(key: &[u8], value_len: usize) -> i32 {
    ensure();
    if state().off != 0 {
        return E_SET_OFF;
    }
    match set::fits(&area()[..], key, value_len) {
        Ok(()) => OK,
        Err(e) => e,
    }
}

/// Can the record take a `remove` of `key` now? 0, or what `remove` would answer (`E_SET_OFF`, `E_SET_KEY`). Changes nothing.
pub unsafe fn can_remove(key: &[u8]) -> i32 {
    ensure();
    if state().off != 0 {
        return E_SET_OFF;
    }
    if !set::valid_key(key) {
        return E_SET_KEY;
    }
    OK
}

/// Remove `key`: 0 (also when it was not there), or `E_SET_KEY`.
pub unsafe fn remove(key: &[u8]) -> i32 {
    ensure();
    if state().off != 0 {
        return E_SET_OFF;
    }
    match set::remove(&mut area()[..], key) {
        Ok(true) => {
            touch();
            OK
        }
        Ok(false) => OK,
        Err(e) => e,
    }
}

/// The record's size now (header and entries) and the area of one copy: the CAPACITY entry.
pub unsafe fn capacity() -> (u32, u32) {
    ensure();
    if state().off != 0 {
        return (0, 0);
    }
    (set::AREA as u32, set::used(&area()[..]) as u32)
}

/// The record for the SETTINGS command: (flags, the card's current copy, its `seq`, the record's bytes). Flag bit 0: the RAM record has changes that the
/// card does not hold yet (its header then carries the card's `seq`). `None`: no valid copy on the card and nothing changed (no record).
pub unsafe fn snapshot() -> Option<(u8, u32, u32, &'static [u8])> {
    ensure();
    let s = state();
    if s.off != 0 || (s.copy == set::NONE && s.dirty == 0) {
        return None;
    }
    let a = area();
    if s.dirty != 0 {
        set::seal(&mut a[..], s.card_seq);
    }
    Some((s.dirty as u8, s.copy, s.card_seq, &a[..set::used(&a[..])]))
}

/// Write the RAM record to the copy that is not current, with `seq + 1`. Returns the result (0, or `E_WRITE`, `E_RANGE`, `E_CARD_RO`).
pub unsafe fn flush() -> i32 {
    ensure();
    let s = state();
    if s.off != 0 {
        return E_SET_OFF;
    }
    let (target, seq) = next_write(s.copy, s.card_seq);
    set::seal(&mut area()[..], seq);
    let r = set::write(&io(), &crate::store::layout(), target, area());
    s.last_result = r;
    let used = set::used(&area()[..]) as u32;
    dlog::ev(logk::SETTINGS_WRITE, if r == OK { dlog::INFO } else { logk::F_ERROR }, [target, seq, used, r as u32, 0]);
    if r == OK {
        s.copy = target;
        s.card_seq = seq;
        s.dirty = 0;
        s.fails = 0;
        s.writes = s.writes.wrapping_add(1);
    } else if r == E_CARD_RO || r == E_RANGE {
        // the runtime may not write this card: the record holds until the next boot
        s.dirty = 0;
    } else {
        s.fails += 1;
        if s.fails >= RETRIES {
            s.dirty = 0;
        } else {
            s.changed = clock().0;
            s.changed_pass = s.passes;
        }
    }
    r
}

/// Every UI-loop pass: write the record when it has been quiet for the delay.
pub unsafe fn tick() {
    let s = state();
    s.passes = s.passes.wrapping_add(1);
    if s.dirty == 0 {
        return;
    }
    let (now, delay) = clock();
    if write_due(now, s.changed, delay, s.passes, s.changed_pass) {
        flush();
    }
}

/// The `SETTINGS_LOAD` state of what the boot found: 0 no valid copy, 1 a copy loaded, 2 a copy is damaged and the other one was taken.
fn load_state(copy: u32, damaged: u32) -> u32 {
    if copy == set::NONE {
        0
    } else if damaged != 0 {
        2
    } else {
        1
    }
}

/// The copy and the `seq` of the next write: the copy that is not current (A when none is), with the card's `seq` + 1.
fn next_write(copy: u32, card_seq: u32) -> (u32, u32) {
    (if copy == 0 { 1 } else { 0 }, card_seq.wrapping_add(1))
}

/// Is the record due: quiet for `delay` (in the clock's unit), or the UI loop ran `DEAD_PASSES` passes since the last change (a block counter that
/// does not move)?
fn write_due(now: u32, changed: u32, delay: u32, passes: u32, changed_pass: u32) -> bool {
    now.wrapping_sub(changed) >= delay || passes.wrapping_sub(changed_pass) >= DEAD_PASSES
}

unsafe fn key_of<'a>(key: *const u8) -> &'a [u8] {
    let mut n = 0;
    while n <= set::KEY_MAX && *key.add(n) != 0 {
        n += 1;
    }
    core::slice::from_raw_parts(key, n)
}

/// `dkrt_settings_put(key, value, len)`: set `key` (NUL-terminated) to the `len` bytes at `value`: 0, or `E_SET_KEY`, `E_SET_VALUE`, `E_SET_FULL`.
/// The card is written about 2 s after the last change. UI task.
#[no_mangle]
pub unsafe extern "C" fn dkrt_settings_put(key: *const u8, value: *const u8, len: u32) -> i32 {
    crate::state::init_once();
    if len as usize > set::VALUE_MAX {
        return E_SET_VALUE;
    }
    put(key_of(key), core::slice::from_raw_parts(value, len as usize))
}

// ---- the API of a .dkm module (api 1.9) --------------------------------------------------------------------------------------

/// `dk_settings_open`: the module's handle, only inside its `init` (the check of `dk_files_open`). The handle is the module's record index + 1: the
/// same module gets the same handle every time. `E_NOT_FOUND` outside `init`.
pub unsafe extern "C" fn module_client() -> i32 {
    let source = dlog::current_source();
    if source == 0 {
        return E_NOT_FOUND;
    }
    let rec = source as usize - 1;
    // a service file reads the device scope through the core, not through a module handle
    if rec >= dkrt_abi::REC_CEIL || !crate::hooks::files_in_init(rec) {
        return E_NOT_FOUND;
    }
    // the module reads its settings in `init`: a change of what they return reloads it (`settings_reload`)
    crate::hooks::settings_opened(rec);
    rec as i32 + 1
}

/// The stored key `<module name>/<key>` for `client` and the NUL-terminated `key`: the module name comes from the handle's record, never from the
/// caller. A handle that is 0, past the table or of a record that is not loaded (and not inside its `init`) is stale: `E_SET_KEY`, the settings
/// argument error, as for a key that breaks the rules. The prefix stops mistakes, not hostile code: modules are native code with no memory protection.
unsafe fn module_stored_key(client: u32, key: *const u8, out: &mut [u8; set::KEY_MAX]) -> Result<usize, i32> {
    if client == 0 || client as usize > dkrt_abi::REC_CEIL || key.is_null() {
        return Err(E_SET_KEY);
    }
    let Some(m) = crate::module_entries::ModuleEntries::loaded(client as usize - 1) else {
        return Err(E_SET_KEY);
    };
    let name = core::slice::from_raw_parts(m.name.as_ptr(), dkrt_abi::mem::cstr_len(m.name.as_ptr(), 31));
    match set::module_key(name, key_of(key), out) {
        Some(n) => Ok(n),
        None => Err(E_SET_KEY),
    }
}

/// The module id of a settings handle (the name of its record), as `module_stored_key` takes it: `None` for a handle that is 0, past the table or of a record that is not loaded.
unsafe fn module_id<'a>(client: u32) -> Option<&'a [u8]> {
    if client == 0 || client as usize > dkrt_abi::REC_CEIL {
        return None;
    }
    let m = crate::module_entries::ModuleEntries::loaded(client as usize - 1)?;
    Some(core::slice::from_raw_parts(m.name.as_ptr(), dkrt_abi::mem::cstr_len(m.name.as_ptr(), 31)))
}

/// `settings_get`: the length of the value (0 is valid), `E_SET_NOKEY`, `E_SET_VALUE` (`cap` too small: nothing is written), `E_SET_KEY` (bad handle or
/// key), `E_SET_OFF`. In `init` and in the UI task. With a settings overlay set the overlay's value is the answer when it holds one (`settings_overlay`), else the record's.
pub unsafe extern "C" fn module_get(client: u32, key: *const u8, out: *mut u8, cap: u32) -> i32 {
    let mut k = [0u8; set::KEY_MAX];
    let n = match module_stored_key(client, key, &mut k) {
        Ok(n) => n,
        Err(e) => return e,
    };
    if out.is_null() && cap != 0 {
        return E_SET_KEY;
    }
    let mut none = [0u8; 0];
    let buf: &mut [u8] = if cap == 0 { &mut none } else { core::slice::from_raw_parts_mut(out, cap as usize) };
    if let Some(id) = module_id(client) {
        if let Some(r) = crate::hooks::overlay_get(id, key_of(key), buf) {
            return r;
        }
    }
    get(&k[..n], buf)
}

/// `settings_put`: 0, or `E_SET_KEY` (bad handle or key, or `value` null with `len` above 0), `E_SET_VALUE` (over 1024 bytes), `E_SET_FULL`, `E_SET_OFF`. UI task. The order is:
/// first the record is asked whether it can take the change (`fits`: key, value size, room after replacing the key's entry, settings on); a refusal is the answer and nothing
/// is written. Then the settings overlay (if set) takes the value; its refusal (any answer `settings_overlay::put` passes through) is the answer, with the record unchanged.
/// Last the record takes it, which cannot refuse for the reasons `fits` checked. So a module that gets an error reads back what it read before.
pub unsafe extern "C" fn module_put(client: u32, key: *const u8, value: *const u8, len: u32) -> i32 {
    let mut k = [0u8; set::KEY_MAX];
    let n = match module_stored_key(client, key, &mut k) {
        Ok(n) => n,
        Err(e) => return e,
    };
    if len as usize > set::VALUE_MAX {
        return E_SET_VALUE;
    }
    if value.is_null() && len != 0 {
        return E_SET_KEY;
    }
    let v: &[u8] = if len == 0 { &[] } else { core::slice::from_raw_parts(value, len as usize) };
    let r = fits(&k[..n], v.len());
    if r != OK {
        return r;
    }
    if let Some(id) = module_id(client) {
        let r = crate::hooks::overlay_put(id, key_of(key), v);
        if r != OK {
            return r;
        }
    }
    put(&k[..n], v)
}

/// `settings_remove`: 0 (also when the key was not there), or `E_SET_KEY` (bad handle or key), `E_SET_OFF`. UI task. The order is: the record is asked whether it can take the
/// remove (`can_remove`: key valid, settings on); a refusal is the answer and nothing changes. Then the key leaves the settings overlay (a refusal the overlay passes through is
/// the answer, the record unchanged); last the record drops it. A module that gets an error still reads the value it read before.
pub unsafe extern "C" fn module_remove(client: u32, key: *const u8) -> i32 {
    let mut k = [0u8; set::KEY_MAX];
    let n = match module_stored_key(client, key, &mut k) {
        Ok(n) => n,
        Err(e) => return e,
    };
    let r = can_remove(&k[..n]);
    if r != OK {
        return r;
    }
    if let Some(id) = module_id(client) {
        let r = crate::hooks::overlay_remove(id, key_of(key));
        if r != OK {
            return r;
        }
    }
    remove(&k[..n])
}

/// Write the record now when it has changes the card does not hold: 0 (also when nothing was changed), or `E_WRITE`, `E_RANGE`, `E_CARD_RO`, `E_SET_OFF`. UI task.
pub unsafe fn flush_if_dirty() -> i32 {
    ensure();
    if state().off != 0 {
        return E_SET_OFF;
    }
    if state().dirty == 0 {
        return OK;
    }
    flush()
}

/// `dkrt_settings_flush()`: write the record to the card now when it has changes the card does not hold (a menu does this before it restarts, so the change is not lost
/// to the 2 s delay; `dkrt_restart` does it too): 0 (also when nothing was changed), or `E_WRITE`, `E_RANGE`, `E_CARD_RO`, `E_SET_OFF`. UI task.
#[no_mangle]
pub unsafe extern "C" fn dkrt_settings_flush() -> i32 {
    crate::state::init_once();
    flush_if_dirty()
}

/// The mailbox test commands: `arg` = `u8 key_len`, the key, `u8 value_len`, the value (96 bytes in all). `CMD_SETTINGS_GET` answers the value's
/// length and leaves the value in `arg`; `CMD_SETTINGS_PUT` and `CMD_SETTINGS_REMOVE` answer their result; `CMD_SETTINGS_FLUSH` writes now.
pub unsafe fn mailbox(cmd: u32, arg: *mut u8) -> i32 {
    if cmd == CMD_SETTINGS_FLUSH {
        return flush();
    }
    let kl = *arg as usize;
    if kl == 0 || 1 + kl + 1 > 96 {
        return E_SET_KEY;
    }
    let key = core::slice::from_raw_parts(arg.add(1), kl);
    let vl = *arg.add(1 + kl) as usize;
    if cmd == CMD_SETTINGS_PUT {
        if 1 + kl + 1 + vl > 96 {
            return E_SET_VALUE;
        }
        return put(key, core::slice::from_raw_parts(arg.add(2 + kl), vl));
    }
    if cmd == CMD_SETTINGS_REMOVE {
        return remove(key);
    }
    // CMD_SETTINGS_GET: the value comes back in `arg` from its start (the key is copied out first)
    let mut k = [0u8; set::KEY_MAX];
    if kl > set::KEY_MAX {
        return E_SET_KEY;
    }
    let mut i = 0;
    while i < kl {
        k[i] = key[i];
        i += 1;
    }
    let out = core::slice::from_raw_parts_mut(arg, 96);
    get(&k[..kl], out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_load_state_says_none_loaded_or_damaged() {
        assert_eq!(load_state(set::NONE, 0), 0, "no valid copy, nothing damaged");
        assert_eq!(load_state(set::NONE, 2), 0, "both copies damaged: still no record");
        assert_eq!(load_state(0, 0), 1);
        assert_eq!(load_state(1, 0), 1);
        assert_eq!(load_state(0, 1), 2, "A taken, B damaged");
        assert_eq!(load_state(1, 1), 2, "B taken, A damaged");
    }

    #[test]
    fn the_next_write_goes_to_the_other_copy_with_the_next_seq() {
        assert_eq!(next_write(0, 4), (1, 5));
        assert_eq!(next_write(1, 9), (0, 10));
        assert_eq!(next_write(set::NONE, 0), (0, 1), "no valid copy: A, seq 1");
        assert_eq!(next_write(1, u32::MAX), (0, 0), "the seq wraps");
    }

    #[test]
    fn a_change_is_written_once_it_has_been_quiet_for_the_delay() {
        let (changed, delay) = (1000u32, 3000u32);
        assert!(!write_due(changed, changed, delay, 5, 5), "right after the change");
        assert!(!write_due(changed + delay - 1, changed, delay, 5, 5));
        assert!(write_due(changed + delay, changed, delay, 5, 5));
        // the clock wraps between the change and now
        let near_end = u32::MAX - 100;
        assert!(!write_due(near_end.wrapping_add(delay - 1), near_end, delay, 5, 5));
        assert!(write_due(near_end.wrapping_add(delay), near_end, delay, 5, 5));
    }

    #[test]
    fn a_block_counter_that_does_not_move_is_taken_for_dead_after_many_passes() {
        let (changed, delay) = (7u32, 3000u32);
        assert!(!write_due(changed, changed, delay, DEAD_PASSES - 1, 0));
        assert!(write_due(changed, changed, delay, DEAD_PASSES, 0));
        assert!(!write_due(changed, changed, delay, 10 + DEAD_PASSES - 1, 10));
    }

    // ---- the settings overlay of the module calls (settings_overlay.rs) ---------------------------------------------------------------

    use crate::package::settings_overlay;
    use dkrt_abi::service::{SettingsOverlay, SETTINGS_OVERLAY_VERSION};
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::vec::Vec;

    /// The overlay's entries as the service holds them, `<id>/<key>`.
    static ENTRIES: Mutex<BTreeMap<Vec<u8>, Vec<u8>>> = Mutex::new(BTreeMap::new());
    unsafe fn full(id: *const u8, il: u32, key: *const u8, kl: u32) -> Vec<u8> {
        [core::slice::from_raw_parts(id, il as usize), b"/", core::slice::from_raw_parts(key, kl as usize)].concat()
    }
    unsafe extern "C" fn p_get(id: *const u8, il: u32, key: *const u8, kl: u32, out: *mut u8, cap: u32) -> i32 {
        match ENTRIES.lock().unwrap().get(&full(id, il, key, kl)) {
            None => E_SET_NOKEY,
            Some(v) if v.len() > cap as usize => E_SET_VALUE,
            Some(v) => {
                core::ptr::copy_nonoverlapping(v.as_ptr(), out, v.len());
                v.len() as i32
            }
        }
    }
    /// What the table's `put` answers instead of storing, when set.
    static PUT_ANSWER: Mutex<Option<i32>> = Mutex::new(None);
    unsafe extern "C" fn p_put(id: *const u8, il: u32, key: *const u8, kl: u32, v: *const u8, len: u32) -> i32 {
        if let Some(a) = *PUT_ANSWER.lock().unwrap() {
            return a;
        }
        ENTRIES.lock().unwrap().insert(full(id, il, key, kl), core::slice::from_raw_parts(v, len as usize).to_vec());
        0
    }
    /// What the table's `remove` answers after removing, when set.
    static REMOVE_ANSWER: Mutex<Option<i32>> = Mutex::new(None);
    unsafe extern "C" fn p_remove(id: *const u8, il: u32, key: *const u8, kl: u32) -> i32 {
        ENTRIES.lock().unwrap().remove(&full(id, il, key, kl));
        REMOVE_ANSWER.lock().unwrap().unwrap_or(0)
    }
    static SCOPE: SettingsOverlay = SettingsOverlay { version: SETTINGS_OVERLAY_VERSION, get: p_get, put: p_put, remove: p_remove };

    /// An empty settings record in RAM and a loaded module `test/m` at record 0 (handle 1); an overlay is set when `service`.
    pub(crate) unsafe fn setup(service: bool) {
        let s = state();
        s.loaded = 1;
        s.off = 0;
        // a test before this one may leave the record dirty; a flush would write to the card, whose layout this thread has not set
        s.dirty = 0;
        s.fails = 0;
        set::init(&mut area()[..], 0);
        ENTRIES.lock().unwrap().clear();
        *PUT_ANSWER.lock().unwrap() = None;
        *REMOVE_ANSWER.lock().unwrap() = None;
        let m = crate::module_entries::tests::host_module(0);
        m.used = 1;
        m.name = [0; 32];
        m.name[..6].copy_from_slice(b"test/m");
        if service {
            crate::dlog::set_source_for_test(1);
            settings_overlay::set(&SCOPE);
            crate::dlog::set_source_for_test(0);
        }
    }
    pub(crate) unsafe fn teardown() {
        settings_overlay::withdraw(0);
        crate::module_entries::tests::host_module(0).used = 0;
    }
    pub(crate) fn overlay_value(key: &[u8]) -> Option<Vec<u8>> {
        ENTRIES.lock().unwrap().get(key).cloned()
    }
    unsafe fn rd(key: &[u8]) -> i32 {
        let mut out = [0u8; 8];
        module_get(1, key.as_ptr(), out.as_mut_ptr(), 8)
    }

    #[test]
    fn without_the_service_module_settings_are_the_record_alone() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(false);
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"v".as_ptr(), 1), 0);
            assert_eq!(rd(b"k\0"), 1);
            assert_eq!(module_remove(1, b"k\0".as_ptr()), 0);
            assert_eq!(rd(b"k\0"), E_SET_NOKEY);
            assert!(ENTRIES.lock().unwrap().is_empty());
            teardown();
        }
    }

    /// A second loaded module `test/n` at record 1 (handle 2).
    unsafe fn second_module() {
        let m = crate::module_entries::tests::host_module(1);
        m.used = 1;
        m.name = [0; 32];
        m.name[..6].copy_from_slice(b"test/n");
    }

    #[test]
    fn the_same_key_of_two_modules_is_two_records_and_a_remove_leaves_the_other() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(false);
            second_module();
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"A1".as_ptr(), 2), 0);
            assert_eq!(module_put(2, b"k\0".as_ptr(), b"B2".as_ptr(), 2), 0);
            let mut out = [0u8; 8];
            assert_eq!(get(b"test/m/k", &mut out), 2);
            assert_eq!(&out[..2], b"A1");
            assert_eq!(get(b"test/n/k", &mut out), 2);
            assert_eq!(&out[..2], b"B2");
            assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 2);
            assert_eq!(&out[..2], b"A1");
            assert_eq!(module_get(2, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 2);
            assert_eq!(&out[..2], b"B2");
            assert_eq!(module_remove(2, b"k\0".as_ptr()), 0);
            assert_eq!(get(b"test/m/k", &mut out), 2, "removing the key of B leaves the key of A");
            assert_eq!(module_get(2, b"k\0".as_ptr(), out.as_mut_ptr(), 8), E_SET_NOKEY);
            crate::module_entries::tests::host_module(1).used = 0;
            teardown();
        }
    }

    #[test]
    fn a_module_key_that_breaks_the_rules_or_a_stale_handle_is_refused_and_writes_nothing() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(false);
            let dirty = state().dirty;
            // the stored key is `test/m/` and the key: 47 bytes at most, so 40 are the longest the module has
            let longest = [&[b'k'; 40][..], b"\0"].concat();
            let too_long = [&[b'k'; 41][..], b"\0"].concat();
            let writes = state().writes;
            for key in [&too_long[..], b"../test/n/k\0", b"a/../b\0", b"/other\0", b"has space\0", b"\0"] {
                let k = key.as_ptr();
                assert_eq!(module_put(1, k, b"x".as_ptr(), 1), E_SET_KEY, "put {key:?}");
                assert_eq!(module_get(1, k, [0u8; 8].as_mut_ptr(), 8), E_SET_KEY, "get {key:?}");
                assert_eq!(module_remove(1, k), E_SET_KEY, "remove {key:?}");
            }
            // a handle of no loaded module (0, an empty record, past the table) is the same refusal
            for handle in [0, 2, dkrt_abi::REC_CEIL as u32 + 1] {
                assert_eq!(module_put(handle, b"k\0".as_ptr(), b"x".as_ptr(), 1), E_SET_KEY, "handle {handle}");
            }
            assert_eq!(state().dirty, dirty, "nothing was written to the record");
            assert_eq!(flush_if_dirty(), OK);
            assert_eq!(state().writes, writes, "and no sector of the store was written");
            // the boundary: the longest legal key is taken, one byte more is not
            assert_eq!(module_put(1, longest.as_ptr(), b"x".as_ptr(), 1), 0, "40 bytes");
            assert_eq!(module_get(1, longest.as_ptr(), [0u8; 8].as_mut_ptr(), 8), 1);
            assert_eq!(module_put(1, too_long.as_ptr(), b"x".as_ptr(), 1), E_SET_KEY, "41 bytes");
            teardown();
        }
    }

    #[test]
    fn with_an_overlay_a_read_prefers_it_and_a_write_goes_to_both() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(true);
            // the record's value is the answer while the overlay holds none
            assert_eq!(put(b"test/m/k", b"rec"), 0);
            let mut out = [0u8; 8];
            assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 3);
            assert_eq!(&out[..3], b"rec");
            // the overlay's value wins
            ENTRIES.lock().unwrap().insert(b"test/m/k".to_vec(), b"proj".to_vec());
            assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 4);
            assert_eq!(&out[..4], b"proj");
            // a write: the record has the last used value and so has the overlay
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), 0);
            let mut rec = [0u8; 8];
            assert_eq!(get(b"test/m/k", &mut rec), 3);
            assert_eq!(&rec[..3], b"new");
            assert_eq!(ENTRIES.lock().unwrap().get(&b"test/m/k".to_vec()).map(|v| v.as_slice()), Some(&b"new"[..]));
            // a remove leaves neither
            assert_eq!(module_remove(1, b"k\0".as_ptr()), 0);
            assert_eq!(get(b"test/m/k", &mut rec), E_SET_NOKEY);
            assert!(ENTRIES.lock().unwrap().is_empty());
            teardown();
        }
    }

    #[test]
    fn a_write_the_overlay_refuses_leaves_the_record_unchanged() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(true);
            assert_eq!(put(b"test/m/k", b"old"), 0);
            *PUT_ANSWER.lock().unwrap() = Some(E_SET_FULL);
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), E_SET_FULL);
            let mut rec = [0u8; 8];
            assert_eq!(get(b"test/m/k", &mut rec), 3);
            assert_eq!(&rec[..3], b"old");
            // another answer is a refusal too: the record stays
            *PUT_ANSWER.lock().unwrap() = Some(dkrt_sdk::proto::E_STATE);
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), dkrt_sdk::proto::E_STATE);
            assert_eq!(get(b"test/m/k", &mut rec), 3);
            assert_eq!(&rec[..3], b"old");
            // the provider has nothing to layer now (`E_SET_OFF`): the record alone takes it
            *PUT_ANSWER.lock().unwrap() = Some(E_SET_OFF);
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), 0);
            assert_eq!(get(b"test/m/k", &mut rec), 3);
            assert_eq!(&rec[..3], b"new");
            teardown();
        }
    }

    /// Fill the record until it takes no further 900-byte value.
    unsafe fn fill_record() {
        let mut i = 0u32;
        loop {
            let key = std::format!("fill/{i}");
            if put(key.as_bytes(), &[7u8; 900]) != 0 {
                break;
            }
            i += 1;
        }
    }

    #[test]
    fn a_put_the_record_refuses_never_reaches_the_overlay() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(true);
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"old".as_ptr(), 3), 0);
            fill_record();
            // the record has no room for a value of 1000 bytes in place of 3: the module is told, and reads the old value from the overlay as before
            let big = [9u8; 1000];
            assert_eq!(module_put(1, b"k\0".as_ptr(), big.as_ptr(), 1000), E_SET_FULL);
            assert_eq!(ENTRIES.lock().unwrap().get(&b"test/m/k".to_vec()).map(|v| v.as_slice()), Some(&b"old"[..]));
            let mut out = [0u8; 8];
            assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 3);
            assert_eq!(&out[..3], b"old");
            // a new key with no room: the overlay holds no entry for it
            assert_eq!(module_put(1, b"n\0".as_ptr(), big.as_ptr(), 1000), E_SET_FULL);
            assert!(!ENTRIES.lock().unwrap().contains_key(&b"test/m/n".to_vec()));
            // a value that fits in place of the old one is taken by both
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), 0);
            assert_eq!(ENTRIES.lock().unwrap().get(&b"test/m/k".to_vec()).map(|v| v.as_slice()), Some(&b"new"[..]));
            teardown();
        }
    }

    #[test]
    fn with_the_settings_off_a_put_and_a_remove_leave_the_overlay_alone() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(true);
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"old".as_ptr(), 3), 0);
            state().off = 1;
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), E_SET_OFF);
            assert_eq!(module_remove(1, b"k\0".as_ptr()), E_SET_OFF);
            assert_eq!(ENTRIES.lock().unwrap().get(&b"test/m/k".to_vec()).map(|v| v.as_slice()), Some(&b"old"[..]));
            state().off = 0;
            let mut out = [0u8; 8];
            assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 3);
            assert_eq!(&out[..3], b"old");
            teardown();
        }
    }

    #[test]
    fn a_remove_the_overlay_refuses_leaves_the_record_and_the_overlay() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(true);
            assert_eq!(module_put(1, b"k\0".as_ptr(), b"v".as_ptr(), 1), 0);
            *REMOVE_ANSWER.lock().unwrap() = Some(dkrt_sdk::proto::E_STATE);
            assert_eq!(module_remove(1, b"k\0".as_ptr()), dkrt_sdk::proto::E_STATE);
            let mut rec = [0u8; 8];
            assert_eq!(get(b"test/m/k", &mut rec), 1);
            // the provider has nothing to layer now: the record alone drops the key
            *REMOVE_ANSWER.lock().unwrap() = Some(E_SET_OFF);
            assert_eq!(module_remove(1, b"k\0".as_ptr()), 0);
            assert_eq!(get(b"test/m/k", &mut rec), E_SET_NOKEY);
            teardown();
        }
    }

    #[test]
    fn the_runtimes_own_keys_do_not_pass_through_the_overlay() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            setup(true);
            // the runtime's own `put` (the core's `settings_put`, the menu's `dkrt_settings_put`) is device scope: a route or a send never reaches the overlay
            assert_eq!(put(b"fx/route/test/x", b"\x01"), 0);
            assert_eq!(put(b"fx/send/test/x", b"\x07"), 0);
            assert!(ENTRIES.lock().unwrap().is_empty());
            // and a module cannot reach them: its keys are `<id>/<key>`
            let mut out = [0u8; 4];
            assert_eq!(module_get(1, b"fx/route/test/x\0".as_ptr(), out.as_mut_ptr(), 4), E_SET_KEY);
            teardown();
        }
    }
}
