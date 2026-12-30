//! The checks of a service reload (`provider_check`, `provider_prepare`) and the teardown entries of a service (`reload_quiesce`, `reload_abort`).
use super::*;
use dkheader::{name_hash, Pair, Table};

const SVC_REC: usize = PROVIDER_BASE;
/// The store path of the service, NUL terminated.
const SVC_PATH0: &[u8] = b"services/svc-test.dks\0";

/// The table of the test service with the exports `exports` (name, image offset) and the PROVIDES version `version`.
fn svc_with(exports: &[(&str, u32)], version: u32) -> Vec<u8> {
    svc_with_hooks(exports, version, &["hook.a"])
}

/// [`svc_with`] with the hooks `hooks` (names; each at entry 4).
fn svc_with_hooks(exports: &[(&str, u32)], version: u32, hooks: &[&str]) -> Vec<u8> {
    let mut e: Vec<Pair> = exports
        .iter()
        .map(|(n, o)| Pair {
            a: name_hash(n),
            b: *o,
        })
        .collect();
    e.sort_by_key(|p| p.a);
    let provides = [Pair {
        a: name_hash(SVC),
        b: version,
    }];
    let mut hooks: Vec<Pair> = hooks
        .iter()
        .map(|n| Pair {
            a: name_hash(n),
            b: 4,
        })
        .collect();
    hooks.sort_by_key(|p| p.a);
    let t = Table {
        provides: &provides,
        exports: &e,
        hooks: &hooks,
        ..Default::default()
    };
    service_file(&t, 0)
}

/// A boot of the consumer `a` (needs `svc-test` at 0.8.2, imports its export `dk_svctest_ping`) over the service file `svc`: both are up, the service is provider record 0.
pub(super) unsafe fn up() -> (
    Fake,
    Box<crate::package::lifecycle::Rt<FakePlatform, FakeImages, FakeRegistry>>,
) {
    let mut l = staged_boot(
        svc_with(&[("dk_svctest_ping", 8)], 0x000802),
        consumer_file(&user_table()),
    );
    l.find_providers(1);
    let rt = boot_selection(&mut l, &[PATH]);
    assert_eq!(
        (records::module(SVC_REC).used, records::module(0).used),
        (1, 1),
        "the boot brought the service and its consumer up"
    );
    (l, rt)
}

fn put_svc(l: &mut Fake, file: Vec<u8>) {
    l.m.files
        .insert(SVC_PATH0[..SVC_PATH0.len() - 1].to_vec(), file);
}

#[test]
fn a_service_check_accepts_a_file_that_keeps_its_exports_and_changes_nothing() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = up();
        let (base, sites, exports, table) = (
            records::module(SVC_REC).base,
            l.installer.count(),
            l.exports.count(),
            l.found.table(0).to_vec(),
        );
        let site = site_bytes(&l, 6);
        // the old exports and one more, and a newer minor
        put_svc(
            &mut l,
            svc_with(&[("dk_svctest_ping", 8), ("dk_svctest_pong", 12)], 0x000803),
        );
        assert_eq!(
            l.provider_check(SVC_REC, SVC_PATH0.as_ptr()),
            OK,
            "the sites of the old record count as stock"
        );
        assert_eq!(
            (
                records::module(SVC_REC).base,
                l.installer.count(),
                l.exports.count(),
                l.found.table(0).to_vec(),
                site_bytes(&l, 6)
            ),
            (base, sites, exports, table, site)
        );
        assert_eq!(records::module(SVC_REC).used, 1);
    }
}

/// The `E_BOOT_ONLY` rule of the reload (`interrupt_entered`) reads the site's flags from the port table: the port file lists one relay interrupt site and one plain one. A service
/// that hooks only the relay site is no interrupt entry the reload has to wait for; one that hooks the plain site is refused still.
#[test]
fn a_service_hooking_only_a_relay_interrupt_site_is_not_boot_only_and_one_hooking_a_plain_interrupt_site_still_is(
) {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = up();
        let irq = dkheader::CTX_IRQ << dkheader::FLAG_CTX_SHIFT;
        let tail = dkheader::SITE_TAIL;
        let mut sites = [
            (
                (
                    "hook.a",
                    SITE,
                    STOCK.len() as u16,
                    dkheader::SITE_RAW,
                    check8(&STOCK),
                ),
                0,
            ),
            (
                ("hook.irq.relay", 0x2000, 8, tail, [0; 8]),
                irq | dkheader::FLAG_RELAY,
            ),
            (("hook.irq.plain", 0x2100, 8, tail, [0; 8]), irq),
        ];
        sites.sort_by_key(|((name, ..), _)| name_hash(name));
        put_port(&mut l, &sites);
        let rules = |l: &Fake, hook: &str| {
            let file = svc_with_hooks(&[("dk_svctest_ping", 8)], 0x000802, &["hook.a", hook]);
            l.provider_rules(0, SVC_REC, &file).map(|_| ())
        };
        assert_eq!(rules(&l, "hook.irq.relay"), Ok(()));
        assert_eq!(rules(&l, "hook.irq.plain"), Err(E_BOOT_ONLY));
    }
}

/// The hook mode of a port site: a plain site is `Plain`, a relay site is `Relay` with the builder of its `TAILS` recipe (its length and resume offset), and a relay site with no recipe (a raw site)
/// is `E_FORMAT`.
#[test]
fn the_hook_mode_of_a_port_site_is_plain_relay_with_its_tail_or_a_format_error() {
    use crate::package::loader::install::HookMode;
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = up();
        let irq = dkheader::CTX_IRQ << dkheader::FLAG_CTX_SHIFT;
        let tail = dkheader::SITE_TAIL;
        let mut sites = [
            (
                ("hook.irq.relay", 0x2000, 8, tail, [0; 8]),
                irq | dkheader::FLAG_RELAY,
            ),
            (("hook.irq.plain", 0x2100, 8, tail, [0; 8]), irq),
            (
                ("hook.irq.raw", 0x2200, 8, dkheader::SITE_RAW, [0; 8]),
                irq | dkheader::FLAG_RELAY,
            ),
            (
                ("hook.irq.chain", 0x2300, 8, tail, [0; 8]),
                irq | dkheader::FLAG_RELAY | dkheader::RelayPolicy::Chain.flags(),
            ),
            (
                ("hook.irq.reserved", 0x2400, 8, tail, [0; 8]),
                irq | dkheader::FLAG_RELAY | dkheader::FLAG_POLICY_MASK,
            ),
        ];
        sites.sort_by_key(|((name, ..), _)| name_hash(name));
        put_port(&mut l, &sites);
        let (keys, _, _) = l.port_keys().unwrap();
        let mode = |name: &str| {
            let s = keys.find_site(name_hash(name)).unwrap();
            crate::package::loader::port::hook_mode(&keys, &s)
        };
        assert_eq!(mode("hook.irq.plain"), Ok(HookMode::Plain));
        assert!(
            matches!(mode("hook.irq.relay"), Ok(HookMode::Relay { tail, policy })
                if tail.len() == 12 && tail.resume() == 6 && policy == dkheader::RelayPolicy::Single),
            "the mode carries the builder of the TAILS recipe: a call and a jump, resuming after the call; no policy bits are the single policy"
        );
        assert!(
            matches!(mode("hook.irq.chain"), Ok(HookMode::Relay { policy, .. }) if policy == dkheader::RelayPolicy::Chain),
            "the policy comes from flag bits 4 and 5"
        );
        assert_eq!(
            mode("hook.irq.reserved"),
            Err(E_FORMAT),
            "the reserved policy value"
        );
        assert_eq!(mode("hook.irq.raw"), Err(E_FORMAT));
    }
}

#[test]
fn a_service_check_refuses_a_dropped_export_another_name_a_new_major_a_damaged_file_and_a_dsp_part()
{
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = up();
        let mut check = |l: &mut Fake, f: Vec<u8>| {
            put_svc(l, f);
            l.provider_check(SVC_REC, SVC_PATH0.as_ptr())
        };
        assert_eq!(
            check(&mut l, svc_with(&[("dk_svctest_other", 8)], 0x000802)),
            E_RELOAD_KEYS,
            "a consumer imports the old export by name"
        );
        let mut other = svc_with(&[("dk_svctest_ping", 8)], 0x000802);
        other[dkheader::H_NAME as usize] = b'z';
        seal(&mut other);
        assert_eq!(check(&mut l, other), E_FORMAT);
        assert_eq!(
            check(&mut l, svc_with(&[("dk_svctest_ping", 8)], 0x000801)),
            E_CONTRACT,
            "the consumer needs 0.8.2 and the file offers less"
        );
        let mut bad = svc_with(&[("dk_svctest_ping", 8)], 0x000802);
        bad[0] ^= 1;
        assert_eq!(check(&mut l, bad), E_FORMAT);
        let mut dsp = svc_with(&[("dk_svctest_ping", 8)], 0x000802);
        put(&mut dsp, dkheader::H_DSP_SIZE, 64);
        seal(&mut dsp);
        assert_eq!(
            check(&mut l, dsp),
            E_BOOT_ONLY,
            "no DSP step in the closure reload"
        );
        l.m.files.remove(&SVC_PATH0[..SVC_PATH0.len() - 1].to_vec());
        assert_eq!(
            l.provider_check(SVC_REC, SVC_PATH0.as_ptr()),
            E_NOT_FOUND,
            "the new file is not in the store"
        );
        // a record that is no loaded service
        assert_eq!(l.provider_check(0, SVC_PATH0.as_ptr()), E_NOT_FOUND);
        assert_eq!(
            l.provider_check(SVC_REC + 1, SVC_PATH0.as_ptr()),
            E_NOT_FOUND
        );
        assert_eq!(
            (records::module(SVC_REC).used, records::module(0).used),
            (1, 1)
        );
    }
}

#[test]
fn a_service_check_takes_a_file_that_imports_the_settings_overlay_registration() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = up();
        let plain = svc_with(&[("dk_svctest_ping", 8)], 0x000802);
        let f = service_file_of(
            module_file_with(&[], &[b"dkc_settings_overlay_set"]),
            &Table {
                provides: &[Pair {
                    a: name_hash(SVC),
                    b: 0x000802,
                }],
                exports: &[Pair {
                    a: name_hash("dk_svctest_ping"),
                    b: 8,
                }],
                ..Default::default()
            },
            0,
        );
        assert_eq!(l.provider_rules(0, SVC_REC, &plain).map(|_| ()), Ok(()));
        assert_eq!(l.provider_rules(0, SVC_REC, &f).map(|_| ()), Ok(()), "a reload carries its per-project state (State part); only a first bring-up is refused (live.rs)");
    }
}

#[test]
fn a_service_prepare_keeps_the_new_table_for_the_graph_and_a_check_does_not() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = up();
        let old = l.found.table(0).to_vec();
        put_svc(
            &mut l,
            svc_with(&[("dk_svctest_ping", 8), ("dk_svctest_pong", 12)], 0x000802),
        );
        assert_eq!(l.provider_check(SVC_REC, SVC_PATH0.as_ptr()), OK);
        assert_eq!(l.found.table(0), &old[..], "the check keeps the old table");
        assert_eq!(l.provider_prepare(SVC_REC, SVC_PATH0.as_ptr()), OK);
        let kept = PackageHeader::parse(l.found.table(0)).unwrap();
        assert!(
            kept.words(dkheader::tag::EXPORTS, 1).is_some(),
            "the table of the new file"
        );
        // a file that changed since the check is held to the same rules
        put_svc(&mut l, svc_with(&[("dk_svctest_pong", 12)], 0x000802));
        let kept_len = l.found.table_len[0];
        assert_eq!(
            l.provider_prepare(SVC_REC, SVC_PATH0.as_ptr()),
            E_RELOAD_KEYS
        );
        assert_eq!(
            l.found.table_len[0], kept_len,
            "a refused file changes no table"
        );
    }
}

#[test]
fn a_service_quiesce_stops_its_tick_and_an_abort_gives_it_back() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = up();
        crate::package::entry::publish_tick(SVC_REC, 0x1234);
        assert_eq!(
            l.reload_quiesce(SVC_REC),
            E_BUSY,
            "the entries are closed, two blocks must pass"
        );
        assert_eq!(
            crate::package::entry::tick_of(SVC_REC),
            0,
            "no new tick call"
        );
        l.p.tick(2);
        assert_eq!(l.reload_quiesce(SVC_REC), OK);
        assert!(l.reload_abort(SVC_REC));
        assert_eq!(
            crate::package::entry::tick_of(SVC_REC),
            0x1234,
            "the old service gets its tick back"
        );
        assert_eq!(l.torn[SVC_REC], 0);
        assert_eq!(
            l.reload_quiesce(SVC_REC + 1),
            E_NOT_FOUND,
            "an unused provider record"
        );
        crate::package::entry::publish_tick(SVC_REC, 0);
    }
}
