#[cfg_attr(not(feature = "sharc"), allow(unused_imports))]
use super::*;
#[cfg(feature = "sharc")]
use crate::overlay::overlay_path;

/// The snapshot format the key tests hash (the key follows whatever the host passes).
#[cfg(feature = "sharc")]
const FORMAT: u32 = 2;

#[cfg(feature = "sharc")]
#[test]
fn a_regenerated_core_misses_the_ready_pair() {
    let dir = std::env::temp_dir().join(format!("digi-core-pair-key-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (image, cold) = (dir.join("image"), dir.join("cold"));
    std::fs::write(&image, b"image").unwrap();
    std::fs::write(&cold, b"cold").unwrap();
    let main = "ab".repeat(32);
    let key = |core: &str| {
        let extra = format!("core:{core}");
        super::patched_pair_key(
            &main,
            &image,
            &cold,
            None,
            extra.as_bytes(),
            false,
            &[],
            FORMAT,
        )
        .unwrap()
    };
    let id = |a: &str, b: &str, c: &str, d: u32| format!("{a}:{b}:{c}:{d}");
    let base = key(&id("dn2-1.12", "img", "src", 3));
    assert_eq!(base, key(&id("dn2-1.12", "img", "src", 3)), "stable");
    for other in [
        id("dn2-1.11", "img", "src", 3),
        id("dn2-1.12", "img2", "src", 3),
        id("dn2-1.12", "img", "src2", 3),
        id("dn2-1.12", "img", "src", 4),
        "none".to_string(),
    ] {
        assert_ne!(base, key(&other), "{other}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "sharc")]
#[test]
fn the_ready_pair_key_follows_the_saved_overlay() {
    let dir = std::env::temp_dir().join(format!("digi-card-pair-key-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (image, cold, card) = (dir.join("image"), dir.join("cold"), dir.join("card"));
    std::fs::write(&image, b"image").unwrap();
    std::fs::write(&cold, b"cold").unwrap();
    std::fs::write(&card, vec![0u8; 512]).unwrap();
    let _ = std::fs::remove_file(overlay_path(&card));
    let main = "ab".repeat(32);
    let key = || {
        super::patched_pair_key(&main, &image, &cold, Some(&card), b"", false, &[], FORMAT).unwrap()
    };
    let none = key();
    assert_eq!(none, key(), "stable");
    std::fs::write(overlay_path(&card), b"overlay one").unwrap();
    let one = key();
    assert_ne!(none, one, "overlay created");
    assert_eq!(one, key(), "same content");
    std::fs::write(overlay_path(&card), b"overlay two").unwrap();
    assert_ne!(one, key(), "overlay content changed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "sharc")]
#[test]
fn the_ready_pair_key_follows_main_dsp_inputs_and_card() {
    let dir = std::env::temp_dir().join(format!("digi-pair-key-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (image, idle, card) = (dir.join("image"), dir.join("idle"), dir.join("card"));
    std::fs::write(&image, b"image one").unwrap();
    std::fs::write(&idle, b"idle one").unwrap();
    std::fs::write(&card, vec![0u8; 512]).unwrap();
    let main = "ab".repeat(32);
    let key = |main: &str, card: Option<&std::path::Path>| {
        patched_pair_key(main, &image, &idle, card, b"", false, &[], FORMAT).unwrap()
    };
    let base = key(&main, None);
    assert_eq!(base, key(&main, None), "stable");
    let delivered = patched_pair_key(&main, &image, &idle, None, b"", true, &[], FORMAT).unwrap();
    assert_ne!(
        base, delivered,
        "guest exception delivery changes the production cold pair identity"
    );
    assert_eq!(
        delivered,
        patched_pair_key(&main, &image, &idle, None, b"", true, &[], FORMAT).unwrap()
    );
    let input_key = |buttons: &[(u8, bool)]| {
        patched_pair_key(&main, &image, &idle, None, b"", false, buttons, FORMAT).unwrap()
    };
    let pressed = input_key(&[(21, true)]);
    assert_ne!(base, pressed, "queued panel input changes the cold pair");
    assert_eq!(
        pressed,
        input_key(&[(21, true)]),
        "same ordered input is stable"
    );
    assert_ne!(
        pressed,
        input_key(&[(21, true), (21, false)]),
        "release changes the cold state"
    );
    assert_ne!(
        input_key(&[(19, true), (21, true)]),
        input_key(&[(21, true), (19, true)]),
        "packet order matters"
    );
    assert!(base.starts_with("abababababababab-"));
    assert_ne!(base, key(&"cd".repeat(32), None), "another MAIN");
    assert_ne!(base, key(&main, Some(&card)), "a card");
    assert_ne!(
        base,
        patched_pair_key(
            &main,
            &image,
            &idle,
            None,
            b"keep-ram:x",
            false,
            &[],
            FORMAT
        )
        .unwrap(),
        "another cold boot input"
    );
    std::fs::write(&idle, b"idle two").unwrap();
    assert_ne!(base, key(&main, None), "another DSP cold state");
    std::fs::write(&idle, b"idle one").unwrap();
    std::fs::write(&image, b"image two").unwrap();
    assert_ne!(base, key(&main, None), "another DSP image");
    let raw = dir.join("cold.state");
    std::fs::write(&raw, b"raw reset one").unwrap();
    let changed = patched_pair_key(
        &main,
        &image,
        &raw,
        None,
        b"dsp-raw-init-v1:",
        false,
        &[],
        FORMAT,
    )
    .unwrap();
    std::fs::write(&raw, b"raw reset two").unwrap();
    assert_ne!(
        changed,
        patched_pair_key(
            &main,
            &image,
            &raw,
            None,
            b"dsp-raw-init-v1:",
            false,
            &[],
            FORMAT
        )
        .unwrap(),
        "changed DSP follows raw reset bytes"
    );
    std::fs::remove_file(&idle).unwrap();
    assert!(
        patched_pair_key(
            &main,
            &image,
            &raw,
            None,
            b"dsp-raw-init-v1:",
            false,
            &[],
            FORMAT
        )
        .is_ok(),
        "changed DSP does not use initialized idle state"
    );
    std::fs::write(&idle, b"idle one").unwrap();
    std::fs::remove_file(&raw).unwrap();
    assert!(
        key(&main, None).starts_with("abababababababab-"),
        "unchanged DSP does not require raw reset state"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
