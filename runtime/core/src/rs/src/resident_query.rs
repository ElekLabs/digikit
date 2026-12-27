//! Optional reads (`dkrt_service_query`) and changes (`dkrt_service_command`) of a loaded provider by resident image code on the UI task.

use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::provider::callback_status;
use dkrt_sdk::{ResidentQueryV1, E_BUSY, E_CONTEXT, E_CONTRACT};

static mut UI_TASK: u32 = 0;
static mut ACTIVE: bool = false;

/// Record the UI task once: the firmware's main-OS task, which runs the boot hook and then the UI loop. Both call this, so the task is known from the boot on.
pub(crate) unsafe fn note_ui_task() {
    if read_volatile(addr_of!(UI_TASK)) == 0 {
        write_volatile(addr_of_mut!(UI_TASK), crate::io::current_task());
    }
}

/// The checks both entries share, before any provider code runs: the UI task, not nested, not in a load or unload, and a valid call.
unsafe fn admit(
    provider: u32,
    minimum: u32,
    request: *const u8,
    request_size: u32,
    reply: *mut u8,
    reply_size: u32,
) -> Result<(), i32> {
    let ui = read_volatile(addr_of!(UI_TASK));
    if ui == 0 || crate::io::current_task() != ui {
        return Err(E_CONTEXT);
    }
    if read_volatile(addr_of!(ACTIVE)) {
        return Err(E_BUSY);
    }
    if matches!(
        crate::dlog::current_phase(),
        crate::dlog::PHASE_INIT | crate::dlog::PHASE_FINI
    ) {
        return Err(E_CONTEXT);
    }
    if provider == 0
        || minimum == 0
        || (request_size != 0 && request.is_null())
        || (reply_size != 0 && reply.is_null())
    {
        return Err(E_CONTRACT);
    }
    Ok(())
}

/// Run `call` as the one provider call in flight: the UI task runs loader jobs and provider DSP failure teardown between events, and the callback cannot wait, pump the UI loop,
/// or store its request/reply pointers. No loader reference is held across the call.
unsafe fn in_flight(call: impl FnOnce() -> i32) -> i32 {
    write_volatile(addr_of_mut!(ACTIVE), true);
    let result = call();
    write_volatile(addr_of_mut!(ACTIVE), false);
    result
}

/// Is the caller known to run in another task than the UI task? What only the UI task may touch is refused then. `false` before the first note: no
/// boot or UI pass ran yet.
pub(crate) fn on_other_task() -> bool {
    // SAFETY: a word of the image, written once.
    let ui = unsafe { read_volatile(addr_of!(UI_TASK)) };
    // SAFETY: the kernel's current-task pointer.
    ui != 0 && unsafe { crate::io::current_task() } != ui
}

/// Test only: no UI task noted.
#[cfg(test)]
pub(crate) fn reset() {
    // SAFETY: a test holds the lock of the package.
    unsafe { write_volatile(addr_of_mut!(UI_TASK), 0) }
}

/// A synchronous, read-only call from resident image code. The provider and caller must agree on the operation's layout.
/// A nonempty buffer has to point to the stated number of bytes for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn dkrt_service_query(
    provider: u32,
    minimum: u32,
    op: u32,
    request: *const u8,
    request_size: u32,
    reply: *mut u8,
    reply_size: u32,
) -> i32 {
    if let Err(code) = admit(provider, minimum, request, request_size, reply, reply_size) {
        return code;
    }
    let addr = match crate::hooks::provider_query(provider, minimum) {
        Ok(addr) => addr,
        Err(code) => return code,
    };
    let query: ResidentQueryV1 = dkrt_abi::dev_fn!(addr);
    let result = in_flight(|| query(op, request, request_size, reply, reply_size));
    // Only discovery reports absence of the facet. A callback can report a missing item.
    callback_status(result)
}

/// A synchronous change from resident image code: operation `op` of the provider's command part, run on its owner. As the query, and the provider's own refusal comes back unchanged
/// (`E_MISSING` means the provider is not up or has no command part; its own `E_MISSING` is `E_NOT_FOUND`). The provider and caller must agree on the operation's layout.
///
/// # Safety
/// A nonempty buffer points to the stated number of bytes for the duration of the call; the caller is the UI task.
#[no_mangle]
pub unsafe extern "C" fn dkrt_service_command(
    provider: u32,
    minimum: u32,
    op: u32,
    request: *const u8,
    request_size: u32,
    reply: *mut u8,
    reply_size: u32,
) -> i32 {
    if let Err(code) = admit(provider, minimum, request, request_size, reply, reply_size) {
        return code;
    }
    in_flight(|| {
        crate::hooks::provider_command(
            provider,
            minimum,
            op,
            request,
            request_size,
            reply,
            reply_size,
        )
    })
}
