//! The default emulator image supplies both peer tables the packed samples service needs.
use patchkit::{apply, pack, port::Registry};
use std::path::Path;

mod common;

#[test]
fn the_peer_samples_artifacts_agree_on_the_emulator_backing() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = patchkit::devdata::all()
        .iter()
        .find(|dev| dev.identity.capabilities.dsp == "peer")
        .expect("a peer audio target");
    let registry = Registry::from_dir(&root.join("ports")).unwrap();
    // the stock image of the target's port (the hash identifies it, not the file name)
    let Some(raw) = registry
        .ports
        .iter()
        .find(|p| {
            p.port.device == target.short
                && patchkit::test_input::stock_image_paths(&root)
                    .iter()
                    .any(|path| {
                        std::fs::read(path)
                            .is_ok_and(|b| patchkit::error::sha256_hex(&b) == p.port.syx_sha256)
                    })
        })
        .and_then(|p| patchkit::test_input::stock_image_by_sha(&root, &p.port.syx_sha256))
    else {
        patchkit::test_input::skip(&format!("a stock image for a {} port", target.short));
        return;
    };
    let lib = common::library::committed_repo();
    let packed = pack::pack_module(
        &lib,
        "core/services/samples",
        // the samples service names firmware addresses, so the packer checks it against the ports
        &pack::PackOptions::for_device(&root, &target.short),
    )
    .unwrap();
    let bytes = &packed.bytes;
    let word = |at| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let start = word(dkheader::H_REG_OFF as usize);
    let size = word(dkheader::H_REG_SIZE as usize);
    let keys = dkheader::PackageHeader::parse(&bytes[start..start + size]).unwrap();
    let device_id = target.digikit_id.unwrap();
    assert!(
        keys.slots()
            .all(|slot| !dkheader::slot_for_device(slot.flags, device_id))
    );

    for (set, has_peer) in [("device-peer", false), ("emulator", true), ("device", true)] {
        let (modules, _) = lib.with_requires(&target.patch_sets[set]).unwrap();
        let image = apply::apply(&raw, &registry, &lib, &modules).unwrap();
        for (name, header) in [
            ("dsp_host", [0x444b4448, 0x0001_0000]),
            ("store_reader_info", [0x444b5352, 1]),
        ] {
            let item = image.plan.info.iter().find(|entry| entry.name == name);
            assert_eq!(
                item.map(|i| &i.words[..2]),
                has_peer.then_some(header.as_slice())
            );
        }
    }
}
