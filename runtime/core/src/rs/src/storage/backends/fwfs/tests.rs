use super::*;

#[test]
fn fs_key_is_rooted_and_terminated() {
    let mut z = [0xffu8; 258];
    fs_key(b"KICKS/K1", &mut z).unwrap();
    assert_eq!(&z[..10], b"/KICKS/K1\0");
    assert_eq!(fs_key(b"", &mut z), Err(E_SEL_PATH));
    assert_eq!(fs_key(b"a\0", &mut z), Err(E_SEL_PATH));
    assert!(fs_key(&[b'a'; 255], &mut z).is_ok());
    assert_eq!(fs_key(&[b'a'; 256], &mut z), Err(E_TOO_BIG));
}

#[test]
fn an_ended_dt2_listing_gives_end_without_the_firmware() {
    let mut l = Dt2List {
        tag: TAG_FS,
        ended: true,
        dir_state: [0; 4],
        out: [0; 0x114],
        path: [0; 258],
    };
    let mut e = DirEntry::empty();
    let r = unsafe { list_next(&mut l as *mut Dt2List as *mut u8, &mut e) };
    assert!(matches!(r, Ok(ListStep::End)));
}

#[test]
fn fs_hash_is_the_odd_hash_first() {
    let h = fs_hash(&[1, 0x0102_0304, 9, 0]);
    assert_eq!(&h[..4], &[1, 2, 3, 4]);
    assert!(h[4..].iter().all(|b| *b == 0));
}
