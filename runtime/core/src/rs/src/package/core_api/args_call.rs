//! `CoreApi::call_module_args`: a module callback of two or three words, entered by the resident's one module call (`dlog::call_module`, which takes `f(arg, index)`) through a
//! trampoline of the system package.
use super::{CoreApi, RealCore};

/// The callback and its words, on the caller's stack for the one call.
struct ArgsCall<'a> {
    f: *const (),
    args: &'a [*const u8],
}

unsafe extern "C" fn trampoline(call: *mut u8, _: u32) {
    let call = &*(call as *const ArgsCall<'_>);
    if let [a, b, c] = *call.args {
        // ast-grep-ignore: no-raw-device-address -- a function pointer passed as *const () back to its type: no word, no device address
        let f: unsafe extern "C" fn(*const u8, *const u8, *const u8) = core::mem::transmute(call.f);
        f(a, b, c);
    } else {
        // ast-grep-ignore: no-raw-device-address -- a function pointer passed as *const () back to its type: no word, no device address
        let f: unsafe extern "C" fn(*const u8, *const u8) = core::mem::transmute(call.f);
        f(call.args[0], call.args[1]);
    }
}

/// # Safety
/// As `CoreApi::call_module_args`.
pub(super) unsafe fn call(
    core: &RealCore,
    owner: u8,
    generation: u16,
    f: *const (),
    args: &[*const u8],
) -> i32 {
    if !(2..=3).contains(&args.len()) {
        return dkrt_sdk::E_RANGE;
    }
    let call = ArgsCall { f, args };
    core.call_module(
        owner,
        generation,
        trampoline,
        &call as *const ArgsCall<'_> as *mut u8,
        0,
    )
}
