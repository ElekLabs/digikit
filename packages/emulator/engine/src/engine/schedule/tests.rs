use super::*;

#[test]
fn auto_no_presses_the_devices_own_no_key_and_fails_without_one() {
    let registry = plusdrive_format::device_profile::Registry::load().unwrap();
    let no_of = |short: &str| {
        let device = registry
            .devices()
            .iter()
            .find(|d| d.short == short)
            .unwrap();
        device.panel.as_ref().unwrap().no_button()
    };
    // DT2 and DN2 keep NO at code 12; the Syntakt's is 28 and its code 12 is TRIG 12.
    assert_eq!(no_of("dt2"), Ok(12));
    assert_eq!(no_of("dn2"), Ok(12));
    assert_eq!(no_of("st"), Ok(28));
    let [(down_at, down), (up_at, up)] = auto_no_inputs(no_of("st"), 100).unwrap();
    assert_eq!((down_at, up_at), (None, Some(100 + NO_HOLD)));
    assert!(matches!(
        down,
        Action::Button {
            code: 28,
            down: true
        }
    ));
    assert!(matches!(
        up,
        Action::Button {
            code: 28,
            down: false
        }
    ));
    let missing = plusdrive_format::device_profile::PanelProfile {
        linear_channels: 6,
        encoders: 9,
        exceptions: Default::default(),
        no_code: None,
    };
    assert!(auto_no_inputs(missing.no_button(), 0).is_err());
}
