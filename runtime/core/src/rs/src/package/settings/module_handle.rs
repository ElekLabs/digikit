//! The owner behind a module's settings handle.
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::REC_CEIL;

/// The module a `dk_settings_open` handle names (its record index + 1): `None` for a handle that is 0, past the table or of a record that is not loaded.
/// The name comes from the record, never from the caller.
pub(crate) unsafe fn owner_of<'a>(client: u32) -> Option<Owner<'a>> {
    if client == 0 || client as usize > REC_CEIL {
        return None;
    }
    let m = crate::package::records::module(client as usize - 1);
    if m.used == 0 {
        return None;
    }
    let name = core::slice::from_raw_parts(
        m.name.as_ptr(),
        dkrt_abi::mem::cstr_len(m.name.as_ptr(), 31),
    );
    Some(Owner::module(name))
}
