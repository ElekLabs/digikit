use super::*;

#[cfg(feature = "sharc")]
#[test]
fn a_running_peer_cpu_boots_cold_and_the_responder_keeps_the_cache() {
    assert!(
        !boot_cache_applies(true, true),
        "peer CPU with the DSP choice on"
    );
    assert!(boot_cache_applies(false, true), "responder");
    assert!(boot_cache_applies(true, false), "no peer CPU");
    assert!(boot_cache_applies(false, false));
}

#[cfg(feature = "sharc")]
#[test]
fn a_running_job_is_published_as_working() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    controller.publish_working();
    assert!(!controller.working.load(Ordering::Relaxed));
    let (reply, _result) = mpsc::channel();
    controller.job = Some(Job {
        kind: JobKind::Steps { end: 1 },
        flash_boot: None,
        reply,
        started: Instant::now(),
        wall_limit: None,
        partial: json!({}),
        label: "step",
    });
    controller.publish_working();
    assert!(controller.working.load(Ordering::Relaxed));
    controller.job = None;
    controller.publish_working();
    assert!(!controller.working.load(Ordering::Relaxed));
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

#[test]
fn cold_fire_publishes_a_guest_flash_receipt_only_after_a_successful_boot() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    let (reply, _result) = mpsc::channel();
    let flashed = b"flashed image";
    for (image, result, publishes) in [
        (
            flashed.as_slice(),
            Err(RpcError::new(code::GUEST_FAULT, "boot failed")),
            false,
        ),
        (b"replacement image", Ok(json!({"booted": true})), false),
        (flashed, Ok(json!({"booted": true})), true),
    ] {
        controller.loaded = Some(Loaded::stock(image.to_vec(), None));
        controller
            .start_job(
                JobKind::Boot {
                    cache: None,
                    limit: BOOT_LIMIT,
                },
                &reply,
                None,
                json!({}),
                "firmware.load",
            )
            .unwrap();
        controller.job.as_mut().unwrap().flash_boot = Some(FlashBoot {
            from_epoch: 7,
            container_sha256: "a".repeat(64),
            syx_sha256: firmware::sha256_hex(flashed),
        });
        assert!(controller.flash_boot.is_none());
        controller.finish_job(result);
        assert_eq!(controller.flash_boot.is_some(), publishes);
    }
}

#[test]
fn usb_midi_with_an_epoch_requires_the_same_idle_runtime() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    controller.epoch = 4;
    let current = json!({"epoch": 4, "bytes": "f0f7"});
    let stale = json!({"epoch": 3, "bytes": "f0f7"});
    let unscoped = json!({"bytes": "f0f7"});
    let (reply, _result) = mpsc::channel();
    controller
        .start_job(JobKind::Steps { end: 1 }, &reply, None, json!({}), "step")
        .unwrap();

    for (method, params, expected) in [
        ("midi.usb.in", &stale, code::STALE_SESSION),
        ("midi.usb.in", &current, code::BUSY),
        ("midi.usb.in", &unscoped, code::NO_FIRMWARE),
        ("midi.in", &stale, code::NO_FIRMWARE),
    ] {
        let error = controller.rpc_midi_in(method, &Params(params)).unwrap_err();
        assert_eq!(error.code, expected);
    }
    controller.job = None;
    let error = controller
        .rpc_midi_in("midi.usb.in", &Params(&current))
        .unwrap_err();
    assert_eq!(error.code, code::NO_FIRMWARE);
}

#[test]
fn job_cancel_ends_a_stepping_job_with_cancelled() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    let (reply, result) = mpsc::channel();
    controller
        .start_job(JobKind::Steps { end: 100 }, &reply, None, json!({}), "step")
        .unwrap();
    assert_eq!(controller.cancel_job(), Some("step"));
    assert!(controller.job.is_none());
    let error = result.try_recv().unwrap().unwrap_err();
    assert_eq!(error.code, code::CANCELLED);
}

#[test]
#[ignore = "requires DT2 1.17 and DN2 1.12 firmware"]
fn cf_reset_restores_card_and_kept_ram_before_boot_without_using_the_main_cache() {
    // These controller transitions do not execute guest instructions.
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    let (reply, result) = mpsc::channel();
    controller
        .start_job(JobKind::Steps { end: 100 }, &reply, None, json!({}), "step")
        .unwrap();
    controller.reset_pending = true;
    controller.handle_reset();
    assert_eq!(
        result.try_recv().unwrap().unwrap()["runtime_replaced"],
        true
    );
    assert!(controller.job.is_none() && controller.reset_pending);
    controller
        .start_job(
            JobKind::Boot {
                cache: None,
                limit: BOOT_LIMIT,
            },
            &reply,
            None,
            json!({}),
            "firmware.load",
        )
        .unwrap();
    controller.boot_resets = 8;
    controller.mode = Mode::Free;
    controller.handle_reset();
    assert_eq!(controller.boot_resets, 9);
    assert!(
        controller.mode == Mode::Paused && controller.job.is_none() && !controller.reset_pending
    );
    assert_eq!(
        result.try_recv().unwrap().unwrap_err().code,
        code::GUEST_FAULT
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap();
    for (env, file) in [
        ("DT2_SYX", "Digitakt_II_OS1.17.syx"),
        ("DN2_SYX", "Digitone_II_OS1.12.syx"),
    ] {
        let path = std::env::var_os(env)
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("firmware").join(file));
        assert!(
            path.is_file(),
            "required firmware missing: {}",
            path.display()
        );
        let bytes = std::fs::read(path).unwrap();
        let new = Analysis::of(&bytes).unwrap();
        let base_sha = firmware::sha256_hex(&bytes);
        let registry = plusdrive_format::device_profile::Registry::load().unwrap();
        let (device, _) = registry.identify(&base_sha).unwrap();
        let (base, size) = device.keep_ram.unwrap();
        let ram: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
        let mut sector = emmc_card::CardOverlaySector {
            sector: 17,
            written: [0; 64],
            data: [0; 512],
        };
        sector.written[0] = 3;
        sector.data[0] = 0xa5; // Includes an explicitly written zero at byte 1.
        let overlay = vec![sector];
        let dir = std::env::temp_dir().join(format!("digi-cf-reset-{}-{env}", std::process::id()));
        let mut config = Config::new(None);
        config.run_dir = dir.clone();
        let (_tx, rx) = mpsc::channel();
        let mut controller = Controller::new(rx, config);
        let cache = dir
            .join("patched")
            .join(format!("{}.snap", new.main_sha256().unwrap()));
        std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
        std::fs::write(&cache, b"initial cache must remain untouched").unwrap();
        controller.reset_overlay = Some(overlay.clone());
        controller.reset_ram = Some(ram.clone());
        let (reply, result) = mpsc::channel();
        let mut report = json!({});
        controller.reset_ram = Some(vec![0; 3]);
        assert!(
            controller
                .load_patched(
                    bytes.clone(),
                    None,
                    new.clone(),
                    base_sha.clone(),
                    Some(bytes.clone()),
                    &mut report,
                    "cold",
                    None,
                    &reply
                )
                .is_err()
        );
        assert_eq!(
            controller.reset_overlay.as_ref(),
            Some(&overlay),
            "failed construction keeps captured card state"
        );
        assert_eq!(
            controller.reset_ram.as_deref(),
            Some(&[0; 3][..]),
            "failed construction keeps captured RAM"
        );
        controller.reset_ram = Some(ram.clone());
        assert!(
            controller
                .load_patched(
                    bytes.clone(),
                    None,
                    new.clone(),
                    base_sha.clone(),
                    Some(bytes.clone()),
                    &mut report,
                    "auto",
                    None,
                    &reply
                )
                .unwrap()
        );
        let runtime = controller.runtime.as_mut().unwrap();
        assert_eq!(
            runtime.elapsed_instructions(),
            0,
            "retained state precedes boot"
        );
        assert_eq!(runtime.peek_ram(base, size), ram);
        assert_eq!(
            runtime.card_overlay(),
            overlay,
            "blank-card writes survive reset"
        );
        assert!(
            report.get("cache_note").is_none(),
            "reset must not read the cache"
        );
        assert!(
            matches!(
                controller.job.as_ref().unwrap().kind,
                JobKind::Boot { cache: None, .. }
            ),
            "reset must not write the cache when ready"
        );
        assert!(controller.reset_overlay.is_none() && controller.reset_ram.is_none());
        assert_eq!(
            std::fs::read(&cache).unwrap(),
            b"initial cache must remain untouched"
        );
        controller.job = None;
        controller.mode = Mode::Paused;
        controller.soft_reset();
        assert!(
            controller.mode == Mode::Free,
            "guest reset resumes free running after the boot job"
        );
        let runtime = controller.runtime.as_mut().unwrap();
        assert_eq!(runtime.elapsed_instructions(), 0);
        assert_eq!(runtime.peek_ram(base, size), ram);
        assert_eq!(runtime.card_overlay(), overlay);
        assert!(matches!(
            controller.job.as_ref().unwrap().kind,
            JobKind::Boot { cache: None, .. }
        ));
        controller.boot_resets = 7;
        controller.reset_pending = true;
        controller.handle_reset();
        assert_eq!(
            controller.boot_resets, 8,
            "the eighth reset still starts a boot"
        );
        assert!(controller.job.is_some() && !controller.reset_pending);
        assert_eq!(
            controller.runtime.as_ref().unwrap().elapsed_instructions(),
            0
        );
        controller.job.as_mut().unwrap().reply = reply.clone();
        controller.loaded.as_mut().unwrap().card = Some(dir.join("missing-card.img"));
        controller.soft_reset();
        assert!(
            result.try_recv().unwrap().is_err(),
            "terminal reset failure replies to the original boot caller"
        );
        assert!(
            controller.reset_overlay.is_none() && controller.reset_ram.is_none(),
            "terminal reset state cannot leak into a new load"
        );
        controller.job = None;
        controller
            .load_patched(
                bytes,
                None,
                new,
                base_sha,
                None,
                &mut json!({}),
                "cold",
                None,
                &reply,
            )
            .unwrap();
        assert!(
            matches!(&controller.job.as_ref().unwrap().kind, JobKind::Boot { cache: Some(path), .. } if path == &cache),
            "ordinary initial cold boots still save the MAIN cache"
        );
        assert_eq!(
            controller.boot_resets, 0,
            "independent loads start a fresh reset sequence"
        );
        let runtime = controller.runtime.as_mut().unwrap();
        assert!(
            runtime.card_overlay().is_empty(),
            "fresh default card has none of the failed reset's writes"
        );
        assert_ne!(
            runtime.peek_ram(base, size),
            ram,
            "failed reset RAM is not reused"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_rejected_load_keeps_the_dsp_choice() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    let (reply, _answers) = mpsc::channel();
    let before = controller.dsp;
    let params = json!({"replace": true, "dsp": !before});
    let e = controller
        .firmware_load(&Params(&params), b"not firmware".to_vec(), &reply)
        .unwrap_err();
    assert_eq!(e.code, code::FIRMWARE_REJECTED);
    assert_eq!(controller.dsp, before);
}

#[test]
fn source_is_validated_before_runtime_access_with_current_as_default() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    for params in [json!({"source":"history"}), json!({"source":true})] {
        assert_eq!(
            controller
                .rpc_framebuffer(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
    for params in [
        json!({}),
        json!({"source":"current"}),
        json!({"source":"intro"}),
    ] {
        assert_ne!(
            controller
                .rpc_framebuffer(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
}

#[test]
fn ddr_monitor_bad_params_are_rejected_before_runtime_access() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    for params in [
        json!({"action":"unknown"}),
        json!({"action":3}),
        json!({"action":"arm"}),
        json!({"action":"arm","start":0x80000000u64,"end":0x100000000u64}),
        json!({"action":"arm","start":0x7fffffffu64,"end":0x80000004u64}),
        json!({"action":"arm","start":0x80000000u64,"end":0x80000000u64}),
        json!({"action":"arm","start":0x80000000u64,"end":0xa0000001u64}),
    ] {
        assert_eq!(
            controller
                .rpc_dsp_ddr_monitor(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
    // Omitted action is status, and valid commands reach the ordinary
    // no-firmware error rather than being rejected as malformed.
    for params in [
        json!({}),
        json!({"action":"clear"}),
        json!({"action":"disarm"}),
        json!({"action":"arm","start":0x80000000u64,"end":0xa0000000u64}),
    ] {
        assert_ne!(
            controller
                .rpc_dsp_ddr_monitor(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
}
