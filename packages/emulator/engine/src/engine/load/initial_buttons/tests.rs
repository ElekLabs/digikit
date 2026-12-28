use super::*;

#[test]
fn initial_button_params_are_bounded_and_typed() {
    assert_eq!(parse_initial_buttons(None).unwrap(), None);
    assert_eq!(
        parse_initial_buttons(Some(&json!([]))).unwrap(),
        Some(vec![])
    );
    let input = json!([{"code":21,"down":true},{"code":21,"down":false}]);
    assert_eq!(
        parse_initial_buttons(Some(&input)).unwrap(),
        Some(vec![(21, true), (21, false)])
    );
    for input in [
        json!({}),
        json!([{"code":256,"down":true}]),
        json!([{"code":21,"down":1}]),
        json!([{"code":21}]),
    ] {
        assert!(parse_initial_buttons(Some(&input)).is_err());
    }
    let max = json!(
        (0..32)
            .map(|i| json!({"code":21,"down":i%2==0}))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        parse_initial_buttons(Some(&max)).unwrap().unwrap().len(),
        32
    );
    let too_many = json!(
        (0..33)
            .map(|i| json!({"code":21,"down":i%2==0}))
            .collect::<Vec<_>>()
    );
    assert!(parse_initial_buttons(Some(&too_many)).is_err());
}

#[test]
fn initial_button_transitions_follow_real_panel_profiles_and_start_released() {
    let registry = plusdrive_format::device_profile::Registry::load().unwrap();
    for short in ["dt2", "dn2"] {
        let panel = registry
            .devices()
            .iter()
            .find(|d| d.short == short)
            .unwrap()
            .panel
            .as_ref()
            .unwrap();
        assert!(validate_initial_buttons(panel, &[(21, true), (21, false)]).is_ok());
        assert!(validate_initial_buttons(panel, &[(19, true)]).is_ok());
        assert!(validate_initial_buttons(panel, &[(19, true), (19, false)]).is_ok());
        for input in [
            &[(19, false)][..],
            &[(21, true), (21, true)][..],
            &[(0, true)][..],
            &[(255, true)][..],
        ] {
            assert!(validate_initial_buttons(panel, input).is_err());
        }
    }
}

#[test]
fn a_boot_with_other_initial_buttons_has_another_cache_name_and_one_without_keeps_the_plain_one() {
    let held = initial_buttons_key(&[(19, true)]);
    let tapped = initial_buttons_key(&[(19, true), (19, false)]);
    assert_eq!(initial_buttons_key(&[]), "");
    assert!(held.starts_with("-b") && held != tapped, "{held} {tapped}");
}
