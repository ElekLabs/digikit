//! A new resource is one declaration in its service and one line for each device: everything else follows from the two.

use crate::resource::{DeviceLimits, constants};
use crate::service_pools::lower;
use dkheader::{limit_src, name_hash};

const SERVICE: &str = "[module]\nid = \"test/lab\"\nrole = \"service\"\nservice = \"lab\"\n[targets]\n\"dt2-1.17\" = \"experimental\"\n";
const NEW: &str = "[[service.resource]]\nname = \"widgets\"\ntitle = \"widgets\"\nunit = \"widgets\"\nlimit = \"device:lab.widgets\"\nlimit_kind = \"budget\"\nlabel = \"WIDG\"\n";

#[test]
fn a_new_resource_is_one_declaration_and_a_device_line() {
    let file = crate::service_catalogue::parse("lab/dks/module.toml", SERVICE).unwrap();
    assert!(file.unwrap().decl.resource.is_empty());
    // the device line is what the check of the manifest asks for
    let decl = toml::from_str::<toml::Table>(&format!("{SERVICE}{NEW}")).unwrap()["service"]
        .clone()
        .try_into::<crate::service_decl::ServiceDecl>()
        .unwrap();
    let numbers = DeviceLimits::new("da", "a.toml", [("lab.widgets", 3)]);
    decl.validate("test/lab", &|name| match numbers.find(name) {
        Some(_) => vec![],
        None => vec!["devices/a.toml (da)".into()],
    })
    .unwrap();
    // the pool of the file packed for the device
    let pools = lower("lab", &decl, Some(&numbers)).unwrap();
    let pool = pools.resources[0];
    assert_eq!(
        (pool.name, pool.limit_src, pool.limit),
        (name_hash("widgets"), limit_src::NUMBER, 3)
    );
    assert_eq!(pools.labels[0].text, *b"WIDG");
    // the service's constants
    let text = constants::render("lab", &decl.resource, &[(1, numbers)]);
    assert!(
        text.contains("pub const MAX: usize = 3;") && text.contains("[(1, 3)]"),
        "{text}"
    );
}
