//! Two daemons loading one firmware and card at once boot it once: the second waits for the first's published entry and restores
//! it (`boot_wait` in its load report). Needs the sharc feature (local only), the stock DN2 1.12 image (`DN2_SYX`, else
//! `firmware/`) and its ready inputs (`DIGI_COUPLED_FIXTURES`, the directory `mise run emu:ready -- dn2` fills); without them the
//! test returns. The lock rule itself is unit-tested in `snapshot_store/boot_lock/tests.rs`; this shows it holds across daemons.

#![cfg(feature = "sharc")]

use std::path::PathBuf;

use digi_control::{Config, spawn};
use digi_coupled::AudioOptions;
use serde_json::json;

fn dn2_syx() -> Option<PathBuf> {
    std::env::var_os("DN2_SYX").map(PathBuf::from).or_else(|| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .map(|dir| dir.join("firmware").join("Digitone_II_OS1.12.syx"))
            .find(|path| path.exists())
    })
}

#[test]
fn two_daemons_on_one_card_boot_once_and_the_second_restores() {
    let (Some(syx), Some(fixtures)) = (
        dn2_syx(),
        std::env::var_os("DIGI_COUPLED_FIXTURES").map(PathBuf::from),
    ) else {
        return;
    };
    if !fixtures.join("cold-idle.dsp").is_file() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("digi-boot-once-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: this test file holds one test; no other thread reads the environment yet.
    unsafe { std::env::set_var("DIGI_SNAPSHOT_DIR", dir.join("store")) };
    let daemons: Vec<_> = (0..2)
        .map(|i| {
            let mut config = Config::new(Some(AudioOptions {
                image: fixtures.join("digi-audio-dn2-image.bin"),
                state: fixtures.join("digi-audio-m5.snap.dsp"),
                snapshot: fixtures.join("digi-audio-m5.snap"),
                ..Default::default()
            }));
            config.run_dir = dir.join(format!("run{i}"));
            spawn(config)
        })
        .collect();
    let syx = syx.display().to_string();
    let loads: Vec<_> = daemons
        .iter()
        .map(|(handle, _)| {
            let (handle, syx) = (handle.clone(), syx.clone());
            std::thread::spawn(move || {
                handle.call(
                    "firmware.load",
                    json!({"syx": syx, "runtime": true, "replace": true}),
                )
            })
        })
        .collect();
    let reports: Vec<_> = loads
        .into_iter()
        .map(|l| l.join().unwrap().unwrap())
        .collect();
    for r in &reports {
        eprintln!(
            "boot_once report: start_used={} cache_hit={} boot_icount={} boot_wait={} resume={}",
            r["start_used"], r["cache_hit"], r["boot"]["icount"], r["boot_wait"], r["resume"]
        );
    }
    let waited = reports
        .iter()
        .filter(|r| r["boot_wait"]["restored"] == true)
        .count();
    let booted = reports
        .iter()
        .filter(|r| r["boot"]["icount"].as_u64() > Some(0))
        .count();
    assert_eq!((booted, waited), (1, 1), "{reports:#?}");
    for (handle, join) in daemons {
        drop(handle);
        join.join().unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
