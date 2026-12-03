use super::*;

#[test]
fn first_coupled_base_accepts_only_matching_readable_explicit_stock() {
    let dir = std::env::temp_dir().join(format!("digi-first-coupled-base-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("stock.syx");
    let bytes = b"owned stock fixture bytes";
    std::fs::write(&path, bytes).unwrap();
    let mut audio = AudioOptions {
        automatic: true,
        expected_syx: Some(path.clone()),
        ..Default::default()
    };
    let sha = firmware::sha256_hex(bytes);
    assert_eq!(
        first_coupled_stock_base(Some(&audio), &sha).unwrap(),
        Some(bytes.to_vec())
    );
    assert!(
        first_coupled_stock_base(Some(&audio), "wrong base")
            .unwrap_err()
            .contains("does not match")
    );
    std::fs::remove_file(&path).unwrap();
    assert!(
        first_coupled_stock_base(Some(&audio), &sha)
            .unwrap_err()
            .contains("cannot read")
    );
    audio.expected_syx = None;
    assert!(
        first_coupled_stock_base(Some(&audio), &sha)
            .unwrap_err()
            .contains("explicit stock profile")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn first_coupled_base_leaves_nonautomatic_and_absent_audio_unchanged() {
    assert_eq!(first_coupled_stock_base(None, "base").unwrap(), None);
    let audio = AudioOptions {
        automatic: false,
        expected_syx: Some("not-read.syx".into()),
        ..Default::default()
    };
    assert_eq!(
        first_coupled_stock_base(Some(&audio), "base").unwrap(),
        None
    );
}

#[cfg(feature = "sharc")]
fn options(name: &str) -> AudioOptions {
    AudioOptions {
        image: name.into(),
        ..AudioOptions::default()
    }
}

#[cfg(feature = "sharc")]
fn controller(config: Config) -> Controller {
    Controller::new(std::sync::mpsc::channel().1, config)
}

#[cfg(feature = "sharc")]
#[test]
fn the_audio_resolver_replaces_the_launch_audio_and_its_absence_keeps_it() {
    let sha = "ab".repeat(32);
    let resolver: AudioResolver = std::sync::Arc::new(|_| Ok(options("resolved")));
    let mut config = Config::new(Some(options("default")));
    config.audio_resolver = Some(resolver);
    let image = controller(config).audio_for_base(&sha).map(|a| a.image);
    assert_eq!(image, Some("resolved".into()));
    let plain = controller(Config::new(Some(options("default"))));
    assert_eq!(
        plain.audio_for_base(&sha).map(|a| a.image),
        Some("default".into())
    );
    let failing: AudioResolver = std::sync::Arc::new(|_| Err("no".into()));
    let mut config = Config::new(Some(options("default")));
    config.audio_resolver = Some(failing);
    assert!(controller(config).audio_for_base(&sha).is_none());
}
