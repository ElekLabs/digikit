//! Two providers of one hook site over the real packed `svc-test` (docs/plans/extensibility.md section 4): each hook site is a pool of capacity 1, so the second provider that takes the
//! site the first owns is short of the site pool (`E_PLAN_FIT`, the first named as the holder by the ledger) and its dependent is refused for the need that failed. The second
//! provider is the packed file with another service name in `PROVIDES`; its dependent is the packed `svc-test-user` with another module name and its need changed to the second name.
use super::*;
use dkheader::{name_hash, tag};

/// A copy of `file` with the sha made right again after `edit`.
fn edited(file: &[u8], edit: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut f = file.to_vec();
    edit(&mut f);
    seal(&mut f);
    f
}

fn put32(f: &mut [u8], at: usize, v: u32) {
    f[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

#[test]
fn the_second_provider_of_a_hook_site_is_short_of_the_site_pool_and_its_dependent_is_refused() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            // the card carries `svc-test-user` and a carrier module slot (`local-ping-user`) whose file is replaced below by the dependent of the second provider
            let (mut l, _plan) = planned(*dev, &image, &[&SVC_USER, &LOCAL_PING_USER], &[SVC_TEST]);
            let second = edited(&service_file(*dev, SVC_TEST.leaf, SVC_TEST.nx), |f| {
                let (at, count) = entry_of(f, tag::PROVIDES).expect("the service provides");
                assert_eq!(count, 1);
                put32(f, at, name_hash("svc-test-b"));
            });
            l.m.files
                .push((b"services/svc-test-b.dks".to_vec(), second));
            let user_b = edited(&packed(*dev, SVC_USER.leaf, "dkm", SVC_USER.nx), |f| {
                let name = dkheader::H_NAME as usize;
                f[name..name + dkheader::NAME_LEN as usize].fill(0);
                f[name..name + 15].copy_from_slice(b"svc-test-user-b");
                let (at, count) = entry_of(f, tag::NEEDS).expect("the user needs a service");
                let mut changed = 0;
                for k in 0..count {
                    if be(f, (at + 12 * k) as u32) == name_hash("svc-test") {
                        put32(f, at + 12 * k, name_hash("svc-test-b"));
                        changed += 1;
                    }
                }
                assert_eq!(changed, 1, "{}: one need of svc-test", dev.name);
            });
            swap_module(&mut l, 1, LOCAL_PING_USER.leaf, user_b);
            l.reset_plan();
            l.capture(0, &packed(*dev, SVC_USER.leaf, "dkm", SVC_USER.nx));
            let carrier =
                l.m.files
                    .iter()
                    .find(|(n, _)| n == b"modules/local-ping-user.dkm")
                    .unwrap()
                    .1
                    .clone();
            l.capture(1, &carrier);
            l.find_providers(2);
            let plan = Plan {
                n: 2,
                np: l.found.n,
            };
            assert_eq!(
                plan.np, 3,
                "{}: the port file and both providers are found",
                dev.name
            );

            let run = boot_run(&mut l, &plan, &[&SVC_USER, &LOCAL_PING_USER], false);
            assert_eq!(
                run.verdict(0),
                Verdict::Accepted,
                "{}: the user of the first provider loads",
                dev.name
            );
            assert_eq!(
                run.verdict(1).result(),
                E_MISSING,
                "{}: the user of the second is refused for its need",
                dev.name
            );
            // the second provider is the one the ledger refused, with the code of a short pool
            let codes: Vec<i32> = run
                .report
                .refused()
                .iter()
                .map(|r| crate::package::lifecycle::code_of(&r.reason))
                .collect();
            assert!(codes.contains(&E_PLAN_FIT), "{}: {codes:?}", dev.name);
        }
        let _ = clean_state();
    }
}
