use super::*;

fn package(placed: Option<i64>) -> SizeReport {
    SizeReport {
        top: 3,
        package: Some(RuntimeReport {
            path: "package.dko.json".into(),
            placed,
            text: 300,
            data: 100,
            bss: 50,
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn the_placed_size_is_a_number_of_the_package_baseline_and_of_the_text_report() {
    let r = package(Some(36_000));
    assert_eq!(r.flat().get("package/placed"), Some(&36_000));
    assert_eq!(r.flat().get("package/bss"), Some(&50));
    assert!(render_text(&r).contains("placed 36,000"));
    assert_eq!(to_json(&r)["package_object"]["placed"], 36_000);
}

#[test]
fn a_package_whose_placed_size_failed_has_no_placed_number() {
    let r = package(None);
    assert!(!r.flat().contains_key("package/placed"));
    assert!(!render_text(&r).contains("placed "));
}
