use super::*;

#[test]
fn cf_profile_core_defaults_to_main_and_refuses_unknown_and_missing_peer() {
    assert_eq!(CfCore::parse(None).unwrap(), CfCore::Main);
    assert_eq!(CfCore::parse(Some("main")).unwrap(), CfCore::Main);
    assert_eq!(CfCore::parse(Some("peer")).unwrap(), CfCore::Peer);
    assert!(CfCore::parse(Some("sharc")).is_err());
    require_peer(true).unwrap();
    let e = require_peer(false).unwrap_err();
    assert!(e.to_string().contains("no peer CPU"), "{e}");
}
