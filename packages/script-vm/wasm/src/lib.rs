//! The interpreter for a JavaScript host. All data crosses in one buffer at `sv_io()`:
//!
//! - `sv_load(len)`: the first `len` bytes are a bytecode file.
//! - `sv_run(pass, length, track, params)`: the buffer holds `params` i32 values (little-endian), then at `TRIGS_AT` and
//!   `PREVIOUS_AT` the two step masks. The result's step mask replaces the first bytes.
//!
//! Both return 0, or the error number of `script_vm::Error::code`.

use std::cell::RefCell;

use script_vm::{Inputs, MASK_BYTES, MAX_BYTES, MAX_PARAMS, Mask, ScriptVm};

const TRIGS_AT: usize = 4 * MAX_PARAMS;
const PREVIOUS_AT: usize = TRIGS_AT + MASK_BYTES;

struct Host {
    vm: ScriptVm,
    io: [u8; MAX_BYTES],
}

thread_local! {
    static HOST: RefCell<Box<Host>> = RefCell::new(Box::new(Host {
        vm: ScriptVm::new(),
        io: [0; MAX_BYTES],
    }));
}

fn with<R>(f: impl FnOnce(&mut Host) -> R) -> R {
    HOST.with(|h| f(&mut h.borrow_mut()))
}

fn mask_at(io: &[u8], at: usize) -> Mask {
    let mut mask = [0; MASK_BYTES];
    mask.copy_from_slice(&io[at..at + MASK_BYTES]);
    mask
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_io() -> *mut u8 {
    with(|h| h.io.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_load(len: usize) -> i32 {
    with(|h| {
        let result = match h.io.get(..len) {
            Some(bytes) => h.vm.load(bytes),
            None => Err(script_vm::Error::BadFile),
        };
        result.map_or_else(|e| e.code(), |()| 0)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_run(pass: u32, length: usize, track: u32, params: usize) -> i32 {
    with(|h| {
        let values: [i32; MAX_PARAMS] = std::array::from_fn(|i| {
            i32::from_le_bytes([
                h.io[4 * i],
                h.io[4 * i + 1],
                h.io[4 * i + 2],
                h.io[4 * i + 3],
            ])
        });
        let inputs = Inputs::new(pass, length)
            .track(track)
            .params(&values[..params.min(MAX_PARAMS)])
            .trigs(&mask_at(&h.io, TRIGS_AT))
            .previous(&mask_at(&h.io, PREVIOUS_AT));
        match h.vm.run(&inputs) {
            Ok(mask) => {
                h.io[..MASK_BYTES].copy_from_slice(&mask);
                0
            }
            Err(e) => e.code(),
        }
    })
}
