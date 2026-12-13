use super::*;
use crate::fake_platform::FakePlatform;

const IN_STORE: Facts = Facts { in_store: true, sample_path_max: 150 };
const ON_FS: Facts = Facts { in_store: false, sample_path_max: 255 };

#[test]
fn store_key_prefixes_samples() {
    let mut z = [0xffu8; PATH_BYTES];
    let n = store_key(ROOT_SAMPLES, b"KICKS/K1", &mut z).unwrap();
    assert_eq!(&z[..n], b"samples/KICKS/K1");
    assert_eq!(z[n], 0);
    let n = store_key(ROOT_SAMPLES, b"", &mut z).unwrap();
    assert_eq!(&z[..n], b"samples");
    let n = store_key(ROOT_STORE, b"modules/a.dkm", &mut z).unwrap();
    assert_eq!(&z[..n], b"modules/a.dkm");
}

#[test]
fn store_key_limits_and_nul() {
    let mut z = [0u8; PATH_BYTES];
    assert_eq!(store_key(ROOT_SAMPLES, &[b'a'; 151], &mut z), Ok(159));
    assert_eq!(store_key(ROOT_SAMPLES, &[b'a'; 152], &mut z), Err(E_TOO_BIG));
    assert_eq!(store_key(ROOT_STORE, &[b'a'; 159], &mut z), Ok(159));
    assert_eq!(store_key(ROOT_STORE, &[b'a'; 160], &mut z), Err(E_TOO_BIG));
    assert_eq!(store_key(ROOT_STORE, b"a\0b", &mut z), Err(E_SEL_PATH));
}

#[test]
fn routes_follow_the_profile_facts() {
    assert_eq!(route(ROOT_STORE, &IN_STORE), Ok(Backend::Store));
    assert_eq!(route(ROOT_STORE, &ON_FS), Ok(Backend::Store));
    assert_eq!(route(ROOT_SAMPLES, &IN_STORE), Ok(Backend::Store));
    assert_eq!(route(ROOT_SAMPLES, &ON_FS), Ok(Backend::Fs));
    assert_eq!(route(99, &ON_FS), Err(E_FORMAT));
}

#[test]
fn path_limits_per_root() {
    assert_eq!(limit(ROOT_STORE, &IN_STORE), 159);
    assert_eq!(limit(ROOT_SAMPLES, &IN_STORE), 150);
    assert_eq!(limit(99, &IN_STORE), 0);
    assert_eq!(prepare(ROOT_SAMPLES, &IN_STORE, &[b'a'; 150]), Ok(Backend::Store));
    assert_eq!(prepare(ROOT_SAMPLES, &IN_STORE, &[b'a'; 151]), Err(E_TOO_BIG));
    assert_eq!(prepare(ROOT_STORE, &IN_STORE, &[b'a'; 160]), Err(E_TOO_BIG));
}

/// The route table (`dkrt_test_support::routes`) is the one answer to "who serves this root on this device".
#[test]
fn the_routes_agree_with_the_route_table() {
    use dkrt_test_support::routes::{Backend as B, Op as TableOp, ROUTES};
    let mut rows = 0;
    for r in ROUTES.iter() {
        rows += 1;
        let f = FakePlatform::new(r.profile);
        f.staged.set(r.staged);
        let (backend, key) = if r.op == TableOp::Read {
            let facts = Facts { in_store: r.profile.samples_in_store, sample_path_max: r.profile.sample_path_max };
            match route(r.root, &facts) {
                Ok(Backend::Store) => {
                    let mut z = [0u8; PATH_BYTES];
                    let n = store_key(r.root, r.path.as_bytes(), &mut z).unwrap();
                    (B::Store, std::string::String::from_utf8(z[..n].to_vec()).unwrap())
                }
                Ok(Backend::Fs) => (B::Fs, std::format!("/{}", r.path)),
                Ok(Backend::PlusDrive) => unreachable!("a read is never +Drive"),
                Err(_) => (B::Refused, std::string::String::new()),
            }
        } else {
            match root_route(&f, r.root) {
                Ok((prefix, false)) => (B::Store, std::format!("{}{}", std::string::String::from_utf8_lossy(prefix), r.path)),
                Ok((_, true)) => (B::PlusDrive, r.path.into()),
                Err(_) => (B::Refused, std::string::String::new()),
            }
        };
        assert_eq!((backend, key.as_str()), (r.backend, r.key), "{r:?}");
    }
    assert!(rows >= 20);
}
