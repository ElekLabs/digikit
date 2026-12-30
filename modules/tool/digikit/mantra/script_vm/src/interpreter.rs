//! The module's one interpreter, and which script it has loaded.
//! A run loads its script only when another one is loaded, so each script is verified once.

use core::cell::UnsafeCell;
use script_vm::{Inputs, Mask, ScriptVm};

/// The C `dk_generator_inputs` (generators/generator.h), field for field.
#[repr(C)]
pub struct GeneratorInputs {
    pass: u32,
    length: u32,
    track: u32,
    trigs: *const Mask,
}

struct Interpreter {
    vm: ScriptVm,
    /// The address of the loaded bytes. A bundled script is a constant, so its address names it.
    loaded: *const u8,
}

impl Interpreter {
    fn start(
        &mut self,
        script: &[u8],
        values: &[i32],
        inputs: &GeneratorInputs,
    ) -> Result<(), i32> {
        if self.loaded != script.as_ptr() {
            // A refused script keeps the old script and `loaded`.
            self.vm.load(script).map_err(|e| e.code())?;
            self.loaded = script.as_ptr();
        }
        let mut run_inputs = Inputs::new(inputs.pass, inputs.length as usize)
            .track(inputs.track)
            .params(values);
        // SAFETY: `trigs` is null, or points to the SDK's 16-byte mask.
        if let Some(trigs) = unsafe { inputs.trigs.as_ref() } {
            run_inputs = run_inputs.trigs(trigs);
        }
        self.vm.start(&run_inputs).map_err(|e| e.code())
    }
}

/// Only the one script job (src/c/passes/script_runner.c) uses the interpreter, one call at a time.
struct JobOnly(UnsafeCell<Interpreter>);

// SAFETY: one job at a time calls in, so no two threads access the cell together. See `JobOnly`.
unsafe impl Sync for JobOnly {}

static INTERPRETER: JobOnly = JobOnly(UnsafeCell::new(Interpreter {
    vm: ScriptVm::new(),
    loaded: core::ptr::null(),
}));

/// `DK_JOB_MORE` of dk/platform/job.h.
const MORE: i32 = 1;

/// See `script_vm.h`.
///
/// # Safety
/// `script` points to `len` bytes, `values` to four numbers and `inputs` to a
/// `dk_generator_inputs`. Call it only from the one script job.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn script_vm_start(
    script: *const u8,
    len: u32,
    values: *const [i32; 4],
    inputs: *const GeneratorInputs,
) -> i32 {
    // SAFETY: the caller keeps the contract above, so the pointers are valid and the
    // interpreter has no other user.
    unsafe {
        let interpreter = &mut *INTERPRETER.0.get();
        let script = core::slice::from_raw_parts(script, len as usize);
        match interpreter.start(script, &*values, &*inputs) {
            Ok(()) => 0,
            Err(code) => code,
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
        match (*INTERPRETER.0.get()).vm.step(units as usize) {
            Ok(Some(steps)) => {
                mask.write(steps);
                0
            }
            Ok(None) => MORE,
            Err(error) => error.code(),
        }
    }
}
