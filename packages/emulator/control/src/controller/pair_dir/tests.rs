#[test]
fn two_boots_of_one_pair_publish_one_complete_pair() {
    let root = std::env::temp_dir().join(format!("digi-publish-pair-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let pair = root.join("stem");
    let staged: Vec<_> = ["one", "two"]
        .iter()
        .map(|content| {
            let tmp = root.join(super::pair_staging_name("stem"));
            std::fs::create_dir_all(&tmp).unwrap();
            std::fs::write(tmp.join("digi-audio-m5.snap.dsp"), content).unwrap();
            std::fs::write(tmp.join("digi-audio-m5.snap"), content).unwrap();
            tmp
        })
        .collect();
    assert_ne!(staged[0], staged[1]);
    let wins: Vec<bool> = std::thread::scope(|s| {
        let handles: Vec<_> = staged
            .iter()
            .map(|tmp| {
                let pair = &pair;
                s.spawn(move || super::publish_pair(tmp, pair).unwrap())
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(wins.iter().filter(|w| **w).count(), 1, "first writer wins");
    let snap = std::fs::read(pair.join("digi-audio-m5.snap")).unwrap();
    assert_eq!(
        snap,
        std::fs::read(pair.join("digi-audio-m5.snap.dsp")).unwrap()
    );
    let names: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["stem"], "no staging dir is left");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_incomplete_pair_dir_is_replaced_by_a_published_one() {
    let root = std::env::temp_dir().join(format!("digi-publish-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let pair = root.join("stem");
    std::fs::create_dir_all(&pair).unwrap();
    std::fs::write(pair.join("digi-audio-m5.snap.dsp"), "old").unwrap();
    let tmp = root.join(super::pair_staging_name("stem"));
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("digi-audio-m5.snap.dsp"), "new").unwrap();
    std::fs::write(tmp.join("digi-audio-m5.snap"), "new").unwrap();
    assert!(super::publish_pair(&tmp, &pair).unwrap());
    assert_eq!(
        std::fs::read(pair.join("digi-audio-m5.snap")).unwrap(),
        b"new"
    );
    assert!(!tmp.exists());
    let _ = std::fs::remove_dir_all(&root);
}
