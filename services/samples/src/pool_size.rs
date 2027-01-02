//! The sizes of the module pools: how many client slots and entries each storage has.

/// Client slots of a file storage (`[limits] sample_clients` of the device files, the limit of the pool `samples.clients` there).
pub(crate) const CLIENTS: usize = dkrt_abi::profiles::CARD_SAMPLE_CLIENTS_MAX;
/// Entries of each client.
pub(crate) const ENTRIES: usize = 16;

/// Client slots of a SampleStore storage: one for each voice type the host can install (the device files' `[adapter.peer_audio] voice_types`, most of all peer devices), since a module
/// that has a pool has a voice installed under its owner.
pub(crate) const STORE_CLIENTS: usize = dkrt_abi::profiles::PEER_VOICE_TYPES_MAX;

/// Client slots of the pool table: the most of any device's pool (`samples.clients`), which is the larger of the two storages'. Nothing of this size
/// is saved.
pub(crate) const POOL_CLIENTS: usize = crate::gen_resources::clients::MAX;
const _: () = assert!(POOL_CLIENTS >= CLIENTS && POOL_CLIENTS >= STORE_CLIENTS);
