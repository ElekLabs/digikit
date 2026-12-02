//! `subscribe`: the service's one row of the platform's shared table `key_subscribers` (`core/input`): the address of the key routine, which the key walker offers every key event of the
//! panel. The service takes the row with `table_hold_free` when it starts; it never clears it. The table rewrites the row to the vacant value (null) when the service stops
//! (`remove_owner`), so the walker never calls a routine that has gone.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;

/// The name of the platform table (`[[table]]` of `core/input`).
pub const TABLE: &str = "key_subscribers";

/// The routine the service puts in the table: the address of the file's key function. The neutral crate has no such function (it names no firmware), so the file gives it
/// through this seam; a unit test gives any address.
pub trait KeyRoutine {
    fn address() -> u32;
}

/// Takes one row of the table `key_subscribers` for the routine `R`. A refusal (the image has no table: `E_MISSING`; every row taken: `E_TABLE_FULL`; the key is held already:
/// `E_EXISTS`) leaves nothing taken, and the service does not start. Only in `start_in`: the handle is issued there.
pub fn subscribe<C: CoreApi, R: KeyRoutine>(core: &C) -> Result<(), Status> {
    let table = core.table(dkheader::name_hash(TABLE));
    if table < 0 {
        return Err(table);
    }
    let row = core.table_hold_free(
        table as u32,
        dkheader::name_hash("shortcuts"),
        &R::address().to_be_bytes(),
    );
    if row < 0 {
        return Err(row);
    }
    Ok(())
}
