use super::*;

fn of(owner: &str, name: &str) -> String {
    let mut out = [0xff; 16];
    label(owner.as_bytes(), name.as_bytes(), &mut out);
    let end = out.iter().position(|&b| b == 0).unwrap();
    String::from_utf8(out[..end].to_vec()).unwrap()
}

#[test]
fn a_label_is_the_owner_and_the_name() {
    assert_eq!(of("Filter", "Base"), "Filter Base");
    assert_eq!(of("Delay", "Delay Time"), "Delay Time");
    assert_eq!(of("", "Note 1"), "Note 1");
}

#[test]
fn a_long_label_is_cut_and_keeps_its_nul() {
    assert_eq!(of("Filter", "Frequency"), "Filter Frequenc");
}
