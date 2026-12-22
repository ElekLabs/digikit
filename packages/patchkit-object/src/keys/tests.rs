use super::*;

#[test]
fn an_unbuilt_object_resolves_through_dotdot() {
    let t = std::env::temp_dir().join(format!("pk-resolve-{}", std::process::id()));
    std::fs::create_dir_all(t.join("a")).unwrap();
    std::fs::create_dir_all(t.join("b")).unwrap();
    let canon = t.canonicalize().unwrap();
    let got = resolve(&t.join("a/../b/build/x.dko.json")).unwrap();
    assert_eq!(got, canon.join("b/build/x.dko.json"));
    std::fs::remove_dir_all(&t).unwrap();
}
