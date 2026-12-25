//! The contract of relayed hooks of two services at one site over the real wiring: the boot installs the hooks the service files declare, the relay pool holds the site's rows in
//! the callback order the files declare (not the order they load in), and a reload of one puts it back where it was. The list itself and the frame the stub builds are tested
//! beside the code (`install/relay_tests.rs`, `relay/`, `site_frame`); here the order goes from the service file through the loader and the manager to the site.
use super::*;
use crate::package::loader::relay::RelayPool;
use dkheader::{name_hash, Pair, Table};

/// The relay block and the shared stub, at addresses of the fake platform.
const POOL: u32 = 0x4400_0000;
const SHARED: u32 = 0x4400_8000;
const SECOND_SVC: &str = "svc-two";
const SECOND_PATH: &[u8] = b"services/svc-two.dks";

/// A service file `name` that hooks `hook.a` (entry 4) with the callback order `order`.
fn service(name: &str, order: u32) -> Vec<u8> {
    let provides = [Pair {
        a: name_hash(name),
        b: 0x000802,
    }];
    let hooks = [Pair {
        a: name_hash("hook.a"),
        b: 4,
    }];
    let table = Table {
        provides: &provides,
        hooks: &hooks,
        callback_order: Some(Pair {
            a: name_hash(name),
            b: order,
        }),
        ..Default::default()
    };
    let mut file = service_file(&table, 0);
    let at = dkheader::H_NAME as usize;
    file[at..at + name.len()].copy_from_slice(name.as_bytes());
    file[at + name.len()] = 0;
    seal(&mut file);
    file
}

fn consumer_of_both() -> Vec<u8> {
    let mut needs = [SVC, SECOND_SVC].map(|name| dkheader::Need {
        service: name_hash(name),
        min_version: 0x000802,
        hard: true,
    });
    needs.sort_by_key(|n| n.service);
    let table = Table {
        needs: &needs,
        ..Default::default()
    };
    let mut file = module_file();
    file.truncate(file.len() - 8);
    let mut bytes = vec![0u8; dkheader::table_size(&table)];
    dkheader::write_table(&table, &mut bytes).unwrap();
    file.extend_from_slice(&bytes);
    put(&mut file, dkheader::H_REG_SIZE, bytes.len() as u32);
    seal(&mut file);
    file
}

/// What the `init` of both services declares: their hook at entry 4.
static HOOK: std::sync::OnceLock<[(u16, u32, u32); 1]> = std::sync::OnceLock::new();

unsafe fn word(l: &Fake, at: u32) -> u32 {
    let mut b = [0u8; 4];
    l.p.read_code(at, &mut b);
    u32::from_be_bytes(b)
}

/// The hook entries of the site's rows, in the order the relay calls them: the list behind the `head` word of the first pool entry.
unsafe fn called(l: &Fake) -> Vec<u32> {
    let mut rows = Vec::new();
    let mut cell = word(l, POOL + 32);
    while cell != 0 {
        rows.push(word(l, cell + 4));
        cell = word(l, cell);
    }
    rows
}

/// The provider record of the service `name` and the address of its hook.
unsafe fn hook_of(l: &Fake, name: &str) -> (usize, u32) {
    let j = (0..PROVIDER_MAX)
        .find(|&j| l.provs[j].provides.map(|p| p.0) == Some(name_hash(name)))
        .expect("the service is loaded");
    let rec = PROVIDER_BASE + j;
    (rec, records::module(rec).base + 4)
}

#[test]
fn two_services_at_a_relay_site_are_called_in_their_callback_order_also_after_a_reload() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        // the file that the boot finds first (by its path) has the later place
        let mut l = Box::new(staged_boot(service(SVC, 20), consumer_of_both()));
        l.m.files
            .insert(SECOND_PATH.to_vec(), service(SECOND_SVC, 10));
        l.m.init = Init::Declare(
            HOOK.get_or_init(|| [(dkrt_abi::service::Declare::HOOK, name_hash("hook.a"), 4)]),
        );
        l.installer
            .locate(RelayPool::test_at(POOL, 1, SHARED).unwrap());
        put_port(
            &mut l,
            &[(
                (
                    "hook.a",
                    SITE,
                    STOCK.len() as u16,
                    dkheader::SITE_TAIL,
                    check8(&STOCK),
                ),
                dkheader::FLAG_RELAY | dkheader::RelayPolicy::Chain.flags(),
            )],
        );
        l.find_providers(1);
        // the store holds no port file here: the planner's note that the site is a chain site
        l.found.share_site(name_hash("hook.a"), 2);
        let mut rt = boot_selection(&mut l, &[PATH]);
        assert_eq!(
            records::module(0).used,
            1,
            "the module that needs both services loads"
        );
        let (first, second) = (hook_of(&l, SECOND_SVC), hook_of(&l, SVC));
        assert!(
            first.0 > second.0,
            "the service that is called first was loaded second"
        );
        assert_eq!(called(&l), [first.1, second.1]);

        assert_eq!(
            rt.reload_closure(first.0, b"services/svc-two.dks\0".as_ptr()),
            OK
        );
        let (first, second) = (hook_of(&l, SECOND_SVC), hook_of(&l, SVC));
        assert_eq!(called(&l), [first.1, second.1], "back in its place");
    }
}
