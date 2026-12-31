//! `subscribe`: the service's one row of the platform's shared table `key_subscribers` (`core/input`): the address of the key routine, which the key walker offers every key event of the
//! panel. The service takes the row with `table_hold_free` when it starts; it never clears it. The table rewrites the row to the vacant value (null) when the service stops
//! (`remove_owner`), so the walker never calls a routine that has gone.
use crate::chords::KeyMode;
use crate::page::TopPage;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_abi::shared::Shared;

/// The name of the platform table (`[[table]]` of `core/input`).
pub const TABLE: &str = "key_subscribers";

/// What the file gives the service: the routine it puts in the table (the address of the file's key function), what it reads of the screen (core/ui's page on top, the
/// firmware's main page) and the cell of the key mode. The neutral crate has neither (it names no firmware), so the file gives them
/// through this seam; a unit test gives any address.
pub trait KeyRoutine {
    fn address() -> u32;

    /// What is on top of the firmware's view stack now: the module page, as core/ui answers it (its info table `ui_scope_info`), or `TopPage::QUESTION`; `None` for a stock view that is no question, for none, and where the image cannot tell.
    fn top_page<C: CoreApi>(core: &C) -> Option<TopPage>;

    /// Whether the firmware's main page is on top: no menu, popup or question of the firmware and no page of a module is over it. A module's overlay does not count
    /// (`dkrt_view_stack::view_under`, the same rule as for LEARN of the midi service).
    fn main_page<C: CoreApi>(core: &C) -> bool;

    /// Whether the firmware sees the key of its id `id` held.
    fn key_down<C: CoreApi>(core: &C, id: u32) -> bool;

    /// The key mode. A cell of its own, not a field of the owner: a module begins and ends its mode also while the owner runs a call of the module.
    fn mode() -> &'static Shared<KeyMode>;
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
