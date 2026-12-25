//! The sizes of the module pools: how many client slots and entries each backing has.

/// Client slots of the standard backing (`[limits] sample_clients` of the device files, the limit of the pool `samples.clients` there).
pub(crate) const CLIENTS: usize = dkrt_abi::profiles::CARD_SAMPLE_CLIENTS_MAX;
/// Entries of each client.
pub(crate) const ENTRIES: usize = 16;

/// Client slots of a store backing: one for each voice type the host can install (the device files' `[adapter.peer_audio] voice_types`, most of all peer devices), since a module
/// that has a pool has a voice installed under its owner.
pub(crate) const STORE_CLIENTS: usize = dkrt_abi::profiles::PEER_VOICE_TYPES_MAX;

/// Client slots of the pool table: the standard backing's `CLIENTS` or, on a platform host that keeps the PCM, one for each voice type the host can install (`STORE_CLIENTS`).
pub(crate) const POOL_CLIENTS: usize = if STORE_CLIENTS > CLIENTS {
    STORE_CLIENTS
} else {
    CLIENTS
};
