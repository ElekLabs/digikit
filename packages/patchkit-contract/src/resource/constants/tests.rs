use super::*;
use crate::service_decl::ServiceDecl;

#[test]
fn a_device_number_gives_the_largest_and_each_devices_own() {
    let decl: ServiceDecl = toml::from_str(
        "[[resource]]\nname = \"widgets\"\nlimit = \"device:lab.widgets\"\nlimit_kind = \"budget\"\n[[resource]]\nname = \"rows\"\nlimit = \"device:fx_param_rows\"\nlimit_kind = \"budget\"\n",
    )
    .unwrap();
    let devices = [
        (1, DeviceLimits::new("a", "a.toml", [("lab.widgets", 2)])),
        (2, DeviceLimits::new("b", "b.toml", [("lab.widgets", 5)])),
    ];
    let text = render("lab", &decl.resource, &devices);
    assert!(text.contains("pub const MAX: usize = 5;"), "{text}");
    assert!(text.contains("[(1, 2), (2, 5)]"), "{text}");
    // a table that no device number sizes has the handle only
    assert_eq!(text.matches("pub const POOL").count(), 2);
    assert_eq!(text.matches("pub const MAX").count(), 1);
}
