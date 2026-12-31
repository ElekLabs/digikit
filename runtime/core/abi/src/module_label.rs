//! [`module_label`]: the name of a module as a person reads it, for a service that lists what modules declare.
use crate::core_api::{CoreApi, MODULE_TITLE_BYTES};
use crate::mem::{copy, cstr_len};

/// The bytes of a label, with its NUL.
pub const MODULE_LABEL_BYTES: usize = 32;

/// Writes the name of the module in record `owner - 1` to `out`, NUL padded: the one a person reads, or its id for a file without one. `owner` is a loaded module, as a
/// listed action names it. It writes where the caller wants it, and copies with [`copy`]: a returned array brings `memcpy` into a service file.
pub fn module_label<C: CoreApi>(core: &C, owner: u8, out: &mut [u8; MODULE_LABEL_BYTES]) {
    out.fill(0);
    let mut title = [0; MODULE_TITLE_BYTES];
    let (from, len) = if core.module_title(owner, &mut title) {
        (title.as_ptr(), MODULE_TITLE_BYTES.min(MODULE_LABEL_BYTES))
    } else {
        // SAFETY: the NUL-ended id of the record of a loaded module, which stays while the module is loaded.
        unsafe {
            let id = core.module_name(owner);
            if id.is_null() {
                return;
            }
            (id, cstr_len(id, MODULE_LABEL_BYTES - 1))
        }
    };
    // SAFETY: `len` bytes of `from` are readable and `out` has at least as many
    unsafe { copy(out.as_mut_ptr(), from, len) };
}
