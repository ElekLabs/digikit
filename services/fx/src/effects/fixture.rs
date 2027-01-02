//! Host tests: effects set up without a loader. A row is put where a test needs it (the tests of the send cells and the route menu do not run a load).
use super::*;
use dkdevice_model::chain::Route;

/// The route bits, as a record's allowed set holds them.
pub(crate) const ROUTE_MASTER: u8 = Route::Master.bit();
pub(crate) const ROUTE_SEND: u8 = Route::Send.bit();

/// Effects with every row free: the start of the owner.
pub(crate) fn empty() -> Effects {
    // SAFETY: all-zero bytes are free rows
    unsafe { core::mem::zeroed() }
}

/// An effect of module record `rec` with module id `id` and the routes `allow` and `dflt`, running on a send bus when `send`.
pub(crate) fn effect(rec: usize, id: &[u8], allow: u8, dflt: u8, send: bool) -> Effect {
    let mut e = Effect::new(
        ModuleOwner::of_record(rec).unwrap(),
        ModuleId::of_bytes(id),
        Routes {
            allow,
            dflt: Route::from_bit(dflt).unwrap(),
        },
    );
    if send {
        e.on_send();
    }
    e
}

/// Row `k` holds `effect`.
pub(crate) fn put(effects: &mut Effects, k: usize, effect: Effect) {
    effects.rows[k] = Row::Loaded(effect);
}

/// Effects whose rows hold `rows`.
pub(crate) fn loaded(rows: &[(usize, Effect)]) -> Effects {
    let mut e = empty();
    for (k, effect) in rows {
        put(&mut e, *k, *effect);
    }
    e
}
