use super::*;
use crate::engine::FlashBoot;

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
        controller.engine.loaded = Some(Loaded::stock(image.to_vec(), None));
        controller
            .start_job(
                JobKind::Boot {
                    cache: None,
                    limit: engine::BOOT_LIMIT,
                },
                &reply,
                None,
                json!({}),
                "firmware.load",
            )
            .unwrap();
        controller.engine.job.as_mut().unwrap().flash_boot = Some(FlashBoot {
            from_epoch: 7,
            container_sha256: "a".repeat(64),
            syx_sha256: firmware::sha256_hex(flashed),
        });
        assert!(controller.engine.flash_boot.is_none());
        controller.finish_job(result);
        assert_eq!(controller.engine.flash_boot.is_some(), publishes);
    }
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
    controller.engine.reset_pending = true;
    controller.handle_reset();
    assert_eq!(
        result.try_recv().unwrap().unwrap()["runtime_replaced"],
        true
    );
    assert!(controller.engine.job.is_none() && controller.engine.reset_pending);
    controller
        .start_job(
            JobKind::Boot {
                cache: None,
                limit: engine::BOOT_LIMIT,
            },
            &reply,
            None,
            json!({}),
            "firmware.load",
        )
        .unwrap();
    controller.engine.boot_resets = 8;
    controller.engine.mode = Mode::Free;
    controller.handle_reset();
    assert_eq!(controller.engine.boot_resets, 9);
    assert!(
        controller.engine.mode == Mode::Paused
            && controller.engine.job.is_none()
            && !controller.engine.reset_pending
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
        controller.engine.reset_overlay = Some(overlay.clone());
        controller.engine.reset_ram = Some(ram.clone());
        let (reply, result) = mpsc::channel();
        let mut report = json!({});
        controller.engine.reset_ram = Some(vec![0; 3]);
        assert!(
            controller
                .load_patched(
                    bytes.clone(),
                    None,
                    new.clone(),
                    base_sha.clone(),
                    Some(bytes.clone()),
                    &mut report,
                    Start::Cold,
                    None,
                    &reply
                )
                .is_err()
        );
        assert_eq!(
            controller.engine.reset_overlay.as_ref(),
            Some(&overlay),
            "failed construction keeps captured card state"
        );
        assert_eq!(
            controller.engine.reset_ram.as_deref(),
            Some(&[0; 3][..]),
            "failed construction keeps captured RAM"
        );
        controller.engine.reset_ram = Some(ram.clone());
        assert!(
            controller
                .load_patched(
                    bytes.clone(),
                    None,
                    new.clone(),
                    base_sha.clone(),
                    Some(bytes.clone()),
                    &mut report,
                    Start::Auto,
                    None,
                    &reply
                )
                .unwrap()
        );
        let runtime = controller.engine.runtime.as_mut().unwrap();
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
                controller.engine.job.as_ref().unwrap().kind,
                JobKind::Boot { cache: None, .. }
            ),
            "reset must not write the cache when ready"
        );
        assert!(controller.engine.reset_overlay.is_none() && controller.engine.reset_ram.is_none());
        assert_eq!(
            std::fs::read(&cache).unwrap(),
            b"initial cache must remain untouched"
        );
        controller.engine.job = None;
        controller.engine.mode = Mode::Paused;
        controller.soft_reset();
        assert!(
            controller.engine.mode == Mode::Free,
            "guest reset resumes free running after the boot job"
        );
        let runtime = controller.engine.runtime.as_mut().unwrap();
        assert_eq!(runtime.elapsed_instructions(), 0);
        assert_eq!(runtime.peek_ram(base, size), ram);
        assert_eq!(runtime.card_overlay(), overlay);
        assert!(matches!(
            controller.engine.job.as_ref().unwrap().kind,
            JobKind::Boot { cache: None, .. }
        ));
        controller.engine.boot_resets = 7;
        controller.engine.reset_pending = true;
        controller.handle_reset();
        assert_eq!(
            controller.engine.boot_resets, 8,
            "the eighth reset still starts a boot"
        );
        assert!(controller.engine.job.is_some() && !controller.engine.reset_pending);
        assert_eq!(
            controller
                .engine
                .runtime
                .as_ref()
                .unwrap()
                .elapsed_instructions(),
            0
        );
        let ticket = controller.engine.job.as_ref().unwrap().ticket;
        controller.replies.insert(ticket, reply.clone());
        controller.engine.loaded.as_mut().unwrap().card = Some(dir.join("missing-card.img"));
        controller.soft_reset();
        assert!(
            result.try_recv().unwrap().is_err(),
            "terminal reset failure replies to the original boot caller"
        );
        assert!(
            controller.engine.reset_overlay.is_none() && controller.engine.reset_ram.is_none(),
            "terminal reset state cannot leak into a new load"
        );
        controller.engine.job = None;
        controller
            .load_patched(
                bytes,
                None,
                new,
                base_sha,
                None,
                &mut json!({}),
                Start::Cold,
                None,
                &reply,
            )
            .unwrap();
        assert!(
            matches!(&controller.engine.job.as_ref().unwrap().kind, JobKind::Boot { cache: Some(path), .. } if path == &cache),
            "ordinary initial cold boots still save the MAIN cache"
        );
        assert_eq!(
            controller.engine.boot_resets, 0,
            "independent loads start a fresh reset sequence"
        );
        let runtime = controller.engine.runtime.as_mut().unwrap();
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
