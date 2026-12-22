//! The relay fixtures over the real seams (docs/plans/site-relay.md 3.12): the chain services at the UI site `cf.menu.site.panel_show.entry` and the service at the task site
//! `cf.project.site.update_mirror.entry`, packed as the card holds them, installed through the boot with the relay pool located from the image's info table (`RelayPool::locate`)
//! and the real port file. The unit tests of the pool use a pool made by hand and 8-byte sites; this is the seam of the real shape.
use super::*;
use dkrt_abi::dev_addr::DevAddr;

const FIRST: Fixture = Fixture {
    leaf: "relay-chain-first",
    nx: "test/relay-chain-first",
};
const SECOND: Fixture = Fixture {
    leaf: "relay-chain-second",
    nx: "test/relay-chain-second",
};
const TASK: Fixture = Fixture {
    leaf: "relay-task",
    nx: "test/relay-task",
};
const DEBUG: Fixture = Fixture {
    leaf: "debug",
    nx: "digikit/debug",
};
const USER: Fixture = Fixture {
    leaf: "relay-chain-user",
    nx: "test/relay-chain-user",
};
const TASK_USER: Fixture = Fixture {
    leaf: "relay-task-user",
    nx: "test/relay-task-user",
};

/// Where the fake puts the relay block the boot's claim would have made on the device: 16-aligned, `RELAY_SITES` entries and `RELAY_ROWS` cells long (the 2560 bytes the device reports).
const POOL: u32 = 0x4400_0000;

/// The runtime's memory cell of the image gets the relay block the claim would have written, as the device's boot does before the package's first use.
unsafe fn claim_pool(l: &Boot) {
    let cell = DevAddr::of_abi_addr(l.p.info(dkheader::name_hash("dkrt_mem"))).get();
    let len = dkheader::RELAY_SITES * dkheader::RELAY_ENTRY_BYTES
        + dkheader::RELAY_ROWS * dkheader::RELAY_ROW_BYTES;
    l.p.put_code(cell + 20, &POOL.to_be_bytes());
    l.p.put_code(cell + 24, &len.to_be_bytes());
}

/// Whether the port file of `dev` lists the relay test sites (a device whose firmware lacks them is not run).
fn has_sites(dev: Dev) -> bool {
    let table = table_of(&port_file(dev));
    let port = PackageHeader::parse(&table).unwrap();
    [
        "cf.menu.hook.panel_show.relay",
        "cf.project.hook.update_mirror.relay",
    ]
    .iter()
    .all(|h| {
        port.find_site(name_hash(h))
            .is_some_and(|s| s.flags & dkheader::FLAG_ABSENT == 0)
    })
}

#[test]
fn the_chain_ui_and_task_relay_services_install_through_the_located_pool() {
    let _g = clean();
    for dev in DEVICES
        .iter()
        .filter(|d| d.has_firmware() && has_sites(**d))
    {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let (mut l, plan) = planned(
                *dev,
                &image,
                &[&DEBUG, &USER, &TASK_USER],
                &[FIRST, SECOND, TASK],
            );
            claim_pool(&l);
            l.locate();
            let run = boot_run(&mut l, &plan, &[&DEBUG, &USER, &TASK_USER], true);
            for client in [1, 2] {
                assert_eq!(
                    run.code(client),
                    OK,
                    "{}: client {client} and the relay services it needs load: {:?}",
                    dev.name,
                    run.refusal(client)
                );
            }
            for p in (0..plan.np).map(|j| PackageId((PROVIDER_BASE + j) as u8)) {
                assert!(run.is_up(p), "{}: provider {p:?} is up", dev.name);
            }
        }
        let _ = clean_state();
    }
}
