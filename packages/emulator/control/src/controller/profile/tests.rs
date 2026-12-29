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

#[cfg(feature = "cf-profile")]
#[test]
fn cf_profile_sampling_takes_the_cores_default_and_checks_the_interval() {
    let fine = sampling(Sampling::main(), None, None).unwrap();
    assert_eq!(fine, Sampling::main());
    let asked = sampling(Sampling::peer(), Some(4096), Some(false)).unwrap();
    assert_eq!((asked.interval, asked.timing), (4096, false));
    for n in [0, u64::from(MAX_INTERVAL) + 1] {
        assert!(sampling(Sampling::main(), Some(n), None).is_err(), "{n}");
    }
}
