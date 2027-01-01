//! The module's one interpreter. A start loads and checks the script, so the run that follows
//! reads only the interpreter's own copy of it.

use core::cell::UnsafeCell;
use script_vm::{Inputs, MAX_PARAMS, Mask, ScriptVm, describe};

/// The C `script_vm_inputs` (src/c/generator/script_vm.h), field for field.
#[repr(C)]
pub struct ScriptInputs {
    pass: u32,
    length: u32,
    track: u32,
    trigs: *const Mask,
    previous: *const Mask,
}

fn start(
    vm: &mut ScriptVm,
    script: &[u8],
    values: &[i32],
    inputs: &ScriptInputs,
) -> Result<(), script_vm::Error> {
    vm.load(script)?;
    let mut run_inputs = Inputs::new(inputs.pass, inputs.length as usize)
        .track(inputs.track)
        .params(values);
    // SAFETY: `trigs` is null, or points to the SDK's 16-byte mask.
    if let Some(trigs) = unsafe { inputs.trigs.as_ref() } {
        run_inputs = run_inputs.trigs(trigs);
    }
    // SAFETY: as `trigs`.
    if let Some(previous) = unsafe { inputs.previous.as_ref() } {
        run_inputs = run_inputs.previous(previous);
    }
    vm.start(&run_inputs)
}

/// The UI task starts a run only when no script job runs, and the one job steps it
/// (src/c/passes/script_runner.c). So one task uses the interpreter at a time.
struct OneUser(UnsafeCell<ScriptVm>);

// SAFETY: see `OneUser`. The post of the job orders the start before the first step.
unsafe impl Sync for OneUser {}

static INTERPRETER: OneUser = OneUser(UnsafeCell::new(ScriptVm::new()));

/// The C `script_vm_param` (src/c/generator/script_vm.h).
#[repr(C)]
pub struct Param {
    name: *const u8,
    choices: *const u8,
    choice_count: u32,
    min: i32,
    max: i32,
    default: i32,
}

/// The C `script_vm_description`.
#[repr(C)]
pub struct Described {
    param_count: u32,
    reads_trigs: u32,
    reads_previous: u32,
    description: *const u8,
    params: [Param; MAX_PARAMS],
}

// script_vm.h has the same number (SCRIPT_PARAMS_MAX)
const _: () = assert!(MAX_PARAMS == 4);

/// See `script_vm.h`.
///
/// # Safety
/// `script` points to `len` bytes and `out` to a `script_vm_description`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_vm_describe(
    script: *const u8,
    len: u32,
    out: *mut Described,
) -> i32 {
    // SAFETY: the caller keeps the contract above.
    let (script, out) =
        unsafe { (core::slice::from_raw_parts(script, len as usize), &mut *out) };
    let found = match describe(script) {
        Ok(found) => found,
        Err(error) => return error.code(),
    };
    out.reads_trigs = u32::from(found.reads_trigs);
    out.reads_previous = u32::from(found.reads_previous);
    out.description = found.description.as_ptr();
    out.param_count = found.params().count() as u32;
    for (to, from) in out.params.iter_mut().zip(found.params()) {
        *to = Param {
            name: from.name.as_ptr(),
            choices: from.choices.as_ptr(),
            choice_count: u32::from(from.choice_count),
            min: from.min,
            max: from.max,
            default: from.default,
        };
    }
    0
}

/// `DK_JOB_MORE` of dk/platform/job.h.
const MORE: i32 = 1;

/// See `script_vm.h`.
///
/// # Safety
/// `script` points to `len` bytes, `values` to four numbers and `inputs` to a
/// `script_vm_inputs`. Call it only while no script job runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_vm_start(
    script: *const u8,
    len: u32,
    values: *const [i32; 4],
    inputs: *const ScriptInputs,
) -> i32 {
    // SAFETY: the caller keeps the contract above, so the pointers are valid and the
    // interpreter has no other user.
    unsafe {
        let script = core::slice::from_raw_parts(script, len as usize);
        match start(&mut *INTERPRETER.0.get(), script, &*values, &*inputs) {
            Ok(()) => 0,
            Err(error) => error.code(),
        }
    }
}

/// See `script_vm.h`.
///
/// # Safety
/// `mask` has room for 16 bytes. Call it only from the one script job.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_vm_step(units: u32, mask: *mut Mask) -> i32 {
    // SAFETY: the caller keeps the contract above, so `mask` is valid and the interpreter has
    // no other user.
    unsafe {
        match (*INTERPRETER.0.get()).step(units as usize) {
            Ok(Some(steps)) => {
                mask.write(steps);
                0
            }
            Ok(None) => MORE,
            Err(error) => error.code(),
        }
    }
}
