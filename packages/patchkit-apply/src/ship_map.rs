//! The address maps of an applied plan: the ship map and the load symbols (the part of `addrmap` that reads a `Plan`).

use dkaddrmap::{AddrMap, Key};

/// The byte addresses of the resident symbols a host reads to decode the load table (`DKRT_INDEX`, `DKRT_HOST_DIR`, `dyndsp_info`; docs/ADDRMAP.md "Load table"),
/// for those the image has exactly once. The statics of the system package (`DKRT_DSP_RANGES`, `DKRT_PROVIDERS`) are not in the image: the host finds them through
/// `DKRT_HOST_DIR` (`dkaddrmap::host_dir`); the entries of the modules are in the arena, at the addresses the index holds.
pub fn load_symbols(plan: &crate::apply::Plan) -> std::collections::BTreeMap<String, u64> {
    [
        dkaddrmap::snapshot::SYM_INDEX,
        dkaddrmap::host_dir::SYM_HOST_DIR,
        dkaddrmap::snapshot::SYM_INFO,
    ]
    .iter()
    .filter_map(|s| {
        let mut found = plan
            .symbols
            .iter()
            .filter(|(k, _)| k.rsplit(':').next() == Some(*s));
        match (found.next(), found.next()) {
            (Some((_, a)), None) => Some((s.to_string(), *a)),
            _ => None,
        }
    })
    .collect()
}

/// The ship map of an applied plan.
pub fn ship_map(plan: &crate::apply::Plan) -> AddrMap {
    let has = |name: &str| {
        plan.symbols
            .keys()
            .any(|k| k.rsplit(':').next() == Some(name))
    };
    // how a host reads the load table of this image: the runtime's tables and the L2 bases of the DSP placement
    let loader = crate::devdata::by_short(&plan.base.device)
        .and_then(|d| d.modules)
        .filter(|_| has(dkaddrmap::snapshot::SYM_INDEX))
        .map(|modules| dkaddrmap::snapshot::Loader {
            modules,
            l2_byte_base: crate::dsp::L2_BYTE_BASE as u64,
            l2_sw_base: crate::dsp::L2_SW_BASE as u64,
            // `DKRT_DSP_RANGES` and `DKRT_PROVIDERS` belong to the system package, loaded from the card: the image's own part is the DSP loader's info table and the directory
            dsp: has(dkaddrmap::snapshot::SYM_INFO),
            rec_ceil: dkrt_sdk::REC_CEIL as u64,
            providers: if has(dkaddrmap::host_dir::SYM_HOST_DIR) {
                dkrt_sdk::PROVIDER_MAX as u64
            } else {
                0
            },
        });
    let key = Key {
        loader,
        device: Some(plan.base.device.clone()),
        firmware: Some(plan.base.version.clone()),
        image_sha256: Some(plan.base.syx_sha256.clone()),
        output_sha256: plan.output.as_ref().map(|o| o.syx_sha256.clone()),
        modules: plan.modules.clone(),
        ..Key::default()
    };
    AddrMap::new("ship", key, plan.addr_entries.clone())
}
