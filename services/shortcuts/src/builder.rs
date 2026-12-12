//! The builder calls of the shortcuts service, `dk_shortcuts_open` and `dk_shortcuts_bind`, and their commit. `open` gives the module its handle; each `bind` collects one shortcut
//! while the module's `init` runs (`Records::begin` opens the collection for module record `rec`); `Records::commit` checks them and writes them as the `register` section's SHORTCUT
//! records (`PREPARE` checks and measures, `WRITE` writes), with the callbacks as offsets into the module image (an address of the loaded module is not valid after a reload). The
//! loader's registry walker then calls this service's `Records::check` and `Records::apply`.
//!
//! The handle is the calling module's record + 1 (never 0) as a pointer, as the sequencer service does. A `bind` that names a handle checks that the module running now is the
//! one the handle belongs to (`CoreApi::current_source`), so a module cannot bind for another.
//!
//! One module is in `init` at a time, so the owner `Shortcuts` holds one [`Builder`]. A call outside `init`, with another module's handle or with a bad argument returns an
//! error code and the commit refuses the module with the first error.
use crate::binding_layers::{BindingLayers, DefaultKeys};
use crate::bindings::LABEL_BYTES;
use crate::callback_offset::CallbackOffset;
use crate::rule::{at, BODY_LEN, MAX_PER_MODULE};
use core::ptr::read_volatile;
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::provider::Status;
use dkrt_abi::service::{commit_phase, ModuleCommitCtx};
use dkrt_sdk::records::{KIND_SHORTCUT, LEN_SHORTCUT, SERVICE_SHORTCUT};
use dkrt_sdk::*;
use dkrt_svc_rows::builder::{fail, Gate};

/// One entry of `dk_shortcut_keys` (<dk/platform/shortcuts.h>): the default keys on one device.
#[repr(C)]
pub struct ShortcutKeys {
    pub device: u32,
    pub hold: u32,
    pub press: u32,
    pub count: u32,
}

/// The entries of one definition (`DK_SHORTCUT_DEVICES`).
pub const DEF_DEVICES: usize = 4;

/// The struct a module passes to `dk_shortcuts_bind` (`dk_shortcut_def` of <dk/platform/shortcuts.h>, which patchkit generates a constant of for each `[[shortcut]]`): the same
/// layout on the ColdFire.
#[repr(C)]
pub struct ShortcutDef {
    pub action: u32,
    pub label: *const u8,
    pub keys: [ShortcutKeys; DEF_DEVICES],
}

/// One collected shortcut: the label copied, the callbacks the module gave (captured with the module that runs `init` as their owner; both carry the module's argument).
#[derive(Clone, Copy)]
struct Item {
    action: u32,
    label: [u8; LABEL_BYTES],
    hold: u32,
    press: u32,
    count: u32,
    on: Option<ModuleCallback>,
    off: Option<ModuleCallback>,
}

const ITEM: Item = Item {
    action: 0,
    label: [0; LABEL_BYTES],
    hold: 0,
    press: 0,
    count: 0,
    on: None,
    off: None,
};

/// The builder state of the service: the gate that says which module's `init` is open, whether that module has its handle, and the collection of its calls. The empty state has
/// nothing collected and the gate closed; `begin` writes the collection before the first call of every module.
pub struct Builder {
    gate: Gate,
    opened: bool,
    n: usize,
    err: i32,
    items: [Item; MAX_PER_MODULE],
}

impl Builder {
    pub const fn new() -> Builder {
        Builder {
            gate: Gate::new(),
            opened: false,
            n: 0,
            err: 0,
            items: [ITEM; MAX_PER_MODULE],
        }
    }

    /// `Records::begin`: forget what an earlier module collected and open the collection for module record `rec`.
    pub fn begin(&mut self, rec: usize) {
        self.n = 0;
        self.err = 0;
        self.opened = false;
        self.items = [ITEM; MAX_PER_MODULE];
        self.gate.begin(rec);
    }

    /// Close the collection: later calls are refused.
    pub fn end(&mut self) {
        self.gate.end();
    }

    /// The call `dk_shortcuts_open(ctx, &sc)`: the module whose `init` is open gets its handle. 0, `E_CONTRACT` for a null `out`, or `E_CONTEXT` when `ctx` is not the context of the
    /// module whose `init` is open; `*out` is untouched on an error.
    ///
    /// # Safety
    /// `ctx` is any pointer (the core only compares it); `out` is null or writable.
    pub unsafe fn open<C: CoreApi>(&mut self, core: &C, ctx: *mut u8, out: *mut *mut u8) -> i32 {
        if out.is_null() {
            return E_CONTRACT;
        }
        if !self.gate.open_for(core, ctx) {
            return E_CONTEXT;
        }
        let Some(rec) = self.gate.rec() else {
            return E_CONTEXT;
        };
        self.opened = true;
        *out = (rec + 1) as *mut u8;
        OK
    }

    /// The call `dk_shortcuts_bind(sc, def, on, off, arg)`: returns 0, or the error that the commit will report (an error of the handle is returned and not kept: the call changed
    /// nothing). `E_CONTRACT`: `sc` is not a handle `open` gave out for the module whose `init` is open; `E_CONTEXT`: the module that runs now is not the handle's, or `init` is closed.
    ///
    /// # Safety
    /// `def` is null or a `dk_shortcut_def` whose `label` is null or NUL-terminated.
    pub unsafe fn bind<C: CoreApi>(
        &mut self,
        core: &C,
        handle: *mut u8,
        def: *const u8,
        on: Option<ModuleFn>,
        off: Option<ModuleFn>,
        arg: *mut u8,
    ) -> i32 {
        let consumer = match u8::try_from(handle as usize) {
            Ok(c) if c != 0 => c,
            _ => return E_CONTRACT,
        };
        if self.gate.rec() != Some(usize::from(consumer) - 1) || core.current_source() != consumer {
            return E_CONTEXT;
        }
        if !self.opened {
            return E_CONTRACT;
        }
        if def.is_null() {
            fail(&mut self.err, E_FORMAT);
            return E_FORMAT;
        }
        if self.n >= MAX_PER_MODULE {
            fail(&mut self.err, E_DECL_FULL);
            return E_DECL_FULL;
        }
        let d = &*(def as *const ShortcutDef);
        let mut err = 0;
        // the entry of the device this runtime is for: none, and the module has no binding here (accepted, nothing collected)
        let mut entries = [DefaultKeys::new(0, 0, 0, 0); DEF_DEVICES];
        for (e, k) in entries.iter_mut().zip(d.keys.iter()) {
            *e = DefaultKeys::new(
                read_volatile(&k.device),
                read_volatile(&k.hold) as u8,
                read_volatile(&k.press) as u8,
                read_volatile(&k.count) as u8,
            );
        }
        let Some(keys) = BindingLayers::new().module_default(core.device_id(), &entries) else {
            return OK;
        };
        let mut it = ITEM;
        dkrt_svc_rows::builder::put_text(&mut it.label, read_volatile(&d.label), &mut err);
        it.action = read_volatile(&d.action);
        it.hold = u32::from(keys.hold());
        it.press = u32::from(keys.press().first());
        it.count = u32::from(keys.press().count());
        // SAFETY: the callbacks are the running module's own (the handle's owner is the running source, checked above)
        unsafe {
            it.on = on.and_then(|f| ModuleCallback::capture(core, f, arg));
            it.off = off.and_then(|f| ModuleCallback::capture(core, f, arg));
        }
        if err == 0 {
            // the keys, the callback and the label are judged by the commit's rule (`rule::check_set`), on the record bytes: one rule for the load and for `module:check`
            self.items[self.n] = it;
            self.n += 1;
            return OK;
        }
        fail(&mut self.err, err);
        err
    }

    /// The commit of module record `rec` (`Records::commit`): `PREPARE` checks the collection (the first error of a call, the rule of `rule::check_set` on the records, the
    /// callbacks inside the image) and measures, `WRITE` writes the records, `DECLARE` closes the collection.
    ///
    /// # Safety
    /// `c.sink` is the loader's sink.
    pub unsafe fn commit(&mut self, rec: usize, c: &ModuleCommitCtx) -> Result<(), Status> {
        if !self.gate.is_open_for(rec) {
            return Ok(()); // no `begin` for this record: nothing was collected
        }
        if c.phase == commit_phase::DECLARE || (self.n == 0 && self.err == 0) {
            self.end();
            return Ok(());
        }
        if self.err != 0 {
            return Err(self.err);
        }
        let n = self.n;
        let sink = &mut *c.sink;
        let mut bodies = [[0u8; BODY_LEN]; MAX_PER_MODULE];
        let mut i = 0;
        while i < n {
            bodies[i] = body(&self.items[i], c.base);
            i += 1;
        }
        if c.phase == commit_phase::PREPARE {
            let mut refs: [&[u8]; MAX_PER_MODULE] = [&[]; MAX_PER_MODULE];
            let mut k = 0;
            while k < n {
                refs[k] = &bodies[k];
                k += 1;
            }
            let mut first = OK;
            crate::rule::check_set(&refs[..n], &mut |p| {
                if first == OK {
                    first = p.code;
                }
            });
            if first != OK {
                return Err(first);
            }
            // the callbacks are code of the module's image
            let mut k = 0;
            while k < n {
                let on = CallbackOffset::decode(rd(&bodies[k], at::ON));
                let off = CallbackOffset::decode(rd(&bodies[k], at::OFF));
                if on.outside(c.image_size) || off.outside(c.image_size) {
                    return Err(E_FORMAT);
                }
                k += 1;
            }
        }
        let mut k = 0;
        while k < n {
            sink.head(SERVICE_SHORTCUT, KIND_SHORTCUT, LEN_SHORTCUT as usize);
            sink.bytes(&bodies[k]);
            k += 1;
        }
        Ok(())
    }
}

impl Default for Builder {
    fn default() -> Self {
        Builder::new()
    }
}

fn be(buf: &mut [u8; BODY_LEN], off: usize, v: u32) {
    let b = v.to_be_bytes();
    let mut i = 0;
    while i < 4 {
        buf[off + i] = b[i];
        i += 1;
    }
}

/// The body of record `i` of the collection (`at::*` layout); the callbacks are offsets from `base`, 0 when absent.
fn body(it: &Item, base: u32) -> [u8; BODY_LEN] {
    let mut b = [0u8; BODY_LEN];
    be(&mut b, at::ACTION, it.action);
    b[at::LABEL..at::LABEL + LABEL_BYTES].copy_from_slice(&it.label);
    be(&mut b, at::HOLD, it.hold);
    be(&mut b, at::PRESS, it.press);
    be(&mut b, at::COUNT, it.count);
    let address = |c: Option<ModuleCallback>| c.map_or(0, |c| c.address());
    be(
        &mut b,
        at::ON,
        CallbackOffset::encode(address(it.on), base).word(),
    );
    be(
        &mut b,
        at::OFF,
        CallbackOffset::encode(address(it.off), base).word(),
    );
    be(
        &mut b,
        at::ARG,
        it.on.or(it.off).map_or(0, |c| c.arg() as u32),
    );
    b
}

fn rd(b: &[u8; BODY_LEN], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
