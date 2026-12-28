use super::*;

#[test]
fn a_missing_number_names_the_file_and_the_device() {
    let l = DeviceLimits::new("dx", "x.toml", [("rows", 3)]);
    assert_eq!(l.get("rows").unwrap(), 3);
    let e = l.get("lab.widgets").unwrap_err().0;
    assert!(
        e.contains("devices/x.toml") && e.contains("dx") && e.contains("lab.widgets"),
        "{e}"
    );
}
