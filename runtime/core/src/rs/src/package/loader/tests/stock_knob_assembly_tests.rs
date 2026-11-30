//! The seam of `dk_page_bind_stock` (a local SDK addition, runtime 0.13.4) and the machines service file: `patchkit pack` writes a module's need of
//! machines at the newest `since` of the machines imports it links, so a module that binds a stock knob needs machines at that import's `since`. The real
//! service file provides it; the file as it was before the binding (0.8.2) is refused as incompatible, which a device reports as E_CONTRACT.

use super::assembly_tests::{packed, sdk_versions, table_of, DEVICES};
use dkneeds::keys::{name_hash, write_table, Keys, Need, Table};
use dkrt_lifecycle::{Api, LiveSet, PackageGraph, PackageId, Refusal};
use std::vec::Vec;

const MACHINES: PackageId = PackageId(1);
const USER: PackageId = PackageId(2);

#[test]
fn a_stock_knob_binding_needs_the_machines_service_at_its_since() {
    let (since, _, _) = sdk_versions();
    let need = since["dk_page_bind_stock"];
    let mut user = [0u8; 64];
    let n = write_table(
        &Table { needs: &[Need { service: name_hash("machines"), min_version: need, hard: true }], ..Default::default() },
        &mut user,
    )
    .unwrap();
    let user = &user[..n];
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let service = table_of(&packed(*dev, "machines", "dks", "core/services/machines"));
        // the runtime and the platform modules machines needs (core/rows) come with the image: core APIs here
        let mut apis = std::vec![Api::new(name_hash("runtime"), dkrt_sdk::RUNTIME_VERSION)];
        apis.extend(Keys::parse(&service).unwrap().needs().map(|n| Api::new(n.service, n.min_version)));
        let up = |service: &[u8]| {
            PackageGraph::from_tables(&[(MACHINES, service), (USER, user)], &apis)
                .unwrap()
                .bring_up_order(&[USER], &LiveSet::of(&[]))
                .map(|s| s.into_iter().collect::<Vec<_>>())
        };
        assert_eq!(up(&service), Ok(std::vec![MACHINES, USER]), "{}: machines.dks provides {need:#x}", dev.name);

        // the PROVIDES item (name hash, version: at least the binding's since; later builder imports raise it) of the file at the version before the binding
        let hash = name_hash("machines").to_be_bytes();
        let at = service
            .windows(8)
            .position(|w| w[..4] == hash && u32::from_be_bytes([w[4], w[5], w[6], w[7]]) >= need && u32::from_be_bytes([w[4], w[5], w[6], w[7]]) < 0x0001_0000)
            .expect("machines.dks provides at least the version of dk_page_bind_stock");
        let mut old = service.clone();
        old[at + 4..at + 8].copy_from_slice(&0x0008_02u32.to_be_bytes());
        assert_eq!(
            up(&old),
            Err(Refusal::Incompatible { package: USER, service: name_hash("machines") }),
            "{}: machines 0.8.2 is older than the binding",
            dev.name
        );
    }
}
