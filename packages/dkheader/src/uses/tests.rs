extern crate std;
use super::*;
#[allow(unused_imports)]
use crate::table::{BOOT_TABLE_MAX, ENTRY_HEAD, HEAD, MAGIC, VERSION};
#[allow(unused_imports)]
use crate::table_fixtures::*;
#[allow(unused_imports)]
use crate::*;
#[allow(unused_imports)]
use std::{vec, vec::Vec};

#[test]
fn a_uses_item_is_the_owner_the_pool_and_the_count() {
    let t = Table {
        claims: &[Claim {
            owner: 0x0102_0304,
            resource: 0x0506_0708,
            count: 9,
        }],
        ..Table::default()
    };
    let out = written(&t);
    assert_eq!(out.len(), HEAD + ENTRY_HEAD + USE_BYTES);
    assert_eq!(&out[HEAD..HEAD + 4], &[0, tag::USES as u8, 0, 1]);
    assert_eq!(&out[HEAD + 4..HEAD + 8], &12u32.to_be_bytes());
    assert_eq!(
        &out[HEAD + ENTRY_HEAD..],
        &[1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 9]
    );
    // a pool listed twice adds up
    let two = Table {
        claims: &[t.claims[0], t.claims[0]],
        ..Table::default()
    };
    assert_eq!(
        PackageHeader::parse(&written(&two))
            .unwrap()
            .claim_of(0x0102_0304, 0x0506_0708),
        18
    );
}

#[test]
fn the_typed_readers_read_the_generated_pools_of_the_design() {
    let claim = |pool: (u32, u32), count| Claim {
        owner: pool.0,
        resource: pool.1,
        count,
    };
    let t = Table {
        claims: &[
            claim(POOL_MACHINE_ROWS, 2),
            claim(POOL_DSP_COST_VOICE, 9),
            claim(POOL_DSP_COST_FX, 11),
            claim(POOL_RECORD_BYTES, 700),
            // a pool no generated resource names
            Claim {
                owner: name_hash("shortcuts"),
                resource: name_hash("bindings"),
                count: 3,
            },
        ],
        ..Table::default()
    };
    let out = written(&t);
    let k = PackageHeader::parse(&out).unwrap();
    assert_eq!(k.machine_rows(), 2);
    assert_eq!(
        (k.dsp_cost_voice(), k.dsp_cost_fx(), k.record_bytes()),
        (9, 11, 700)
    );
    // the names of docs/plans/extensibility.md section 11: the record bytes are a claim on the core arena, the rows are the machines service's types
    assert_eq!(k.claim_of(name_hash("core"), name_hash("arena")), 700);
    assert_eq!(k.claim_of(name_hash("machines"), name_hash("types")), 2);
    assert_eq!(
        k.claim_of(name_hash("machines"), name_hash("voice_cost")),
        9
    );
    assert_eq!(k.claim_of(name_hash("fx"), name_hash("cost")), 11);
    assert_eq!(k.claim_of(name_hash("shortcuts"), name_hash("bindings")), 3);
    assert_eq!((k.param_rows(), k.page_rows()), (0, 0));
}
