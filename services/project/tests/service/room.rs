//! The room of a file: a project above the former limit of 16 KiB, a full one, and a file that the service wrote at that limit.
use crate::*;
use dkrt_sdk::proto::E_SET_FULL;
use dkrt_svc_project::dkp::AREA;

/// The limit until 2026-12-31: files up to this size are on users' cards.
const FORMER_LIMIT: usize = 16384;
const VALUE: [u8; 1000] = [6; 1000];

fn read(r: &Rig, key: &str) -> Vec<u8> {
    let mut out = [0u8; 1024];
    let n = r.p.scope_get(OWNER, key.as_bytes(), &mut out);
    assert!(n >= 0, "get {key}: {n}");
    out[..n as usize].to_vec()
}

#[test]
fn a_full_project_saves_loads_again_and_refuses_more_without_a_change() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 9);
    r.load(12);
    let mut n = 0;
    while r.put(format!("f{n:02}").as_bytes(), &VALUE) >= 0 {
        n += 1;
    }
    assert!(n * VALUE.len() > FORMER_LIMIT, "{n} values");
    // fill what is left, so that one byte more of a value does not fit
    let mut last = 0;
    while r.put(format!("s{last:03}").as_bytes(), &[3]) >= 0 {
        last += 1;
    }
    assert_eq!(r.put(b"s000", &[3; 24]), E_SET_FULL);
    assert_eq!(r.put(b"more", &VALUE), E_SET_FULL);
    assert_eq!(read(&r, "s000"), [3]);
    assert!(r.f().toasts.is_empty(), "the module is told, not the user");
    r.hook_save(12);
    r.settle();
    let file = r.f().store[&path(12, b"SONG")].clone();
    assert!(
        file.len() > AREA - 1024 && file.len() <= AREA,
        "{}",
        file.len()
    );

    r.restart();
    r.load(12);
    for at in 0..n {
        assert_eq!(read(&r, &format!("f{at:02}")), VALUE, "value {at}");
    }
    assert!(r.f().toasts.is_empty());
}

#[test]
fn a_file_at_the_former_limit_loads_as_it_is_and_takes_more() {
    // 16 settings of 1000 bytes, then one that ends the file at the former limit
    let keys: Vec<String> = (0..16).map(|n| format!("test/owner/f{n:02}")).collect();
    let mut data: Vec<(&[u8], &[u8])> = keys.iter().map(|k| (k.as_bytes(), &VALUE[..])).collect();
    let short = file_bytes(12, b"SONG", 9, 3, &data);
    let rest = vec![2u8; FORMER_LIMIT - short.len() - (1 + "test/owner/z".len() + 2)];
    data.push((b"test/owner/z", &rest));
    let old = file_bytes(12, b"SONG", 9, 3, &data);
    assert_eq!(old.len(), FORMER_LIMIT);

    let mut r = Rig::new();
    r.rec(12, b"SONG", 9);
    r.f().store.insert(path(12, b"SONG"), old.clone());
    r.load(12);
    assert_eq!(read(&r, "z"), rest);
    assert_eq!(
        r.f().store[&path(12, b"SONG")],
        old,
        "a load writes nothing"
    );
    assert!(r.put(b"more", &VALUE) >= 0, "refused at the former limit");
}
