//! The needs `patchkit needs` infers from a packed module's contents are what the runtime takes of each resource when it loads the module (the seam the device test
//! `inferred-needs` held, now over the real packed files without firmware): the arena blocks of a module without a DSP section are the `ARENA` of its needs, and the
//! units its records claim of the pools of the machines and effect services in the ledger are the claims of its needs. The DSP area, the DSP range and the rows of the
//! MODULES record exist only once the DSP loader has placed the image on the device: `inferred-needs.device.test.ts` keeps those for the modules with a DSP section.
use super::*;
use dkrt_fit::ledger::{Owner, OwnerId, PoolKey};

const fn module(leaf: &'static str, nx: &'static str) -> Fixture {
    Fixture { leaf, nx }
}

/// Modules with no DSP section: the arena block is the whole of what they take. (`digikit/probe` holds 16 bytes more on the host than its needs name, and `digikit/remote` needs a service the assembly card does not hold: both stay with the device test.)
const NO_DSP: [Fixture; 2] = [
    module("debug", "digikit/debug"),
    module("c-demo", "test/c-demo"),
];

/// Modules with machines or effects: their claims reach the pools of the services.
const WITH_ROWS: [Fixture; 3] = [
    module("sine", "test/sine"),
    module("dyn-dn2", "test/dyn-dn2"),
    module("dyn-fx-gain", "test/dyn-fx-gain"),
];

/// The pools the claims of a module name: (service, pool).
const POOLS: [(&str, &str); 5] = [
    ("machines", "types"),
    ("machines", "voice_rows"),
    ("machines", "param_rows"),
    ("machines", "page_rows"),
    ("fx", "slots"),
];

/// Why module 0 was refused, with the module or provider an `E_IMPORT` refusal found absent (the loader's `missing`), so a refusal names its cause.
fn refused(run: &Run) -> String {
    let missing = crate::package::loader::missing();
    let name = String::from_utf8_lossy(&missing);
    format!(
        "{:?}, missing {:?}",
        run.refusal(0),
        name.trim_end_matches('\0')
    )
}

/// What `patchkit needs --json` reports for the packed file of `m`: `ARENA` and the claims `(owner, pool, units)`.
fn needs_of(dev: Dev, m: &Fixture) -> (u32, Vec<(u32, u32, u32)>) {
    let file = format!("dist/modules/{}/{}.dkm", dev.name, m.leaf);
    let out = std::process::Command::new(repo().join("dist/patchkit/patchkit"))
        .current_dir(repo())
        .args(["needs", "--json", &file])
        .output()
        .unwrap_or_else(|e| panic!("patchkit needs: {e}; run `pnpm nx:pilot run patchkit:cli`"));
    assert!(
        out.status.success(),
        "patchkit needs {file}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let n = &json[&file];
    let num = |v: &serde_json::Value| v.as_u64().unwrap() as u32;
    let claims = n["claims"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (num(&c["owner"]), num(&c["pool"]), num(&c["units"])))
        .collect();
    (num(&n["ARENA"]), claims)
}

/// The bytes the host's loader holds beyond the ARENA of the needs, from one cause. The needs lay the record behind the image and bss with the device's alignment
/// (`dkheader::RECORD_ALIGN`, 2); the host test lays it out with `align_of::<ModuleRecord>()` of the host (8 on a 64-bit host), so the block can be up to one arena step larger.
/// The device's own alignment is pinned against `RECORD_ALIGN` at compile time (`records/module_record.rs`), so this difference exists only on the host. The sizes of the record and
/// its settings part are the device's in both (the same `RECORD_BYTES` and `RECORD_UI_BYTES`), so the difference is exactly this layout.
fn host_layout_extra(dev: Dev, m: &Fixture) -> u32 {
    let file = packed(dev, m.leaf, "dkm", m.nx);
    let word = |at: u32| u32::from_be_bytes(file[at as usize..at as usize + 4].try_into().unwrap());
    let total = word(dkheader::H_IMAGE_SIZE) + word(dkheader::H_BSS);
    let (import_off, import_n) = (word(dkheader::H_IMPORT_OFF), word(dkheader::H_IMPORT_N));
    let ui = (0..import_n).any(|i| {
        let at = (import_off + i * dkheader::CF_IMPORT_LEN) as usize;
        let name = &file[at..at + dkheader::CF_IMPORT_LEN as usize];
        let len = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        dkheader::imports_ui(&name[..len])
    });
    let ui_bytes = if ui { dkheader::RECORD_UI_BYTES } else { 0 };
    let host_align = core::mem::align_of::<crate::package::records::ModuleRecord>().max(2) as u32;
    let block = |align| {
        let tail = dkheader::record_tail(total, dkheader::RECORD_BYTES, ui_bytes, align);
        dkheader::arena_block(tail.bytes).unwrap()
    };
    block(host_align) - block(dkheader::RECORD_ALIGN)
}

#[test]
fn the_arena_blocks_of_a_module_without_dsp_are_the_arena_of_its_needs() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        for m in &NO_DSP {
            let (arena, _) = needs_of(*dev, m);
            unsafe {
                let (mut l, plan) = planned(*dev, &image, &[m], &SERVICES);
                let _dsp = dsp_env(*dev, &l, &plan);
                let run = boot_run(&mut l, &plan, &[m], true);
                assert!(
                    run.is_up(PackageId(0)),
                    "{} {}: {}",
                    dev.name,
                    m.leaf,
                    refused(&run)
                );
                let taken: u32 =
                    l.m.live
                        .iter()
                        .map(|b| dkheader::arena_block(b.1.len() as u32 * 16).unwrap())
                        .sum();
                assert_eq!(
                    taken,
                    arena + host_layout_extra(*dev, m),
                    "{} {}: the blocks the loader holds (image, bss, records) against ARENA of its needs",
                    dev.name, m.leaf
                );
            }
            let _ = clean_state();
        }
    }
}

#[test]
fn the_units_a_module_claims_in_the_ledger_are_the_claims_of_its_needs() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        for m in &WITH_ROWS {
            let (_, claims) = needs_of(*dev, m);
            unsafe {
                let (mut l, plan) = planned(*dev, &image, &[m], &SERVICES);
                // the host places no DSP image: without the section the module loads and its records claim as its header says
                swap_module(&mut l, 0, m.leaf, without_dsp(*dev, m));
                let _dsp = dsp_env(*dev, &l, &plan);
                let run = boot_run(&mut l, &plan, &[m], true);
                assert!(
                    run.is_up(PackageId(0)),
                    "{} {}: {}",
                    dev.name,
                    m.leaf,
                    refused(&run)
                );
                for (service, pool) in POOLS {
                    let want: u32 = claims
                        .iter()
                        .filter(|c| c.0 == name_hash(service) && c.1 == name_hash(pool))
                        .map(|c| c.2)
                        .sum();
                    // a service that is not on the card for this module reports no pool: nothing is taken of it
                    let got = (0..plan.np)
                        .map(|j| PackageId((PROVIDER_BASE + j) as u8))
                        .filter(|p| {
                            run.pm
                                .graph()
                                .node(*p)
                                .and_then(|n| n.provides())
                                .is_some_and(|a| a.name() == name_hash(service))
                        })
                        .find_map(|p| {
                            run.pm.ledger().pool_report(PoolKey::new(
                                Owner::Package(OwnerId(p.0)),
                                name_hash(pool),
                            ))
                        })
                        .map_or(0, |r| r.used());
                    assert_eq!(
                        got, want,
                        "{} {}: {service}.{pool} taken (ledger) against the claims of its needs {claims:?}",
                        dev.name, m.leaf
                    );
                }
            }
            let _ = clean_state();
        }
    }
}
