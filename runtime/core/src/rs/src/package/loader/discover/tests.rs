use super::fake::{cards, FakeCards};
use super::*;
use dkheader::{name_hash, write_table, Need, Pair, Table};
use std::vec;
use std::vec::Vec;

const KEEP: Table<'static> = Table {
    needs: &[],
    platform_needs: &[],
    claims: &[],
    groups: &[],
    kinds: &[],
    slots: &[],
    hooks: &[],
    exports: &[],
    resources: &[],
    provides: &[],
    bind: &[],
    fw: &[],
    names: &[],
    sites: &[],
    tails: &[],
    callback_order: None,
    service_imports: &[],
    payloads: &[],
    labels: &[],
    identity: None,
    display_name: None,
};

/// A role `role` file with `table` as it is.
fn raw_file(role: u32, table: &[u8]) -> Vec<u8> {
    let off = 0xa0usize;
    let mut f = vec![0u8; off];
    f[dkheader::H_ROLE as usize..][..4].copy_from_slice(&role.to_be_bytes());
    f[dkheader::H_REG_OFF as usize..][..4].copy_from_slice(&(off as u32).to_be_bytes());
    f[dkheader::H_REG_SIZE as usize..][..4].copy_from_slice(&(table.len() as u32).to_be_bytes());
    f.extend_from_slice(table);
    f
}

fn table_of_t(t: &Table) -> Vec<u8> {
    let mut b = vec![0u8; dkheader::table_size(t)];
    write_table(t, &mut b).unwrap();
    b
}

/// A provider file: a header of `role`, then the table of a service `name` that needs `needs`.
fn file(role: u32, name: &str, needs: &[&str]) -> Vec<u8> {
    let ns: Vec<Need> = needs
        .iter()
        .map(|n| Need {
            service: name_hash(n),
            min_version: 0,
            hard: true,
        })
        .collect();
    raw_file(
        role,
        &table_of_t(&Table {
            needs: &ns,
            provides: &[Pair {
                a: name_hash(name),
                b: 0x010000,
            }],
            ..KEEP
        }),
    )
}

fn store_with(files: &[(&str, u32, &[&str])]) -> FakeCards {
    cards(
        files
            .iter()
            .map(|(name, role, needs)| {
                (
                    std::format!("services/{name}.dks"),
                    file(*role, name, needs),
                )
            })
            .collect(),
    )
}

fn run(c: &mut FakeCards, want: &[&str]) -> Found {
    let want: Vec<u32> = want.iter().map(|n| name_hash(n)).collect();
    let mut out = Found::new();
    unsafe { find(c, &want, None, &mut out) };
    out
}

/// A port file (role 2) for the firmware `fw`: the table of the port file with one name and one site.
fn port_file(fw: [u8; 8]) -> Vec<u8> {
    use dkheader::{NameRec, SiteRec};
    let names = [NameRec {
        hash: 1,
        addr: 0x100,
        n: 0,
        kind: 0,
        flags: 0,
    }];
    let sites = [SiteRec {
        hash: 2,
        addr: 0x200,
        len: 6,
        kind: 0,
        flags: 0,
        check: [0; 8],
    }];
    let t = Table {
        provides: &[Pair {
            a: name_hash("port"),
            b: 0x000100,
        }],
        fw: &[fw],
        names: &names,
        sites: &sites,
        ..KEEP
    };
    raw_file(2, &table_of_t(&t))
}

const FW_A: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
const FW_B: [u8; 8] = [9, 9, 9, 9, 9, 9, 9, 9];

fn run_fw(c: &mut FakeCards, want: &[&str], fw: Option<[u8; 8]>) -> Found {
    let want: Vec<u32> = want.iter().map(|n| name_hash(n)).collect();
    let mut out = Found::new();
    unsafe { find(c, &want, fw, &mut out) };
    out
}

#[test]
fn the_port_file_whose_fw_is_the_images_is_found_whatever_its_name_and_the_others_are_ignored() {
    let mut fs = cards(vec![
        ("ports/p-1.16.dkport".into(), port_file(FW_B)),
        ("ports/z-any-name.dkport".into(), port_file(FW_A)),
        ("ports/notes.txt".into(), port_file(FW_A)),
    ]);
    let out = run_fw(&mut fs, &["port"], Some(FW_A));
    assert_eq!(out.n, 1);
    assert_eq!(out.path(0), b"ports/z-any-name.dkport");
    // the planner's copy keeps the PROVIDES item and not the firmware entries
    let keys = PackageHeader::parse(out.table(0)).unwrap();
    assert_eq!(keys.words(tag::PROVIDES, 0).unwrap().0, name_hash("port"));
    assert_eq!(
        (keys.fw_count(), keys.site_count(), keys.name_count()),
        (0, 0, 0)
    );
}

#[test]
fn no_port_file_for_the_firmware_finds_no_provider_and_a_service_is_still_found() {
    let mut fs = cards(vec![
        ("ports/p-1.16.dkport".into(), port_file(FW_B)),
        ("services/lfo.dks".into(), file(1, "lfo", &["port"])),
    ]);
    // another firmware, and an image with no fw_id
    for fw in [Some(FW_A), None] {
        let out = run_fw(&mut fs, &["lfo"], fw);
        assert_eq!(
            (out.n, out.path(0)),
            (1, &b"services/lfo.dks"[..]),
            "{fw:?}"
        );
    }
    // with the matching port file the service and the port file are both providers
    fs.files
        .push((b"ports/p-1.17.dkport".to_vec(), port_file(FW_A)));
    let out = run_fw(&mut fs, &["lfo"], Some(FW_A));
    assert_eq!(
        (out.n, out.path(0), out.path(1)),
        (2, &b"services/lfo.dks"[..], &b"ports/p-1.17.dkport"[..])
    );
}

#[test]
fn a_service_file_in_ports_and_a_port_file_in_services_are_no_providers() {
    // a role 1 file in ports/ and a role 2 file in services/ (the stem `port`)
    let mut fs = cards(vec![
        ("ports/a.dkport".into(), file(1, "port", &[])),
        ("services/port.dks".into(), port_file(FW_A)),
    ]);
    assert_eq!(run_fw(&mut fs, &["port"], Some(FW_A)).n, 0);
}

#[test]
fn a_full_provider_table_sets_truncated_for_a_service_and_for_the_port_file() {
    let names: Vec<std::string::String> = (0..PROVIDER_MAX + 1)
        .map(|i| std::format!("s{i}"))
        .collect();
    let files: Vec<(&str, u32, &[&str])> = names.iter().map(|n| (n.as_str(), 1, &[][..])).collect();
    let want: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
    let out = run(&mut store_with(&files), &want);
    assert_eq!(
        (out.n, out.truncated),
        (PROVIDER_MAX, TRUNC_TABLE),
        "one need too many"
    );
    // exactly PROVIDER_MAX needs: nothing is left unsearched
    let out = run(&mut store_with(&files), &want[..PROVIDER_MAX]);
    assert_eq!((out.n, out.truncated), (PROVIDER_MAX, 0));
    // every slot taken by services and the port file wanted: it has no slot
    let mut fs = store_with(&files[..PROVIDER_MAX]);
    fs.files.push((b"ports/p.dkport".to_vec(), port_file(FW_A)));
    let mut w: Vec<&str> = want[..PROVIDER_MAX].to_vec();
    w.push("port");
    let out = run_fw(&mut fs, &w, Some(FW_A));
    assert_eq!((out.n, out.truncated), (PROVIDER_MAX, TRUNC_TABLE));
}

#[test]
fn a_service_file_of_the_old_format_is_named_with_the_code_that_refuses_it() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let table = |abi: u32| {
        let stock = [0u8; 6];
        let binds = [dkheader::Bind {
            site: 1,
            addr: 0x1000,
            tramp: 0x20,
            stock: &stock,
        }];
        let mut f = raw_file(
            1,
            &table_of_t(&Table {
                provides: &[Pair {
                    a: name_hash("lfo"),
                    b: 0x010000,
                }],
                bind: &binds,
                fw: &[[7; 8]],
                ..KEEP
            }),
        );
        f.resize(0xa0 + f.len().max(0), 0);
        f[dkheader::H_SVC_ABI as usize..][..4].copy_from_slice(&abi.to_be_bytes());
        f
    };
    // a Rust service carries the ABI word that the port file change moved, a C service has 0
    assert_eq!(
        stale(&table(0x1234_5678)),
        Some((dkrt_sdk::E_SVC_ABI, name_hash("lfo")))
    );
    assert_eq!(
        stale(&table(0)),
        Some((dkrt_sdk::E_FORMAT, name_hash("lfo")))
    );
    // the search does not take it, and a file of the new format is no stale file
    assert_eq!(
        run(
            &mut cards(vec![("services/lfo.dks".into(), table(1))]),
            &["lfo"]
        )
        .n,
        0
    );
    assert_eq!(stale(&file(1, "lfo", &[])), None);
}

#[test]
fn no_services_directory_finds_nothing() {
    assert_eq!(run(&mut cards(vec![]), &["lfo"]).n, 0);
}

#[test]
fn one_file_whose_stem_hashes_to_the_need_is_found_with_its_table() {
    let mut fs = store_with(&[("lfo", 1, &[]), ("other", 1, &[])]);
    let out = run(&mut fs, &["lfo"]);
    assert_eq!(out.n, 1);
    assert_eq!(out.path(0), b"services/lfo.dks");
    let keys = PackageHeader::parse(out.table(0)).unwrap();
    assert_eq!(keys.words(tag::PROVIDES, 0).unwrap().0, name_hash("lfo"));
    assert_eq!(run(&mut fs, &["missing"]).n, 0);
}

#[test]
fn the_needs_of_a_provider_are_searched_too_whatever_the_listing_order() {
    // "base" lists before "top": it is found only because the folder is listed once and remembered
    let mut fs = store_with(&[("top", 1, &["base", "runtime"]), ("base", 1, &[])]);
    let out = run(&mut fs, &["top"]);
    assert_eq!(out.n, 2);
    assert_eq!(out.path(0), b"services/top.dks");
    assert_eq!(out.path(1), b"services/base.dks");
}

/// The port file with `n` names: its table is over `TABLE_MAX` (12 bytes a name).
fn big_port_file(n: usize) -> Vec<u8> {
    let names: Vec<dkheader::NameRec> = (0..n)
        .map(|i| dkheader::NameRec {
            hash: i as u32 + 1,
            addr: 0x1000 + i as u32,
            n: 0,
            kind: 0,
            flags: 0,
        })
        .collect();
    raw_file(
        2,
        &table_of_t(&Table {
            provides: &[Pair {
                a: name_hash("port"),
                b: 0x000100,
            }],
            fw: &[FW_A],
            names: &names,
            ..KEEP
        }),
    )
}

#[test]
fn a_port_file_whose_full_table_is_over_the_table_limit_is_found_and_its_need_is_met() {
    let f = big_port_file(80);
    let full =
        u32::from_be_bytes(f[dkheader::H_REG_SIZE as usize..][..4].try_into().unwrap()) as usize;
    assert!(full > TABLE_MAX, "{full}");
    let mut fs = cards(vec![("ports/big.dkport".into(), f)]);
    let out = run_fw(&mut fs, &["port"], Some(FW_A));
    assert_eq!(out.n, 1);
    // the planner's copy is the table without FW, FWNAMES and SITES (their tags are the highest), with its one PROVIDES
    let keys = PackageHeader::parse(out.table(0)).unwrap();
    assert_eq!(
        (keys.count(tag::FW), keys.name_count(), keys.site_count()),
        (0, 0, 0)
    );
    assert_eq!(keys.count(tag::PROVIDES), 1);
    assert!(out.table(0).len() <= TABLE_MAX);
    let user = table_of_t(&Table {
        needs: &[Need {
            service: name_hash("port"),
            min_version: 0x000100,
            hard: true,
        }],
        ..KEEP
    });
    // the graph of the user and the port file as the search kept it: the need is met
    let tables = [
        (dkrt_abi::package::PackageId(0), user.as_slice()),
        (
            dkrt_abi::package::PackageId(dkrt_abi::PROVIDER_BASE as u8),
            out.table(0),
        ),
    ];
    let g = dkrt_lifecycle::PackageGraph::from_tables(&tables, &[]).unwrap();
    let order = g
        .bring_up_order(
            &[dkrt_abi::package::PackageId(0)],
            &dkrt_lifecycle::LiveSet::new(),
        )
        .unwrap();
    assert_eq!(
        order.as_slice(),
        [
            dkrt_abi::package::PackageId(dkrt_abi::PROVIDER_BASE as u8),
            dkrt_abi::package::PackageId(0)
        ]
    );
}

#[test]
fn a_stem_over_50_bytes_is_skipped_so_its_path_fits_a_selection_path() {
    let ok = "a".repeat(50);
    let long = "b".repeat(51);
    assert!(PATH_CAP < 64, "services/ + 50 + .dks + NUL fit 64 bytes");
    let mut fs = store_with(&[(&ok, 1, &[]), (&long, 1, &[])]);
    assert_eq!(run(&mut fs, &[&ok]).n, 1);
    assert_eq!(run(&mut fs, &[&long]).n, 0);
}

#[test]
fn a_busy_listing_finds_nothing() {
    let mut fs = store_with(&[("lfo", 1, &[])]);
    fs.busy = true;
    assert_eq!(run(&mut fs, &["lfo"]).n, 0);
    fs.busy = false;
    assert_eq!(run(&mut fs, &["lfo"]).n, 1);
}

#[test]
fn a_file_with_the_wrong_role_or_in_a_subfolder_is_skipped() {
    let mut fs = store_with(&[("lfo", 0, &[]), ("fx", 1, &[])]);
    assert_eq!(run(&mut fs, &["lfo"]).n, 0);
    assert_eq!(run(&mut fs, &["lfo", "fx"]).n, 1);
    let mut fs = cards(vec![("services/sub/lfo.dks".into(), file(1, "lfo", &[]))]);
    assert_eq!(run(&mut fs, &["lfo"]).n, 0);
}

fn table_bytes(provides: &[Pair]) -> Vec<u8> {
    table_of_t(&Table { provides, ..KEEP })
}

fn found_in(table: &[u8]) -> usize {
    run(
        &mut cards(vec![("services/bad.dks".into(), raw_file(1, table))]),
        &["bad"],
    )
    .n
}

#[test]
fn a_provider_with_a_malformed_or_wrong_table_is_skipped() {
    let one = [Pair {
        a: name_hash("bad"),
        b: 0x010000,
    }];
    assert_eq!(found_in(&table_bytes(&one)), 1);
    // a version 1 table
    let mut v1 = table_bytes(&one);
    v1[4..6].copy_from_slice(&1u16.to_be_bytes());
    assert_eq!(found_in(&v1), 0);
    // two PROVIDES items
    assert_eq!(
        found_in(&table_bytes(&[
            Pair {
                a: name_hash("bad"),
                b: 0x010000
            },
            Pair {
                a: name_hash("other"),
                b: 0
            }
        ])),
        0
    );
    // a header that claims more entries than the table holds
    let mut more = table_bytes(&one);
    let n = u16::from_be_bytes([more[6], more[7]]);
    more[6..8].copy_from_slice(&(n + 1).to_be_bytes());
    assert_eq!(found_in(&more), 0);
    // bytes after the last entry
    let mut trailing = table_bytes(&one);
    trailing.extend_from_slice(&[0; 4]);
    assert_eq!(found_in(&trailing), 0);
}

#[test]
fn a_folder_with_more_files_than_the_search_remembers_sets_truncated() {
    let names: Vec<std::string::String> = (0..CAND_MAX + 1).map(|k| std::format!("c{k}")).collect();
    let files: Vec<(&str, u32, &[&str])> =
        names.iter().map(|n| (n.as_str(), 1u32, &[][..])).collect();
    assert_eq!(run(&mut store_with(&files), &["c0"]).truncated, TRUNC_FILES);
    let mut fs = store_with(&files[..CAND_MAX]);
    assert_eq!(run(&mut fs, &["c0"]).truncated, 0);
    // more distinct needs than the search list holds
    let want: Vec<u32> = (0..WANT_MAX as u32 + 1).collect();
    let mut out = Found::new();
    unsafe { find(&mut fs, &want, None, &mut out) };
    assert_eq!(out.truncated, TRUNC_NEEDS);
}

#[test]
fn the_search_stops_at_the_provider_cap() {
    let names: Vec<std::string::String> = (0..PROVIDER_MAX + 2)
        .map(|k| std::format!("s{k}"))
        .collect();
    let files: Vec<(&str, u32, &[&str])> =
        names.iter().map(|n| (n.as_str(), 1u32, &[][..])).collect();
    let want: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
    assert_eq!(run(&mut store_with(&files), &want).n, PROVIDER_MAX);
}
/// The store of `FakeCards` with a count of the listings and files that cannot be staged.
struct Counting {
    inner: FakeCards,
    lists: usize,
    unreadable: Vec<Vec<u8>>,
}

impl Cards for Counting {
    unsafe fn list(&mut self, prefix: *const u8, out: *mut DkrtStoreEntry, max: u32) -> i32 {
        self.lists += 1;
        self.inner.list(prefix, out, max)
    }
    unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32> {
        let key = core::slice::from_raw_parts(path, dkrt_abi::mem::cstr_len(path, 64));
        if self.unreadable.iter().any(|p| p == key) {
            return Err(dkrt_sdk::E_NOT_FOUND);
        }
        self.inner.stage(path)
    }
}

fn counting(files: &[(&str, u32, &[&str])], unreadable: &[&str]) -> Counting {
    Counting {
        inner: store_with(files),
        lists: 0,
        unreadable: unreadable
            .iter()
            .map(|n| std::format!("services/{n}.dks").into_bytes())
            .collect(),
    }
}

fn run_counting(c: &mut Counting, want: &[&str]) -> Found {
    let want: Vec<u32> = want.iter().map(|n| name_hash(n)).collect();
    let mut out = Found::new();
    unsafe { find(c, &want, None, &mut out) };
    out
}

#[test]
fn an_empty_search_does_not_list_the_folder_and_a_need_named_twice_finds_one_provider() {
    let mut c = counting(&[("lfo", 1, &[])], &[]);
    assert_eq!(run_counting(&mut c, &[]).n, 0);
    assert_eq!(c.lists, 0, "no need, no listing");
    let out = run_counting(&mut c, &["lfo", "lfo"]);
    assert_eq!((out.n, c.lists), (1, 1), "one listing, one provider");
}

#[test]
fn only_a_file_services_stem_dks_is_a_candidate() {
    assert_eq!(stem_of(b"services/lfo.dks"), Some(&b"lfo"[..]));
    assert_eq!(stem_of(b"services/a.dks"), Some(&b"a"[..]));
    // another extension, no stem, a path as short as the folder and the extension, a file in a subfolder, a stem over the limit
    assert_eq!(stem_of(b"services/lfo.dkm"), None);
    assert_eq!(stem_of(b"services/lfo.dks.bak"), None);
    assert_eq!(stem_of(b"services/.dks"), None);
    assert_eq!(stem_of(b"lfo.dks"), None);
    assert_eq!(stem_of(b"services/a/b.dks"), None);
    let long = std::format!("services/{}.dks", "n".repeat(STEM_MAX + 1));
    assert_eq!(stem_of(long.as_bytes()), None);
    // a file of the folder with another extension is not found, whatever its stem
    let mut fs = cards(vec![("services/lfo.txt".into(), file(1, "lfo", &[]))]);
    assert_eq!(run(&mut fs, &["lfo"]).n, 0);
}

#[test]
fn a_provider_whose_table_lies_outside_the_file_or_is_over_the_planner_limit_is_skipped() {
    let one = [Pair {
        a: name_hash("bad"),
        b: 0x010000,
    }];
    let good = raw_file(1, &table_bytes(&one));
    let store = |f: Vec<u8>| cards(vec![("services/bad.dks".into(), f)]);
    assert_eq!(run(&mut store(good.clone()), &["bad"]).n, 1);
    // the table offset is past the file end, and the table runs past it
    let mut past = good.clone();
    let end = past.len() as u32;
    past[dkheader::H_REG_OFF as usize..][..4].copy_from_slice(&(end + 4).to_be_bytes());
    assert_eq!(run(&mut store(past), &["bad"]).n, 0);
    let mut runs_over = good.clone();
    let len = u32::from_be_bytes(
        runs_over[dkheader::H_REG_SIZE as usize..][..4]
            .try_into()
            .unwrap(),
    );
    runs_over[dkheader::H_REG_SIZE as usize..][..4].copy_from_slice(&(len + 4).to_be_bytes());
    assert_eq!(run(&mut store(runs_over), &["bad"]).n, 0);
    // a table of less than a head, and a file shorter than the header words
    let mut tiny = good.clone();
    tiny[dkheader::H_REG_SIZE as usize..][..4].copy_from_slice(&4u32.to_be_bytes());
    assert_eq!(run(&mut store(tiny), &["bad"]).n, 0);
    assert_eq!(
        run(
            &mut store(good[..dkheader::H_REG_SIZE as usize].to_vec()),
            &["bad"]
        )
        .n,
        0
    );
    // a table over the planner's limit without an entry to cut
    let needs: Vec<Need> = (0..TABLE_MAX as u32 / 8)
        .map(|k| Need {
            service: 1000 + k,
            min_version: 0,
            hard: false,
        })
        .collect();
    let big = table_of_t(&Table {
        needs: &needs,
        provides: &one,
        ..KEEP
    });
    assert!(big.len() > TABLE_MAX);
    assert_eq!(run(&mut store(raw_file(1, &big)), &["bad"]).n, 0);
}

#[test]
fn a_file_that_cannot_be_staged_is_skipped_and_the_search_goes_on() {
    let mut c = counting(&[("a", 1, &[]), ("b", 1, &[])], &["a"]);
    let out = run_counting(&mut c, &["a", "b"]);
    assert_eq!(out.n, 1);
    assert_eq!(out.path(0), b"services/b.dks");
    assert!(
        out.table_len[0] > 0,
        "the slot of the failed read holds the next provider"
    );
}

#[test]
fn find_more_reports_a_busy_store_and_a_later_search_finds_the_provider() {
    let mut fs = store_with(&[("lfo", 1, &[])]);
    let want = [name_hash("lfo")];
    let mut out = Found::new();
    fs.busy = true;
    assert_eq!(
        unsafe { find_more(&mut fs, &want, None, &mut out) },
        dkrt_sdk::E_BUSY
    );
    assert_eq!(out.n, 0);
    fs.busy = false;
    assert_eq!(
        unsafe { find_more(&mut fs, &want, None, &mut out) },
        dkrt_sdk::OK
    );
    assert_eq!((out.n, out.path(0)), (1, &b"services/lfo.dks"[..]));
    // `find` keeps its rule: a busy store finds nothing without an error
    fs.busy = true;
    assert_eq!(run_fw(&mut fs, &["lfo"], None).n, 0);
}

#[test]
fn a_second_search_does_not_add_the_port_provider_twice() {
    let mut fs = cards(vec![
        ("ports/p.dkport".into(), port_file(FW_A)),
        ("services/lfo.dks".into(), file(1, "lfo", &["port"])),
    ]);
    let mut out = Found::new();
    unsafe {
        find(&mut fs, &[name_hash("port")], Some(FW_A), &mut out);
        assert_eq!((out.n, out.path(0)), (1, &b"ports/p.dkport"[..]));
        // a service that needs the port is searched for afterwards: the port hash is in the search again
        assert_eq!(
            find_more(&mut fs, &[name_hash("lfo")], Some(FW_A), &mut out),
            dkrt_sdk::OK
        );
    }
    assert_eq!(out.n, 2);
    assert_eq!(
        (out.path(0), out.path(1)),
        (&b"ports/p.dkport"[..], &b"services/lfo.dks"[..])
    );
}
